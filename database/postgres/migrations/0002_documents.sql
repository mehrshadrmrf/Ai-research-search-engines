CREATE TYPE crawl_status AS ENUM ('pending', 'in_progress', 'done', 'failed');

CREATE TABLE IF NOT EXISTS crawl_queue (
    id              BIGSERIAL PRIMARY KEY,
    source          TEXT NOT NULL,              
    target          TEXT NOT NULL,               
    cursor          TEXT,                       
    status          crawl_status NOT NULL DEFAULT 'pending',
    priority        SMALLINT NOT NULL DEFAULT 0, 
    attempts        INT NOT NULL DEFAULT 0,
    max_attempts    INT NOT NULL DEFAULT 5,
    last_error      TEXT,
    next_run_at     TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

    -- Prevents the same (source, target, cursor) from being queued twice.
    UNIQUE (source, target, cursor)
);

CREATE INDEX IF NOT EXISTS idx_crawl_queue_ready
    ON crawl_queue (next_run_at)
    WHERE status = 'pending';

CREATE TABLE IF NOT EXISTS documents (
    id              BIGSERIAL PRIMARY KEY,
    source          TEXT NOT NULL,             
    source_id       TEXT NOT NULL,             
    url             TEXT NOT NULL,
    title           TEXT NOT NULL,
    authors         TEXT[] NOT NULL DEFAULT '{}',
    published_at    TIMESTAMPTZ,
    language        TEXT,
    tags            TEXT[] NOT NULL DEFAULT '{}',
    content         TEXT NOT NULL,
    content_hash    TEXT NOT NULL,             
    raw_metadata    JSONB NOT NULL DEFAULT '{}',
    fetched_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

    UNIQUE (source, source_id),
    UNIQUE (content_hash)
);

CREATE INDEX IF NOT EXISTS idx_documents_source ON documents (source);
CREATE INDEX IF NOT EXISTS idx_documents_published_at ON documents (published_at DESC);

CREATE TABLE IF NOT EXISTS robots_cache (
    host            TEXT PRIMARY KEY,
    crawl_delay_ms  INT NOT NULL DEFAULT 1000,
    disallow_rules  TEXT[] NOT NULL DEFAULT '{}',
    fetched_at      TIMESTAMPTZ NOT NULL DEFAULT now()
);
