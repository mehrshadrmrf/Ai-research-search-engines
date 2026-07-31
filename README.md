# AI Research Search Engine

A specialized semantic search engine for computer science and AI research -
crawling, indexing, and ranking content from arXiv, GitHub, Hugging Face,
Papers With Code, and more.

This repo is being built in phases.

- ✅ **Phase 1** - infrastructure skeleton (backend, frontend, Docker, CI)
- ✅ **Phase 2** - web crawler
- ✅ **Phase 3** - Tantivy indexing + full-text search
- ✅ **Phase 4** - ranking (BM25, citations, freshness)
- ✅ **Phase 5** - semantic search + AI features
- ✅ **Phase 6** - recommendations, summaries, filters, duplicate detection (this phase)
- ⬜ Phase 7 - production readiness (queue, monitoring, scale)

## What's here in Phase 2

A standalone Rust crawler (`crawler/`) that pulls real data from arXiv and
GitHub's **official APIs** (not HTML scraping) into Postgres, with:

- **`fetcher.rs`** - robots.txt-aware HTTP GET with retry + jittered
  exponential backoff.
- **`robots_txt.rs`** - fetches and caches each host's robots.txt, honors
  `Disallow` and `Crawl-delay` for the `User-agent: *` group.
- **`queue_manager.rs` (in `db.rs`)** - a Postgres-backed crawl queue.
  `FOR UPDATE SKIP LOCKED` lets you run more than one crawler instance
  without double-processing a task. Failed tasks get exponential backoff and
  give up after `max_attempts`.
- **`dedup.rs`** - SHA-256 content hashing so the same paper/repo is never
  stored twice, even if it's re-crawled under a different URL.
- **`parsers/arxiv.rs`** - uses arXiv's official Export API (Atom XML),
  paginated via `start` offset.
- **`parsers/github.rs`** - uses GitHub's official REST Search API (JSON),
  paginated via `page`. Supports an optional `GITHUB_TOKEN` to raise the
  rate limit from 10 to 30 req/min.
- **`scheduler.rs`** - the main loop: claim a batch → fetch → parse → dedup
  → store → re-enqueue next page → repeat. Bounded concurrency via a
  semaphore.

New Postgres tables (`database/postgres/migrations/0002_documents.sql`):

- `crawl_queue` - pending/in-progress/done/failed work items, keyed on
  `(source, target, cursor)` so re-running seed/pagination never duplicates.
- `documents` - the actual crawled content, unique on `(source, source_id)`
  and on `content_hash`.
- `robots_cache` - per-host robots.txt rules, refreshed every 24h.

### Why APIs instead of scraping arXiv/GitHub pages?

Both arXiv and GitHub publish official, structured, rate-limited APIs meant
exactly for this use case. Using them means clean data (no HTML parsing
fragility), respect for each site's terms of service, and no risk of the
crawler breaking every time either site's page markup changes. `Reqwest` +
`Scraper` (mentioned in the original tech list) still get used - `Scraper`'s
CSS-selector-based HTML parsing is exactly what Phase 3+ will need for
sources without an API (Stack Overflow discussions, ACM/IEEE abstract pages,
official documentation sites).

## Design notes worth knowing before extending this

- **Adding a new source** (Hugging Face, Papers With Code, Stack Overflow,
  ACM, IEEE) means: write a new file in `crawler/src/parsers/`, implement
  the `Parser` trait, add one match arm in `parsers::get_parser`, and add a
  seed row in `main.rs`'s `seed()`. Nothing else in the scheduler, db layer,
  or dedup logic needs to change.
- **Politeness is enforced in one place** (`fetcher.rs` + `robots_txt.rs`),
  not per-parser - so a new parser can't accidentally skip it.
- **Concurrency safety** comes from Postgres row locking
  (`FOR UPDATE SKIP LOCKED`), not from an in-memory lock - this means you
  can scale the crawler horizontally (multiple containers) later without
  changing any code.
- **Dedup is syntactic only** in this phase (SHA-256 of normalized content).
  True semantic near-duplicate detection (Phase 6) will sit on top of this,
  not replace it - the cheap hash check still saves embedding calls for
  exact repeats.

## What's here in Phase 3

Two new Rust crates inside `backend/`, plus a real `/search` endpoint and
search UI.

- **`backend/crates/document-store/`** - a small shared library wrapping
  Postgres reads. `fetch_since(id, limit)` is the one query the indexer is
  built around; it also tracks the sync watermark (`indexer_state` table).
