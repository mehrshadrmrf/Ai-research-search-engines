import logging

from fastapi import FastAPI
from pydantic import BaseModel, Field

from app import qdrant_client
from app.config import get_settings
from app.embeddings.encoder import encode

logging.basicConfig(level=logging.INFO)
logger = logging.getLogger(__name__)

app = FastAPI(
    title="AI Research Search Engine - Semantic Search",
    description="Phase 5: embedding-based semantic search over crawled documents.",
    version="0.1.0",
)


@app.on_event("startup")
def on_startup() -> None:
    qdrant_client.ensure_collection()

    from app.embeddings.model_loader import get_model

    get_model()
    logger.info("semantic-search service ready")


@app.get("/health")
def health() -> dict:
    settings = get_settings()
    return {
        "status": "ok",
        "service": "semantic-search",
        "model": settings.embedding_model,
        "onnx_enabled": settings.use_onnx,
    }


class EmbedRequest(BaseModel):
    text: str = Field(..., min_length=1)


class EmbedResponse(BaseModel):
    embedding: list[float]
    dimensions: int


@app.post("/embed", response_model=EmbedResponse)
def embed(req: EmbedRequest) -> EmbedResponse:
    """Exposed mainly for debugging/testing the embedding pipeline in
    isolation - the sync script embeds in batches directly via
    `encoder.encode_batch` rather than calling this over HTTP."""
    vector = encode(req.text)
    return EmbedResponse(embedding=vector, dimensions=len(vector))


class SemanticSearchRequest(BaseModel):
    query: str = Field(..., min_length=1)
    limit: int = Field(default=20, ge=1, le=200)
    source: str | None = None


class SemanticHit(BaseModel):
    source: str
    source_id: str
    title: str | None = None
    url: str | None = None
    score: float


class SemanticSearchResponse(BaseModel):
    query: str
    results: list[SemanticHit]


@app.post("/search", response_model=SemanticSearchResponse)
def search(req: SemanticSearchRequest) -> SemanticSearchResponse:
    """Called by the Rust api-gateway (see backend/crates/semantic-client)
    on every `/search` request alongside the lexical Tantivy query - see
    that crate's doc comment for how the two result sets get combined.
    """
    vector = encode(req.query)
    hits = qdrant_client.search(vector, limit=req.limit, source_filter=req.source)
    return SemanticSearchResponse(
        query=req.query,
        results=[SemanticHit(**h) for h in hits],
    )


@app.get("/recommend", response_model=SemanticSearchResponse)
def recommend(source: str, source_id: str, limit: int = 10) -> SemanticSearchResponse:
    """Phase 6: "documents similar to this one" - called by the Rust
    api-gateway's /recommendations endpoint. Pure vector-similarity lookup
    against the already-computed embedding for (source, source_id); see
    qdrant_client.recommend for the actual nearest-neighbor logic.
    """
    hits = qdrant_client.recommend(source, source_id, limit)
    return SemanticSearchResponse(
        query=f"{source}:{source_id}",
        results=[SemanticHit(**h) for h in hits],
    )
