from functools import lru_cache

from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    """All runtime config comes from the environment - same convention as
    the Rust services (see crawler/src/config.rs, api-gateway/src/config.rs)
    so every service in the stack is configured the same way in Docker."""

    model_config = SettingsConfigDict(env_prefix="", case_sensitive=False)

    database_url: str = "postgresql://ai_search:ai_search@localhost:5432/ai_search"

    qdrant_url: str = "http://localhost:6333"
    qdrant_collection: str = "documents"


    embedding_model: str = "sentence-transformers/all-MiniLM-L6-v2"
    vector_size: int = 384

    max_content_chars: int = 2000

    embedding_sync_poll_interval_secs: int = 20
    embedding_sync_batch_size: int = 50


    use_onnx: bool = False
    onnx_model_dir: str = "/app/onnx_model"

    host: str = "0.0.0.0"
    port: int = 8001


@lru_cache
def get_settings() -> Settings:
    return Settings()