- **`backend/crates/indexer/`** -
  - `schema.rs` - the Tantivy field schema (title, content, authors, tags,
    source, language, published_at, plus an untokenized `title_raw` used
    for prefix/wildcard matching).
  - `writer.rs` - `IndexerWriter` (opens/creates the on-disk index,
    upserts documents by deleting-then-adding on the `id` term so re-syncs
    are idempotent) and `sync_from_postgres()`, which paginates through
    everything newer than the watermark and commits in batches.
  - `reader.rs` - `SearchEngine`, which opens the index **read-only** with
    `ReloadPolicy::OnCommitWithDelay` (so it sees new commits from the
    separate indexer process without restarting) and implements all four
    search modes from the spec:
    - **Full Text** - `QueryParser` across title/content/authors/tags,
      title boosted 2×.
    - **Prefix** - regex-anchored match against the untokenized
      `title_raw` field (e.g. `Transf...` → `Transformer`).
    - **Wildcard** - `*`/`?` glob syntax translated to a regex, same field.
    - **Fuzzy** - edit-distance-2 `FuzzyTermQuery` per term (e.g.
      `Tranformer` still matches `Transformer`).
  - **`src/bin/sync.rs`** → compiled as the `indexer-sync` binary: a
    standalone loop that polls Postgres, syncs into the index, and repeats.
- **`backend/crates/api-gateway/`** - now opens a `SearchEngine` at
  startup and exposes:

  ```
  GET /search?q=<text>&mode=full_text|prefix|wildcard|fuzzy&source=arxiv&limit=20&offset=0
  ```

  returning `{ query, mode, total, limit, offset, results: [...] }`, where
  each result has `title`, `url`, `source`, `authors`, `tags`, a
  Tantivy-generated highlighted `snippet`, and a relevance `score`. An
  empty `q` returns `400`; an unknown `mode` returns `400` with the valid
  list.
- **`frontend/`** - `SearchBar` (query input + mode picker) and
  `ResultCard` (renders one hit, snippet included) components; the home
  page now does real client-side search against `/api/search` instead of
  the Phase 1 health-check demo.
- **Docker**: a new `indexer` service runs `indexer-sync` continuously,
  sharing a `tantivy_index` named volume with `backend` - the indexer
  writes, the backend reads, and Tantivy's own file-based commit protocol
  keeps them in sync with no extra plumbing.
- **`database/postgres/migrations/0003_indexer_state.sql`** - the
  single-row watermark table described above.

### Why a separate indexer process instead of indexing inside api-gateway?

Matches the architecture diagram from the start: Indexing sits between
Document Store and the API layer as its own concern. Practically, it also
means the indexer can fall behind or restart without taking `/search`
down, and - per the Phase 2 design notes - this same "small dedicated
service polling Postgres" shape is what Phase 7 will swap for a
NATS/Kafka-driven push model, without touching `writer.rs` or `reader.rs`.

### Known Phase 3 scope limits (intentional, revisited later)

- Prefix/Wildcard search only match against **titles**, not full body
  content - keeps the extra raw-field index small; can be extended to
  `content_raw` later if needed.
- Relevance today is whatever Tantivy's default BM25-ish scoring gives you
  plus a title boost - **Phase 4** adds real BM25 tuning, citation counts,
  GitHub stars, and freshness into the ranking formula.
- The `source` filter is the only filter implemented - year/language/
  citation-count filters are a **Phase 6** feature.
- No spell correction or typeahead suggestions yet - Fuzzy mode is the
  closest thing for now; real suggestions-while-typing land in **Phase 5**.

## What's here in Phase 4

A new crate, `backend/crates/ranking/`, plus schema/crawler changes to feed
it real signals.

**New ranking signals reach the index:**

- `database/postgres/migrations/0004_ranking_signals.sql` adds
  `citation_count` and `star_count` columns to `documents` (backfilling
  `star_count` for anything the crawler already stored in
  `raw_metadata`).
