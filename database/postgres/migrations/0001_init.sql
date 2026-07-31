-- Phase 1: minimal schema so the stack has something real to connect to.
-- Documents/crawling schema arrives in Phase 2, indexing metadata in Phase 3.

CREATE TABLE IF NOT EXISTS health_check (
    id SERIAL PRIMARY KEY,
    checked_at TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO health_check (checked_at) VALUES (now());
