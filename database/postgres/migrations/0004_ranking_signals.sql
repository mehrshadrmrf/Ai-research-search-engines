ALTER TABLE documents
    ADD COLUMN IF NOT EXISTS citation_count BIGINT NOT NULL DEFAULT 0;

ALTER TABLE documents
    ADD COLUMN IF NOT EXISTS star_count BIGINT NOT NULL DEFAULT 0;


UPDATE documents
SET star_count = COALESCE((raw_metadata->>'stargazers_count')::BIGINT, 0)
WHERE source = 'github' AND star_count = 0;
