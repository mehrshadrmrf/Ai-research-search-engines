"use client";

import { useState } from "react";
import SearchBar from "@/components/SearchBar";
import ResultCard from "@/components/ResultCard";
import Filters from "@/components/Filters";
import { search, type SearchHit, type SearchMode, type SearchFilters } from "@/lib/api-client";

export default function Home() {
  const [results, setResults] = useState<SearchHit[] | null>(null);
  const [total, setTotal] = useState(0);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [lastQuery, setLastQuery] = useState("");
  const [filters, setFilters] = useState<SearchFilters>({});

  async function runSearch(query: string, mode: SearchMode, activeFilters: SearchFilters) {
    setLoading(true);
    setError(null);
    setLastQuery(query);
    try {
      const res = await search(query, { mode, limit: 20, filters: activeFilters });
      setResults(res.results);
      setTotal(res.total);
    } catch (e) {
      setError(e instanceof Error ? e.message : "search failed");
      setResults(null);
    } finally {
      setLoading(false);
    }
  }

  function handleSearch(query: string, mode: SearchMode) {
    runSearch(query, mode, filters);
  }

  function handleFiltersChange(next: SearchFilters) {
    setFilters(next);

    if (lastQuery) runSearch(lastQuery, "full_text", next);
  }

  return (
    <main className="mx-auto flex min-h-screen max-w-3xl flex-col items-center gap-6 px-6 py-16">
      <div className="text-center">
        <h1 className="text-3xl font-bold">AI Research Search Engine</h1>
        <p className="mt-1 text-sm text-gray-500">
          Semantic search across arXiv, GitHub, and more - recommendations,
          AI summaries, and advanced filters are live.
        </p>
      </div>

      <SearchBar onSearch={handleSearch} isLoading={loading} />
      <Filters onChange={handleFiltersChange} />

      {error && (
        <p className="rounded-lg bg-red-50 px-4 py-2 text-sm text-red-700">{error}</p>
      )}

      {results !== null && !error && (
        <div className="w-full max-w-2xl">
          <p className="mb-3 text-sm text-gray-500">
            {total} result{total === 1 ? "" : "s"} for &ldquo;{lastQuery}&rdquo;
          </p>

          {results.length === 0 ? (
            <p className="text-sm text-gray-500">
              No matches yet - the crawler and indexer may still be catching up,
              or a filter may be excluding everything. Try again in a minute, a
              broader term, or loosen the filters.
            </p>
          ) : (
            <div className="flex flex-col gap-3">
              {results.map((hit) => (
                <ResultCard key={`${hit.source}:${hit.id}`} hit={hit} />
              ))}
            </div>
          )}
        </div>
      )}
    </main>
  );
}
