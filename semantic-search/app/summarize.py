
from __future__ import annotations

import re

import numpy as np

from app.embeddings.encoder import encode_batch

_SENTENCE_SPLIT_RE = re.compile(r"(?<=[.!?])\s+")


def split_sentences(text: str) -> list[str]:
    sentences = [s.strip() for s in _SENTENCE_SPLIT_RE.split(text) if s.strip()]

    return [s for s in sentences if len(s) >= 20]


def summarize(text: str, max_sentences: int = 2) -> str | None:
    """Returns up to `max_sentences` sentences from `text`, chosen by
    embedding centrality, in their original order. Returns `None` if the
    text is too short to meaningfully summarize (e.g. a one-line GitHub
    description) - a document that short IS its own summary, and
    fabricating one would be worse than showing none.
    """
    sentences = split_sentences(text)
    if len(sentences) <= max_sentences:
        return None

    embeddings = np.array(encode_batch(sentences))
    centroid = embeddings.mean(axis=0)

    similarities = embeddings @ centroid

    top_indices = np.argsort(-similarities)[:max_sentences]

    ordered_indices = sorted(top_indices.tolist())

    return " ".join(sentences[i] for i in ordered_indices)
