from app.embeddings.onnx_export import _mean_pool
import numpy as np


def test_mean_pool_ignores_padding_tokens():

    last_hidden_state = np.array([[[1.0, 1.0], [3.0, 3.0], [999.0, 999.0]]])
    attention_mask = np.array([[1, 1, 0]])

    pooled = _mean_pool(last_hidden_state, attention_mask)

    np.testing.assert_allclose(pooled, [[2.0, 2.0]])


def test_mean_pool_handles_all_padding_without_dividing_by_zero():
    last_hidden_state = np.array([[[5.0, 5.0]]])
    attention_mask = np.array([[0]])

    pooled = _mean_pool(last_hidden_state, attention_mask)

    assert np.isfinite(pooled).all()