- The crawler's GitHub parser now sets `star_count` from
  `stargazers_count`; the arXiv parser sets both to `0` (arXiv's API
  doesn't return citation counts - see the migration's comment for why
  that's a deliberate cut, not an oversight).
- **Re-crawls now update existing rows** instead of being silently
  skipped: `db.upsert_document` changed from `ON CONFLICT DO NOTHING` to
  `ON CONFLICT DO UPDATE ... WHERE <something actually changed>`, because
  a popularity signal (stars) that never refreshes would make ranking
  stale forever. The crawler's content-hash pre-check that used to skip
  re-processing was removed for the same reason.
- The indexer's schema gained three fast numeric fields:
  `citation_count`, `star_count`, `content_length` (chars, computed at
  index time as a quality-signal proxy).

**`backend/crates/ranking/`:**

| Module | Signal | Approach |
|---|---|---|
| `bm25.rs` | Relevance | Min-max normalizes Tantivy's raw BM25 scores *within the candidate batch* to 0..1. (Tantivy 0.22 doesn't expose per-field k1/b tuning without reimplementing its `Weight` trait, so Phase 4 uses its default BM25 as-is - see the module doc comment.) |
| `citation_score.rs` | Popularity | `ln(1 + citations + stars)`, normalized against a fixed ceiling - compresses the heavy tail so one 40k-star repo doesn't dominate every query, while still rewarding real differences at the low end. |
| `freshness_score.rs` | Freshness | Exponential decay, 2-year half-life. Deliberately gentle: a 2-year-old paper is still highly relevant for a *research* engine, unlike news search. |
| `quality_score.rs` | Content quality | Cheap heuristic: body length (up to a floor, then flattens), has-authors, has-tags. Explicitly not real quality modeling - that's a Phase 5/6 AI feature (AI Summary, Keyword Extraction). |
| `reranker.rs` | Combination | `final_score = Σ weight × signal`, weights configurable via `RANKING_WEIGHT_{RELEVANCE,POPULARITY,FRESHNESS,QUALITY}` env vars (any subset), auto-normalized to sum to 1.0. Returns each hit with its full score breakdown, not just the final number. |

**How retrieval + ranking now fit together:** `indexer::SearchEngine::search`
changed from `(query, mode, source, limit, offset)` to
`(query, mode, source, pool_size)` - it no longer paginates. `api-gateway`
requests a candidate pool covering `offset + limit` (capped at 500), hands
the whole pool to `ranking::rerank`, and *then* slices `[offset, offset +
limit)` out of the re-ranked list. Paginating before re-ranking would paginate
the wrong order - this is the standard retrieve-then-rerank shape real
search engines use.

**API response change:** each result now includes a `scores` object:

```json
{
  "title": "Efficient Deep Learning Optimization",
  "score": 4.82,
  "scores": {
    "relevance": 0.91,
    "popularity": 0.34,
    "freshness": 0.88,
    "quality": 0.76,
    "final_score": 0.723
  }
}
```

`score` is still the raw Tantivy value (kept for transparency/debugging);
`scores.final_score` is what results are actually sorted by.

### Known Phase 4 scope limits (intentional, revisited later)

- No real BM25 k1/b tuning (see `bm25.rs` above) - Tantivy's defaults are
  used as-is.
