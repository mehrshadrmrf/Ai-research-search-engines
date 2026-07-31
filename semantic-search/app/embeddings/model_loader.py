"""Loads the sentence embedding model once per process and keeps it cached.

Both the API service (embedding a query at search time) and the sync
script (embedding crawled documents) import from here, so the model is
never loaded twice in the same process and both code paths stay in sync
if the model name/version ever changes.
"""

import logging
import threading

from sentence_transformers import SentenceTransformer

from app.config import get_settings

logger = logging.getLogger(__name__)

_model: SentenceTransformer | None = None
_model_lock = threading.Lock()


def get_model() -> SentenceTransformer:
    global _model
    if _model is not None:
        return _model

    with _model_lock:
        if _model is None:
            settings = get_settings()
            logger.info("loading embedding model %s", settings.embedding_model)
            _model = SentenceTransformer(settings.embedding_model)
            logger.info(
                "embedding model loaded (dim=%d)",
                _model.get_sentence_embedding_dimension(),
            )
    return _model
