-- Phase 5: same "remember how far we've synced" pattern as Phase 3's
-- indexer_state, but for the embedding pipeline (Postgres -> sentence
-- embeddings -> Qdrant) instead of the lexical one (Postgres -> Tantivy).
-- Kept as its own table rather than reusing indexer_state because the two
-- pipelines run at different speeds (embedding a batch is far more
-- expensive than tokenizing it) and can fall behind each other
-- independently without one blocking the other.

CREATE TABLE IF NOT EXISTS embedding_state (
    id                  SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    last_document_id    BIGINT NOT NULL DEFAULT 0,
    last_synced_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO embedding_state (id, last_document_id)
VALUES (1, 0)
ON CONFLICT (id) DO NOTHING;
