"use client";

import { useState } from "react";
import { getRecommendations, type SearchHit, type RecommendationsResponse } from "@/lib/api-client";

const SOURCE_LABELS: Record<string, string> = {
  arxiv: "arXiv",
  github: "GitHub",
};

export default function ResultCard({ hit }: { hit: SearchHit }) {
  const [recs, setRecs] = useState<RecommendationsResponse | null>(null);
  const [loadingRecs, setLoadingRecs] = useState(false);
  const [showRecs, setShowRecs] = useState(false);

  async function toggleRecommendations() {
    if (showRecs) {
      setShowRecs(false);
      return;
    }
    setShowRecs(true);
    if (recs) return; 

    setLoadingRecs(true);
    try {
      const result = await getRecommendations(hit.source, hit.source_id);
      setRecs(result);
    } catch {
      setRecs(null);
    } finally {
      setLoadingRecs(false);
    }
  }

  return (
    <article className="rounded-lg border border-gray-200 p-4 hover:border-gray-300">
      <div className="mb-1 flex items-center gap-2 text-xs text-gray-500">
        <span className="rounded bg-gray-100 px-2 py-0.5 font-medium">
          {SOURCE_LABELS[hit.source] ?? hit.source}
        </span>
        {hit.language && <span>{hit.language}</span>}
        {hit.star_count > 0 && <span>★ {hit.star_count.toLocaleString()}</span>}
        {hit.citation_count > 0 && <span>{hit.citation_count.toLocaleString()} citations</span>}
        <span
          className="ml-auto cursor-help"
          title={`relevance ${hit.scores.relevance.toFixed(2)} · semantic ${hit.scores.semantic.toFixed(2)} · popularity ${hit.scores.popularity.toFixed(2)} · freshness ${hit.scores.freshness.toFixed(2)} · quality ${hit.scores.quality.toFixed(2)}`}
        >
          rank score {hit.scores.final_score.toFixed(2)}
        </span>
      </div>

      <a
        href={hit.url}
        target="_blank"
        rel="noopener noreferrer"
        className="text-lg font-semibold text-blue-700 hover:underline"
      >
        {hit.title}
      </a>

      {hit.authors.length > 0 && (
        <p className="mt-0.5 text-sm text-gray-600">{hit.authors.join(", ")}</p>
      )}

      {/* */}
      {hit.summary ? (
        <p className="mt-2 text-sm text-gray-700">
          <span className="mr-1 rounded bg-indigo-50 px-1.5 py-0.5 text-xs font-medium text-indigo-700">
            AI summary
          </span>
          {hit.summary}
        </p>
      ) : (
        hit.snippet && (

          <p
            className="mt-2 text-sm text-gray-700"
            dangerouslySetInnerHTML={{ __html: hit.snippet }}
          />
        )
      )}

      {(hit.tags.length > 0 || hit.keywords.length > 0) && (
        <div className="mt-2 flex flex-wrap gap-1">
          {hit.tags.slice(0, 6).map((tag) => (
            <span key={`tag-${tag}`} className="rounded bg-gray-50 px-2 py-0.5 text-xs text-gray-500">
              {tag}
            </span>
          ))}
          {hit.keywords.slice(0, 5).map((kw) => (
            <span
              key={`kw-${kw}`}
              className="rounded bg-indigo-50/60 px-2 py-0.5 text-xs text-indigo-600"
              title="Automatically extracted keyword"
            >
              {kw}
            </span>
          ))}
        </div>
      )}

      <button
        type="button"
        onClick={toggleRecommendations}
        className="mt-2 text-xs text-blue-700 hover:underline"
      >
        {showRecs ? "Hide similar" : "Show similar"}
      </button>

      {showRecs && (
        <div className="mt-2 rounded-lg bg-gray-50 p-3 text-sm">
          {loadingRecs && <p className="text-gray-500">Loading recommendations…</p>}

          {!loadingRecs && recs && (
            <>
              {recs.similar_documents.length > 0 && (
                <div className="mb-2">
                  <p className="mb-1 text-xs font-medium text-gray-500">Similar documents</p>
                  <ul className="flex flex-col gap-1">
                    {recs.similar_documents.map((d) => (
                      <li key={`${d.source}:${d.source_id}`}>
                        <a
                          href={d.url}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="text-blue-700 hover:underline"
                        >
                          {d.title}
                        </a>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {recs.related_authors.length > 0 && (
                <div>
                  <p className="mb-1 text-xs font-medium text-gray-500">More from these authors</p>
                  <ul className="flex flex-col gap-1">
                    {recs.related_authors.map((d) => (
                      <li key={`${d.source}:${d.source_id}`}>
                        <a
                          href={d.url}
                          target="_blank"
                          rel="noopener noreferrer"
                          className="text-blue-700 hover:underline"
                        >
                          {d.title}
                        </a>
                      </li>
                    ))}
                  </ul>
                </div>
              )}

              {recs.similar_documents.length === 0 && recs.related_authors.length === 0 && (
                <p className="text-gray-500">No recommendations found yet.</p>
              )}
            </>
          )}
        </div>
      )}
    </article>
  );
}