- Citation counts are 0 for every arXiv paper today. A real integration
  (e.g. querying Semantic Scholar's API by arXiv id) is pure crawler-side
  work and wouldn't touch the ranking formula at all - deferred to keep
  Phase 4 scoped to ranking mechanics, not a new external API integration.
- No download-count signal (spec mentions "تعداد دانلود") - neither
  arXiv nor GitHub's APIs expose a simple per-document download count;
  would need a source that tracks it (e.g. Hugging Face model downloads,
  Phase 6+).
- "Semantic Similarity" as a ranking input is explicitly Phase 5 - the
  ranking formula here is purely lexical/metadata-based.
- Ranking weights are global (env-configured), not per-query or
  per-user - that's a reasonable future extension, not implemented here.

## What's here in Phase 5

A new Python service (`semantic-search/`), a new vector database (Qdrant),
and the Rust-side plumbing to blend meaning-based matches into ranking -
plus typeahead and spell correction.

**`semantic-search/` (FastAPI, Sentence Transformers, Qdrant, optional ONNX Runtime):**

- `app/embeddings/model_loader.py` - loads and caches
  `sentence-transformers/all-MiniLM-L6-v2` (384-dim, ~80MB - sized for
  short titles/abstracts, not full-paper embedding).
- `app/embeddings/encoder.py` - `encode()` / `encode_batch()`, the single
  interface both the API and the sync script use.
- `app/embeddings/onnx_export.py` - an **opt-in** (`USE_ONNX=true`) fast
  path: exports the base transformer to ONNX and re-implements the mean-
  pooling step in numpy, served via `onnxruntime` for faster CPU
  inference. Off by default - see the module's docstring for the
  reasoning. Falls back to PyTorch silently if anything about the ONNX
  path fails.
- `app/qdrant_client.py` - collection setup (cosine distance, a payload
  index on `source` for fast filtering) and the upsert/search calls.
- `app/main.py` - FastAPI app: `GET /health`, `POST /embed` (debugging),
  `POST /search` (called by the Rust backend on every user search).
- `app/sync.py` - the embedding-pipeline equivalent of Phase 3's
  `indexer-sync`: polls Postgres via the new `embedding_state` watermark
  table (`database/postgres/migrations/0005_embedding_state.sql`), embeds
  new documents in batches, upserts into Qdrant.
- One Dockerfile, two roles: `SERVICE_ROLE=api` runs the FastAPI server,
  `SERVICE_ROLE=sync` runs the embedding loop - see
  `infra/docker/semantic-search-entrypoint.sh`.

**`backend/crates/semantic-client/`** - a small, deliberately fail-soft
HTTP client. If the Python service is down, slow, or errors, `/search`
still returns full lexical results; semantic search only ever *adds*
signal, never gates the endpoint. A tight default timeout (800ms) keeps a
struggling semantic service from making every search slow.

**How lexical and semantic retrieval combine** (`api-gateway/routes/search.rs`):
1. Run Tantivy's lexical search as before (Phase 3/4).
2. Call the semantic-search service with the same query text.
3. Any semantic hit that *wasn't* in the lexical candidate pool gets
   hydrated into a full result via a new `SearchEngine::get_by_source_id`
   lookup - this is the actual "semantic search finds what keyword search
   misses" behavior, not just re-scoring the same set.
4. `ranking::rerank` (Phase 4, extended) now takes a `semantic_scores` map
   alongside the hits and blends it in as a fifth signal.

**`ranking` crate changes:** `RankingWeights` gained a `semantic` field;
defaults rebalanced to `relevance=0.40, semantic=0.25, popularity=0.15,
freshness=0.12, quality=0.08` (still env-configurable, still
auto-normalized). Cosine similarity is already 0..1-ish, so unlike BM25 it
doesn't need batch normalization before blending.

**Search Suggestions + Spell Correction** (`indexer/src/suggest.rs`, new
`GET /suggest` endpoint): built directly on Tantivy's own term dictionary -
no separate service needed.
- **Typeahead**: streams terms from the `title_raw` field's term
  dictionary starting at the typed prefix, ranked by document frequency.
- **Spell correction**: when a prefix has zero matches, computes
  Levenshtein distance against indexed terms (pruned to same-first-letter
  candidates for speed) and returns the closest real term as `did_you_mean`.
- The frontend's `SearchBar` calls this on a 200ms debounce and shows a
  dropdown (suggestions) or an inline "Did you mean X?" prompt.

### Known Phase 5 scope limits (intentional, revisited later)

- The embedding and lexical-indexing pipelines are two independent polling
  loops (`indexer-sync`, `embedding-sync`) against the same `documents`
  table - they can and will drift slightly out of sync with each other
  (e.g. a document embedded but not yet Tantivy-committed, or vice versa).
  `get_by_source_id` returning `None` for that race is handled (the hit is
  just skipped that request), not treated as an error.
- `total` in the API response still reflects the lexical count only -
  semantic-only hydrated hits aren't counted, since "total matches" is a
  lexical-search concept that doesn't cleanly extend to a similarity-based
  retrieval with no fixed threshold.
- No re-ranking model (e.g. a cross-encoder) - this is "retrieve via two
  paths, blend scores," not a learned re-ranker. That's a reasonable
  Phase 6+ extension if ranking quality needs it.
- ONNX Runtime is wired up but off by default; enabling it requires
  running `export_model_to_onnx()` once (not yet automated into the
  Docker build) - see the module docstring for why that's a deliberate
  manual step for now.
- AI Summary, Automatic Keyword Extraction, Recommendations, and
  Duplicate Detection (the rest of the spec's "AI capabilities") are
  Phase 6.

## What's here in Phase 6

Recommendations, AI Summary, Automatic Keyword Extraction, Duplicate
Detection, advanced filters - plus one real bug fix and one real
architectural gap closed along the way.

### Bug fix: the fresh-startup 500 error

On a completely fresh `docker compose up --build`, `backend` and
`indexer-sync` both start as soon as Postgres is healthy - they don't
depend on each other. Both try to open the same (initially empty) Tantivy
index directory at roughly the same moment. `Index::open_or_create` has a
check-then-create window, and if both processes hit "no meta.json yet" at
once, one can lose that race. Previously, that error propagated straight
to an `.expect(...)` in `main.rs`, which panicked and crashed the whole
container; with `restart: unless-stopped`, the backend would crash-loop,
and the frontend's Next.js proxy - unable to reach it - returned a 500 of
its own. **That's the "frontend gives a 500" symptom.**

Fix: `indexer::SearchEngine::open` now retries the open/create call (up to
10 attempts, 300ms apart) instead of failing on the first lost race - see
`open_or_create_with_retry`'s doc comment in `reader.rs`. Also added
`tower_http::catch_panic::CatchPanicLayer` to api-gateway as defense in
depth, so any *other* unexpected panic in a handler returns a clean 500
for that one request instead of taking the whole process down.

### Architectural gap fix: indexer-sync now sees updates, not just new rows

Since Phase 4, the crawler re-crawls and *updates* existing rows (to
refresh `star_count`). But indexer-sync's cursor was `WHERE id >
last_document_id` - an id-based cursor never revisits a row it has
already passed, so those updates were silently invisible to search the
whole time. Phase 6 makes this precise gap matter even more: a summary
gets attached to a document *after* it was first indexed, which the same
id-based cursor would also miss forever.

Fix (migration `0006_summaries_and_duplicates.sql` + `document-store` +
`indexer`): every row now has an `updated_at`, bumped explicitly by the
crawler's upsert on every real change. `indexer-sync`'s cursor is now
`WHERE updated_at > last_synced_updated_at`. `embedding-sync`'s own cursor
deliberately stays id-based and unchanged - it only ever needs "what's
new", and its own summary-writing UPDATE (which does bump `updated_at`,
for indexer-sync's benefit) can't create a self-triggering loop since
embedding-sync doesn't read based on `updated_at` at all.

### Recommendations

- **Similar documents** - Phase 5's embeddings, reused: `GET /recommend`
  on the Python service looks a document's point up in Qdrant by its
  `(source, source_id)` payload (via `scroll` + filter, no separate
  Postgres lookup needed from that service) and searches for its nearest
  neighbors. No new model, no new infrastructure.
- **Related authors** - a plain Postgres query using array-overlap
  (`authors && $1`) - "people who wrote this also wrote..." doesn't need
  a model at all.
- Both are combined in one new endpoint: `GET /recommendations?source=arxiv&source_id=2401.12345`.

### AI Summary (extractive, not generative)

`semantic-search/app/summarize.py` splits a document into sentences,
embeds each with the same model already loaded for semantic search, and
picks the sentences closest to the embedding centroid (a simplified,
embedding-based cousin of TextRank) - in original sentence order. This is
a deliberate choice **not** to call an LLM API: it keeps the whole stack
self-contained (open models, self-hosted vector DB, no external paid
dependency, no new failure mode). The trade-off is honest: it's real
sentences lifted from the source, not a paraphrase. Computed once by
`embedding-sync` right after a document is embedded; documents too short
to usefully summarize (e.g. a one-line GitHub description) simply get no
summary rather than a fabricated one.

### Automatic Keyword Extraction

Pure Rust, no model, no network call: `indexer/src/keywords.rs` implements
RAKE (Rapid Automatic Keyword Extraction) - split content into candidate
phrases at stopwords, score words by co-occurrence degree over frequency,
score phrases as the sum of their words' scores, keep the top N. Runs at
index time for every document, so it's always in sync with whatever
content that Tantivy segment has.

### Duplicate Detection

`embedding-sync` checks each newly-embedded document against Qdrant for
near-duplicates (cosine similarity ≥ 0.97) and records matches in the new
`duplicate_candidates` table. **Deliberately does not auto-merge or hide
anything** - flagging is cheap and safe; auto-merging two "duplicate"
research papers or repos on a similarity heuristic alone risks real false
positives. `GET /duplicates` is a transparency view for a human to review
flagged pairs.

### Advanced Filters

`?source=arxiv&language=en&year_from=2023&year_to=2026&min_citations=10&min_stars=500&tag=cs.LG`
- `source` and `language` are cheap exact-match Tantivy `TermQuery`
filters (same pattern as Phase 3's source filter); year range,
min-citations, min-stars, and tag are applied as a post-retrieval filter
in `api-gateway/src/filters.rs` on the combined lexical+semantic candidate
pool, before ranking.

### Known Phase 6 scope limits (intentional, revisited later)

- Year/citation/star/tag filters apply within the retrieved candidate
  pool (bounded by `MAX_CANDIDATE_POOL`, see routes/search.rs), not as
  true Tantivy range queries - a very narrow filter combined with a broad
  query could in theory filter out everything in the pool even though
  matching documents exist further down the full result set. Documented
  in `filters.rs`'s doc comment rather than fixed now, to keep this phase
  scoped to "filters exist and work for realistic queries."
- Duplicate detection is checked once, right when a document is first
  embedded - it won't retroactively re-scan the whole corpus if you lower
  the similarity threshold later. A one-off `--rescan` admin command would
  be a natural Phase 7 addition.
- AI Summary is extractive; an LLM-based abstractive summary is a
  reasonable future upgrade but a deliberate scope cut here (see above).
- Recommendations use Qdrant's `scroll` lookup by payload filter on every
  request rather than caching a document's own vector anywhere - fine at
  today's data volumes, would want caching at real scale.

## Running it

### Option A - everything in Docker

```bash
cp .env.example .env
docker compose -f infra/docker-compose.yml up --build
```

This now brings up Postgres, Redis, backend, frontend, crawler, indexer,
**Qdrant, semantic-search, and embedding-sync**. First boot takes longer
than earlier phases - the semantic-search image downloads the embedding
model (~80MB) on first startup.

Compare lexical-only vs. hybrid (lexical + semantic) results for the same
query:

```bash
curl "http://localhost:8080/search?q=neural%20network%20optimization&limit=5" | jq
curl "http://localhost:8080/search?q=neural%20network%20optimization&semantic=false&limit=5" | jq
```

Try typeahead and spell correction directly:

```bash
curl "http://localhost:8080/suggest?q=transf"
curl "http://localhost:8080/suggest?q=tranformer"   # -> did_you_mean: "transformer"
```

Check the semantic service and Qdrant on their own:

```bash
curl http://localhost:8001/health
curl http://localhost:6333/collections/documents
```

To lean the ranking harder toward meaning-based matches over exact terms:

```bash
RANKING_WEIGHT_SEMANTIC=0.5 RANKING_WEIGHT_RELEVANCE=0.2 \
  docker compose -f infra/docker-compose.yml up -d --no-deps backend
```

Try Phase 6's recommendations, duplicate view, and advanced filters:

```bash
# Similar documents + related authors for a specific arXiv paper
curl "http://localhost:8080/recommendations?source=arxiv&source_id=2401.12345&limit=5" | jq

# Advanced filters: English-language, 2023+, at least 500 GitHub stars
curl "http://localhost:8080/search?q=transformer&language=en&year_from=2023&min_stars=500" | jq

# Review flagged near-duplicate pairs (populated by embedding-sync)
curl "http://localhost:8080/duplicates" | jq
```

### Option B - fast local dev loop

```bash
cp .env.example .env
docker compose -f infra/docker-compose.yml up postgres redis qdrant
```

In separate terminals:

```bash
cd crawler && cargo run -- seed && cargo run -- run
```

```bash
cd backend && cargo run -p indexer --bin indexer-sync     # lexical index sync
```

```bash
cd semantic-search
pip install -r requirements.txt
SERVICE_ROLE=api uvicorn app.main:app --port 8001          # semantic API
```

```bash
cd semantic-search
SERVICE_ROLE=sync python -m app.sync                       # embedding sync loop
```

```bash
cd backend
export SEMANTIC_SEARCH_URL=http://localhost:8001
cargo run -p api-gateway                                   # serves /search, /suggest on :8080
```

```bash
cd frontend && npm install && npm run dev                  # UI on :3000
```

## Next phase

**Phase 7** is production readiness: swapping the polling-based sync loops
for a NATS/Kafka-driven push model, an Analytics Dashboard (document
counts, crawl throughput, popular queries, response times), Prometheus +
Grafana monitoring, and general performance/scaling work - the pieces
needed to run this beyond a single-machine Docker Compose deployment.
