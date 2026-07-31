"use client";

import { useState } from "react";
import type { SearchFilters } from "@/lib/api-client";

interface FiltersProps {
  onChange: (filters: SearchFilters) => void;
}

export default function Filters({ onChange }: FiltersProps) {
  const [open, setOpen] = useState(false);
  const [language, setLanguage] = useState("");
  const [yearFrom, setYearFrom] = useState("");
  const [yearTo, setYearTo] = useState("");
  const [minStars, setMinStars] = useState("");
  const [minCitations, setMinCitations] = useState("");
  const [tag, setTag] = useState("");

  function emit(overrides: Partial<Record<string, string>> = {}) {
    const values = {
      language,
      yearFrom,
      yearTo,
      minStars,
      minCitations,
      tag,
      ...overrides,
    };
    onChange({
      language: values.language || undefined,
      yearFrom: values.yearFrom ? Number(values.yearFrom) : undefined,
      yearTo: values.yearTo ? Number(values.yearTo) : undefined,
      minStars: values.minStars ? Number(values.minStars) : undefined,
      minCitations: values.minCitations ? Number(values.minCitations) : undefined,
      tag: values.tag || undefined,
    });
  }

  return (
    <div className="w-full max-w-2xl text-sm">
      <button
        type="button"
        onClick={() => setOpen((o) => !o)}
        className="text-xs text-gray-500 hover:text-gray-800"
      >
        {open ? "Hide filters" : "Advanced filters"}
      </button>

      {open && (
        <div className="mt-2 grid grid-cols-2 gap-2 rounded-lg border border-gray-200 p-3 sm:grid-cols-3">
          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Language</span>
            <input
              value={language}
              onChange={(e) => {
                setLanguage(e.target.value);
                emit({ language: e.target.value });
              }}
              placeholder="en"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Year from</span>
            <input
              value={yearFrom}
              onChange={(e) => {
                setYearFrom(e.target.value);
                emit({ yearFrom: e.target.value });
              }}
              placeholder="2020"
              inputMode="numeric"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Year to</span>
            <input
              value={yearTo}
              onChange={(e) => {
                setYearTo(e.target.value);
                emit({ yearTo: e.target.value });
              }}
              placeholder="2026"
              inputMode="numeric"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Min GitHub stars</span>
            <input
              value={minStars}
              onChange={(e) => {
                setMinStars(e.target.value);
                emit({ minStars: e.target.value });
              }}
              placeholder="100"
              inputMode="numeric"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Min citations</span>
            <input
              value={minCitations}
              onChange={(e) => {
                setMinCitations(e.target.value);
                emit({ minCitations: e.target.value });
              }}
              placeholder="10"
              inputMode="numeric"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>

          <label className="flex flex-col gap-1">
            <span className="text-xs text-gray-500">Tag</span>
            <input
              value={tag}
              onChange={(e) => {
                setTag(e.target.value);
                emit({ tag: e.target.value });
              }}
              placeholder="cs.LG"
              className="rounded border border-gray-300 px-2 py-1 text-sm"
            />
          </label>
        </div>
      )}
    </div>
  );
}
