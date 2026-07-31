export interface ScoreBreakdown {
  relevance: number;
  semantic: number;
  popularity: number;
  freshness: number;
  quality: number;
  final_score: number;
}

export interface SearchHit {
  id: string;
  source: string;
  source_id: string;
  url: string;
  title: string;
  authors: string[];
  tags: string[];
  language: string | null;
  snippet: string;

  score: number;
  published_at: string | null;
  citation_count: number;
  star_count: number;
  content_length: number;
  scores: ScoreBreakdown;

  summary: string;

  keywords: string[];
}

export interface SearchFilters {
  language?: string;
  yearFrom?: number;
  yearTo?: number;
  minCitations?: number;
  minStars?: number;
  tag?: string;
}

export interface SearchResponse {
  query: string;
  mode: string;
  total: number;
  limit: number;
  offset: number;
  results: SearchHit[];
}

export type SearchMode = "full_text" | "prefix" | "wildcard" | "fuzzy";

export async function search(
  query: string,
  opts: {
    mode?: SearchMode;
    source?: string;
    limit?: number;
    offset?: number;
    semantic?: boolean;
    filters?: SearchFilters;
  } = {}
): Promise<SearchResponse> {
  const params = new URLSearchParams({ q: query });
  if (opts.mode) params.set("mode", opts.mode);
  if (opts.source) params.set("source", opts.source);
  if (opts.limit) params.set("limit", String(opts.limit));
  if (opts.offset) params.set("offset", String(opts.offset));
  if (opts.semantic === false) params.set("semantic", "false");

  const f = opts.filters;
  if (f?.language) params.set("language", f.language);
  if (f?.yearFrom) params.set("year_from", String(f.yearFrom));
  if (f?.yearTo) params.set("year_to", String(f.yearTo));
  if (f?.minCitations) params.set("min_citations", String(f.minCitations));
  if (f?.minStars) params.set("min_stars", String(f.minStars));
  if (f?.tag) params.set("tag", f.tag);

  const res = await fetch(`/api/search?${params.toString()}`, {
    cache: "no-store",
  });

  if (!res.ok) {
    const body = await res.json().catch(() => ({}));
    throw new Error(body.error || `search request failed with status ${res.status}`);
  }

  return res.json();
}

export interface SimilarDocument {
  source: string;
  source_id: string;
  title: string;
  url: string;
  similarity: number;
}

export interface RelatedAuthorDocument {
  source: string;
  source_id: string;
  title: string;
  url: string;
  authors: string[];
}

export interface RecommendationsResponse {
  source: string;
  source_id: string;
  similar_documents: SimilarDocument[];
  related_authors: RelatedAuthorDocument[];
}


export async function getRecommendations(
  source: string,
  sourceId: string,
  limit = 6
): Promise<RecommendationsResponse> {
  const params = new URLSearchParams({ source, source_id: sourceId, limit: String(limit) });
  const res = await fetch(`/api/recommendations?${params.toString()}`, { cache: "no-store" });

  if (!res.ok) {
    throw new Error(`recommendations request failed with status ${res.status}`);
  }

  return res.json();
}

export interface SuggestResponse {
  query: string;
  suggestions: { term: string; doc_freq: number }[];
  did_you_mean: string | null;
}


export async function suggest(prefix: string, limit = 8): Promise<SuggestResponse> {
  const params = new URLSearchParams({ q: prefix, limit: String(limit) });
  const res = await fetch(`/api/suggest?${params.toString()}`, { cache: "no-store" });

  if (!res.ok) {
    throw new Error(`suggest request failed with status ${res.status}`);
  }

  return res.json();
}
