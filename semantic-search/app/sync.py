
from __future__ import annotations

import asyncio
import logging

import asyncpg

from app import qdrant_client
from app.config import get_settings
from app.embeddings.encoder import encode_batch
from app.summarize import summarize

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)


DUPLICATE_SIMILARITY_THRESHOLD = 0.97


async def fetch_batch(conn: asyncpg.Connection, after_id: int, limit: int) -> list[asyncpg.Record]:
    return await conn.fetch(
        """
        SELECT id, source, source_id, title, url, content
        FROM documents
        WHERE id > $1
        ORDER BY id ASC
        LIMIT $2
        """,
        after_id,
        limit,
    )


async def get_watermark(conn: asyncpg.Connection) -> int:
    row = await conn.fetchrow("SELECT last_document_id FROM embedding_state WHERE id = 1")
    return row["last_document_id"] if row else 0


async def set_watermark(conn: asyncpg.Connection, value: int) -> None:
    await conn.execute(
        "UPDATE embedding_state SET last_document_id = $1, last_synced_at = now() WHERE id = 1",
        value,
    )


async def store_summary(conn: asyncpg.Connection, document_id: int, summary: str) -> None:

    await conn.execute(
        "UPDATE documents SET summary = $1, updated_at = now() WHERE id = $2",
        summary,
        document_id,
    )


async def record_duplicate(conn: asyncpg.Connection, document_id: int, duplicate_of_id: int, similarity: float) -> None:
    lo, hi = sorted((document_id, duplicate_of_id))
    await conn.execute(
        """
        INSERT INTO duplicate_candidates (document_id, duplicate_of_id, similarity)
        VALUES ($1, $2, $3)
        ON CONFLICT (document_id, duplicate_of_id) DO NOTHING
        """,
        lo,
        hi,
        similarity,
    )


async def sync_once(conn: asyncpg.Connection) -> int:
    """Runs one full pass over everything new since the last watermark
    (possibly several batches), returns how many documents were embedded."""
    settings = get_settings()
    watermark = await get_watermark(conn)
    total_embedded = 0

    while True:
        batch = await fetch_batch(conn, watermark, settings.embedding_sync_batch_size)
        if not batch:
            break


        texts = [f"{row['title']}\n{row['content']}" for row in batch]
        vectors = encode_batch(texts)

        points = [
            {
                "id": row["id"],
                "vector": vector,
                "payload": {
                    "source": row["source"],
                    "source_id": row["source_id"],
                    "title": row["title"],
                    "url": row["url"],
                },
            }
            for row, vector in zip(batch, vectors)
        ]
        qdrant_client.upsert_documents(points)


        for row, vector in zip(batch, vectors):
            try:
                summary = summarize(row["content"])
                if summary:
                    await store_summary(conn, row["id"], summary)
            except Exception:
                logger.exception("summarization failed for document %d, skipping", row["id"])

            try:
                near_dupes = qdrant_client.find_near_duplicates(
                    vector, exclude_id=row["id"], threshold=DUPLICATE_SIMILARITY_THRESHOLD
                )
                for dupe in near_dupes:
                    await record_duplicate(conn, row["id"], dupe["id"], dupe["score"])
                    logger.info(
                        "near-duplicate detected: document %d ~ document %d (similarity %.4f)",
                        row["id"],
                        dupe["id"],
                        dupe["score"],
                    )
            except Exception:
                logger.exception("duplicate check failed for document %d, skipping", row["id"])

        watermark = max(row["id"] for row in batch)
        await set_watermark(conn, watermark)
        total_embedded += len(batch)

        logger.info("embedded batch of %d (watermark now %d)", len(batch), watermark)

        if len(batch) < settings.embedding_sync_batch_size:
            break 

    return total_embedded


async def main() -> None:
    settings = get_settings()
    qdrant_client.ensure_collection()


    from app.embeddings.model_loader import get_model

    get_model()

    logger.info("embedding-sync starting up")
    pool = await asyncpg.create_pool(settings.database_url)

    try:
        while True:
            try:
                async with pool.acquire() as conn:
                    embedded = await sync_once(conn)
                    if embedded == 0:
                        logger.debug("no new documents to embed")
            except Exception:
                logger.exception("embedding sync pass failed, will retry next interval")

            await asyncio.sleep(settings.embedding_sync_poll_interval_secs)
    finally:
        await pool.close()


if __name__ == "__main__":
    asyncio.run(main())
