from __future__ import annotations

import logging
from pathlib import Path

import numpy as np

from app.config import get_settings

logger = logging.getLogger(__name__)

_onnx_session = None
_tokenizer = None


def export_model_to_onnx(output_dir: str) -> None:
    """Exports the configured Sentence Transformers model's base transformer
    to ONNX. Meant to be run once (e.g. as a startup step or an offline
    build step), not on every request - re-run only when
    EMBEDDING_MODEL changes.
    """
    import torch
    from transformers import AutoModel, AutoTokenizer

    settings = get_settings()
    Path(output_dir).mkdir(parents=True, exist_ok=True)

    logger.info("exporting %s to ONNX at %s", settings.embedding_model, output_dir)

    tokenizer = AutoTokenizer.from_pretrained(settings.embedding_model)
    model = AutoModel.from_pretrained(settings.embedding_model)
    model.eval()

    dummy = tokenizer(
        "example sentence for tracing the export graph",
        return_tensors="pt",
        padding="max_length",
        truncation=True,
        max_length=128,
    )

    torch.onnx.export(
        model,
        (dummy["input_ids"], dummy["attention_mask"]),
        f"{output_dir}/model.onnx",
        input_names=["input_ids", "attention_mask"],
        output_names=["last_hidden_state"],
        dynamic_axes={
            "input_ids": {0: "batch", 1: "sequence"},
            "attention_mask": {0: "batch", 1: "sequence"},
            "last_hidden_state": {0: "batch", 1: "sequence"},
        },
        opset_version=17,
    )
    tokenizer.save_pretrained(output_dir)
    logger.info("ONNX export complete")


def _load() -> None:
    global _onnx_session, _tokenizer
    if _onnx_session is not None:
        return

    import onnxruntime as ort
    from transformers import AutoTokenizer

    settings = get_settings()
    model_path = f"{settings.onnx_model_dir}/model.onnx"

    if not Path(model_path).exists():
        raise FileNotFoundError(
            f"no ONNX model at {model_path} - run export_model_to_onnx() first, "
            "or set USE_ONNX=false to use the PyTorch path"
        )

    _tokenizer = AutoTokenizer.from_pretrained(settings.onnx_model_dir)
    _onnx_session = ort.InferenceSession(
        model_path, providers=["CPUExecutionProvider"]
    )
    logger.info("ONNX Runtime session ready (%s)", model_path)


def _mean_pool(last_hidden_state: np.ndarray, attention_mask: np.ndarray) -> np.ndarray:
    """Reimplements Sentence Transformers' default pooling (mean of token
    embeddings, weighted by the attention mask so padding tokens don't
    contribute) - this step happens inside the PyTorch model normally, but
    ONNX only exported the base transformer above, so it's done here.
    """
    mask = attention_mask[..., None].astype(np.float32)
    summed = (last_hidden_state * mask).sum(axis=1)
    counts = np.clip(mask.sum(axis=1), a_min=1e-9, a_max=None)
    return summed / counts


def encode_onnx(texts: list[str]) -> list[list[float]]:
    """Same contract as encoder.encode_batch, served via ONNX Runtime
    instead of PyTorch. Raises on any failure - callers are expected to
    catch and fall back, not to treat this as always-available."""
    _load()
    settings = get_settings()

    tokens = _tokenizer(
        [t[: settings.max_content_chars] for t in texts],
        return_tensors="np",
        padding=True,
        truncation=True,
        max_length=256,
    )

    outputs = _onnx_session.run(
        ["last_hidden_state"],
        {
            "input_ids": tokens["input_ids"].astype(np.int64),
            "attention_mask": tokens["attention_mask"].astype(np.int64),
        },
    )
    pooled = _mean_pool(outputs[0], tokens["attention_mask"])


    norms = np.linalg.norm(pooled, axis=1, keepdims=True)
    normalized = pooled / np.clip(norms, a_min=1e-9, a_max=None)
    return normalized.tolist()
