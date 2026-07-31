from __future__ import annotations

import logging

import numpy as np

from app.config import get_settings
from app.embeddings.model_loader import get_model

logger = logging.getLogger(__name__)


def encode(text: str) -> list[float]:
    """Encodes a single piece of text. Used for one-off query embedding at
    search time, where the extra batching machinery below would be
    overkill."""
    return encode_batch([text])[0]


def encode_batch(texts: list[str]) -> list[list[float]]:
    """Encodes many texts at once  used by the sync script, where batching
    is the difference between embedding a backlog in minutes vs hours."""
    settings = get_settings()

    if settings.use_onnx:
        try:
            from app.embeddings.onnx_export import encode_onnx

            return encode_onnx(texts)
        except Exception as e: 
            logger.warning("ONNX encode failed (%s), falling back to PyTorch", e)

    truncated = [t[: settings.max_content_chars] for t in texts]
    model = get_model()
    embeddings: np.ndarray = model.encode(
        truncated,
        normalize_embeddings=True, 
        show_progress_bar=False,
    )
    return embeddings.tolist()
