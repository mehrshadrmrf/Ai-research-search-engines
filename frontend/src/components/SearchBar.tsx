"use client";

import { useEffect, useRef, useState } from "react";
import { suggest, type SearchMode } from "@/lib/api-client";

interface SearchBarProps {
  initialQuery?: string;
  initialMode?: SearchMode;
  onSearch: (query: string, mode: SearchMode) => void;
  isLoading?: boolean;
}

const MODES: { value: SearchMode; label: string }[] = [
  { value: "full_text", label: "Full Text" },
  { value: "prefix", label: "Prefix" },
  { value: "wildcard", label: "Wildcard" },
  { value: "fuzzy", label: "Fuzzy" },
];

const SUGGEST_DEBOUNCE_MS = 200;

export default function SearchBar({
  initialQuery = "",
  initialMode = "full_text",
  onSearch,
  isLoading = false,
}: SearchBarProps) {
  const [query, setQuery] = useState(initialQuery);
  const [mode, setMode] = useState<SearchMode>(initialMode);
  const [suggestions, setSuggestions] = useState<string[]>([]);
  const [didYouMean, setDidYouMean] = useState<string | null>(null);
  const [showDropdown, setShowDropdown] = useState(false);
  const debounceRef = useRef<ReturnType<typeof setTimeout>>();


  useEffect(() => {
    if (debounceRef.current) clearTimeout(debounceRef.current);

    const trimmed = query.trim();
    if (trimmed.length < 2) {
      setSuggestions([]);
      setDidYouMean(null);
      return;
    }

    debounceRef.current = setTimeout(async () => {
      try {
        const res = await suggest(trimmed, 6);
        setSuggestions(res.suggestions.map((s) => s.term));
        setDidYouMean(res.did_you_mean);
      } catch {

        setSuggestions([]);
        setDidYouMean(null);
      }
    }, SUGGEST_DEBOUNCE_MS);

    return () => {
      if (debounceRef.current) clearTimeout(debounceRef.current);
    };
  }, [query]);

  function runSearch(q: string) {
    if (!q.trim()) return;
    setShowDropdown(false);
    onSearch(q.trim(), mode);
  }

  function handleSubmit(e: React.FormEvent) {
    e.preventDefault();
    runSearch(query);
  }

  function pickSuggestion(term: string) {
    setQuery(term);
    runSearch(term);
  }

  return (
    <div className="relative w-full max-w-2xl">
      <form onSubmit={handleSubmit} className="flex w-full flex-col gap-3">
        <div className="flex gap-2">
          <input
            type="text"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            onFocus={() => setShowDropdown(true)}
            onBlur={() => setTimeout(() => setShowDropdown(false), 150)}
            placeholder="Search papers, repos, models…"
            className="flex-1 rounded-lg border border-gray-300 px-4 py-2.5 text-sm focus:border-gray-500 focus:outline-none"
          />
          <button
            type="submit"
            disabled={isLoading}
            className="rounded-lg bg-gray-900 px-5 py-2.5 text-sm font-medium text-white hover:bg-gray-700 disabled:opacity-50"
          >
            {isLoading ? "Searching…" : "Search"}
          </button>
        </div>

        <div className="flex gap-1 text-xs">
          {MODES.map((m) => (
            <button
              key={m.value}
              type="button"
              onClick={() => setMode(m.value)}
              className={`rounded-full px-3 py-1 ${
                mode === m.value
                  ? "bg-gray-900 text-white"
                  : "bg-gray-100 text-gray-600 hover:bg-gray-200"
              }`}
            >
              {m.label}
            </button>
          ))}
        </div>
      </form>

      {showDropdown && suggestions.length > 0 && (
        <ul className="absolute z-10 mt-1 w-full rounded-lg border border-gray-200 bg-white shadow-sm">
          {suggestions.map((term) => (
            <li key={term}>
              <button
                type="button"

                onMouseDown={() => pickSuggestion(term)}
                className="block w-full px-4 py-2 text-left text-sm hover:bg-gray-50"
              >
                {term}
              </button>
            </li>
          ))}
        </ul>
      )}

      {showDropdown && suggestions.length === 0 && didYouMean && (
        <div className="absolute z-10 mt-1 w-full rounded-lg border border-gray-200 bg-white px-4 py-2 text-sm text-gray-600 shadow-sm">
          Did you mean{" "}
          <button
            type="button"
            onMouseDown={() => pickSuggestion(didYouMean)}
            className="font-medium text-blue-700 hover:underline"
          >
            {didYouMean}
          </button>
          ?
        </div>
      )}
    </div>
  );
}
