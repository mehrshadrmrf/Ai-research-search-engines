-- Phase 3: the indexer needs to remember the highest `documents.id` it has
-- already written into the Tantivy index, so a restart doesn't re-index
-- everything from scratch. A single-row table (enforced by the CHECK) is
-- simpler than a key-value table for one counter.

CREATE TABLE IF NOT EXISTS indexer_state (
    id                  SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    last_document_id    BIGINT NOT NULL DEFAULT 0,
    last_synced_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO indexer_state (id, last_document_id)
VALUES (1, 0)
ON CONFLICT (id) DO NOTHING;
