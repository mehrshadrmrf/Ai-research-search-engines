ALTER TABLE documents
    ADD COLUMN IF NOT EXISTS updated_at TIMESTAMPTZ NOT NULL DEFAULT now();

ALTER TABLE indexer_state
    ADD COLUMN IF NOT EXISTS last_synced_updated_at TIMESTAMPTZ NOT NULL DEFAULT 'epoch';


ALTER TABLE documents
    ADD COLUMN IF NOT EXISTS summary TEXT;

CREATE TABLE IF NOT EXISTS duplicate_candidates (
    id                  BIGSERIAL PRIMARY KEY,
    document_id         BIGINT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    duplicate_of_id      BIGINT NOT NULL REFERENCES documents(id) ON DELETE CASCADE,
    similarity          REAL NOT NULL,
    detected_at         TIMESTAMPTZ NOT NULL DEFAULT now(),
    CHECK (document_id < duplicate_of_id),
    UNIQUE (document_id, duplicate_of_id)
);
