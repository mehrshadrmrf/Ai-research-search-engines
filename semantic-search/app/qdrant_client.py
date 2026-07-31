

from __future__ import annotations

import logging
from functools import lru_cache

from qdrant_client import QdrantClient
from qdrant_client.http import models as qmodels

from app.config import get_settings

logger = logging.getLogger(__name__)


@lru_cache
def get_client() -> QdrantClient:
    settings = get_settings()
    return QdrantClient(url=settings.qdrant_url)


def ensure_collection() -> None:
    """Creates the collection if it doesn't exist yet. Safe to call on
    every startup (of both the API and the sync script) - Qdrant no-ops if
    the collection is already there with a matching config."""
    settings = get_settings()
    client = get_client()

    existing = {c.name for c in client.get_collections().collections}
    if settings.qdrant_collection in existing:
        return

    logger.info("creating Qdrant collection '%s'", settings.qdrant_collection)
    client.create_collection(
        collection_name=settings.qdrant_collection,
        vectors_config=qmodels.VectorParams(
            size=settings.vector_size,

            distance=qmodels.Distance.COSINE,
        ),
    )

    client.create_payload_index(
        collection_name=settings.qdrant_collection,
        field_name="source",
        field_schema=qmodels.PayloadSchemaType.KEYWORD,
    )

    client.create_payload_index(
        collection_name=settings.qdrant_collection,
        field_name="source_id",
        field_schema=qmodels.PayloadSchemaType.KEYWORD,
    )


def upsert_documents(points: list[dict]) -> None:
    """`points` is a list of
    {"id": <postgres document id>, "vector": [...], "payload": {...}}.
    Using the Postgres `documents.id` as the Qdrant point id directly means
    re-embedding a document (e.g. after a content update) is a natural
    upsert, not a duplicate - same idempotency principle as the indexer's
    delete-then-add-by-id in Phase 3.
    """
    settings = get_settings()
    client = get_client()
    client.upsert(
        collection_name=settings.qdrant_collection,
        points=[
            qmodels.PointStruct(id=p["id"], vector=p["vector"], payload=p["payload"])
            for p in points
        ],
    )


def search(vector: list[float], limit: int, source_filter: str | None = None) -> list[dict]:
    """Returns [{"source": ..., "source_id": ..., "title": ..., "url": ...,
    "score": ...}, ...], most similar first. `score` is cosine similarity
    in [-1, 1] (in practice [0, 1] for this model/data)."""
    settings = get_settings()
    client = get_client()

    query_filter = None
    if source_filter:
        query_filter = qmodels.Filter(
            must=[qmodels.FieldCondition(key="source", match=qmodels.MatchValue(value=source_filter))]
        )

    hits = client.search(
        collection_name=settings.qdrant_collection,
        query_vector=vector,
        query_filter=query_filter,
        limit=limit,
    )

    return [
        {
            "source": h.payload.get("source"),
            "source_id": h.payload.get("source_id"),
            "title": h.payload.get("title"),
            "url": h.payload.get("url"),
            "score": h.score,
        }
        for h in hits
    ]


def get_point_by_source_id(source: str, source_id: str) -> dict | None:
    """Looks a point up by its natural key (not Qdrant's internal point id)
    using `scroll` with a payload filter - avoids the API service needing
    its own Postgres connection just to translate (source, source_id) into
    the numeric id the sync script used as the point id.
    """
    settings = get_settings()
    client = get_client()

    points, _ = client.scroll(
        collection_name=settings.qdrant_collection,
        scroll_filter=qmodels.Filter(
            must=[
                qmodels.FieldCondition(key="source", match=qmodels.MatchValue(value=source)),
                qmodels.FieldCondition(key="source_id", match=qmodels.MatchValue(value=source_id)),
            ]
        ),
        limit=1,
        with_vectors=True,
    )
    return points[0] if points else None


def recommend(source: str, source_id: str, limit: int) -> list[dict]:
    """"More like this": finds the point for (source, source_id), then
    searches for its nearest neighbors, excluding itself. This is Phase 6's
    entire "similar documents" recommendation - no separate model, just
    reusing the embeddings Phase 5 already computes.
    """
    point = get_point_by_source_id(source, source_id)
    if point is None:
        return []


    raw_hits = search(point.vector, limit=limit + 1)
    return [h for h in raw_hits if h["source_id"] != source_id][:limit]


def find_near_duplicates(vector: list[float], exclude_id: int, threshold: float, limit: int = 5) -> list[dict]:
    """Used by the embedding-sync duplicate-detection pass (Phase 6): finds
    other points whose cosine similarity to `vector` is at or above
    `threshold` - a near-perfect match is a strong signal the two crawled
    entries describe the same underlying work (e.g. a paper cross-posted
    under two IDs, or a repo fork with an identical README).
    """
    settings = get_settings()
    client = get_client()

    hits = client.search(
        collection_name=settings.qdrant_collection,
        query_vector=vector,
        limit=limit + 1,
        score_threshold=threshold,
    )
    return [
        {"id": h.id, "score": h.score}
        for h in hits
        if h.id != exclude_id
    ]
