import { Search, ShieldCheck, Store } from "lucide-react";
import { useMemo, useState } from "react";
import { Card, SectionHeader } from "../components/Panel";
import { CompatibilityBadge, PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import {
  SAMPLE_CATALOG_ENTRIES,
  type PreviewCatalogGame,
} from "../data/previewCatalog";

const CATEGORIES: Array<"All" | PreviewCatalogGame["category"]> = [
  "All",
  "Battle Royale",
  "Open Source",
  "Utilities",
];

export function StoreView() {
  const [query, setQuery] = useState("");
  const [category, setCategory] =
    useState<(typeof CATEGORIES)[number]>("All");
  const [selectedId, setSelectedId] = useState<string>(
    SAMPLE_CATALOG_ENTRIES[0].id
  );

  const filtered = useMemo(() => {
    const q = query.trim().toLowerCase();
    return SAMPLE_CATALOG_ENTRIES.filter((item) => {
      const matchesCat = category === "All" || item.category === category;
      const matchesQuery =
        !q ||
        item.title.toLowerCase().includes(q) ||
        item.id.toLowerCase().includes(q) ||
        item.publisher.toLowerCase().includes(q);
      return matchesCat && matchesQuery;
    });
  }, [query, category]);

  const selectedGame =
    SAMPLE_CATALOG_ENTRIES.find((g) => g.id === selectedId) ??
    filtered[0] ??
    SAMPLE_CATALOG_ENTRIES[0];

  return (
    <div className="space-y-6">
      <SectionHeader
        title="FF Store"
        subtitle="Discover legally distributable free, open-source, and authorized publisher Android games without mandatory account registration."
        actions={<StatusPill label="Phase 2 Preview Catalogue" tone="violet" />}
      />

      <PreviewNoticeBanner
        title="Local Development Preview Data (Catalogue Backend Scheduled in Phase 6)"
        detail="Entries below demonstrate FF Store filtering, ABI metadata, and compatibility policies. No Google Play scraping or unverified binary downloads are enabled."
      />

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="relative flex-1 sm:max-w-md">
          <Search className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-zinc-500" />
          <input
            type="search"
            value={query}
            onChange={(e) => setQuery(e.target.value)}
            placeholder="Search games or package ID..."
            className="w-full rounded-lg border border-zinc-800 bg-[#10131d] py-2 pl-9 pr-3 text-sm text-zinc-100 placeholder:text-zinc-500 focus:border-cyan-500/50 focus:outline-none"
          />
        </div>

        <div className="flex flex-wrap gap-1.5">
          {CATEGORIES.map((cat) => (
            <button
              key={cat}
              type="button"
              onClick={() => setCategory(cat)}
              className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
                category === cat
                  ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-200"
                  : "border-zinc-800 bg-[#10131d] text-zinc-400 hover:text-zinc-200"
              }`}
            >
              {cat}
            </button>
          ))}
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="space-y-3 lg:col-span-2">
          {filtered.length === 0 ? (
            <Card>
              <div className="py-8 text-center text-sm text-zinc-400">
                No catalogue entries match "{query}".
              </div>
            </Card>
          ) : (
            filtered.map((game) => {
              const isSelected = selectedGame.id === game.id;
              return (
                <button
                  key={game.id}
                  type="button"
                  onClick={() => setSelectedId(game.id)}
                  className={`flex w-full flex-col gap-3 rounded-xl border p-4 text-left transition-all ${
                    isSelected
                      ? "border-violet-500/50 bg-gradient-to-r from-violet-500/10 to-[#10131d]"
                      : "border-zinc-800/80 bg-[#10131d] hover:border-zinc-700"
                  }`}
                >
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="flex items-center gap-3">
                      <div className="flex h-10 w-10 items-center justify-center rounded-lg border border-zinc-700/80 bg-[#0b0d14] text-cyan-300">
                        <Store className="h-5 w-5" />
                      </div>
                      <div>
                        <div className="flex items-center gap-2">
                          <span className="text-sm font-semibold text-white">
                            {game.title}
                          </span>
                          {game.featured && (
                            <StatusPill label="Featured Target" tone="cyan" />
                          )}
                        </div>
                        <div className="text-xs text-zinc-400">
                          {game.publisher} • {game.category}
                        </div>
                      </div>
                    </div>
                    <CompatibilityBadge status={game.compatibilityStatus} />
                  </div>
                  <p className="text-xs leading-relaxed text-zinc-300">
                    {game.summary}
                  </p>
                </button>
              );
            })
          )}
        </div>

        <Card className="h-fit">
          <div className="flex items-center justify-between">
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
              Package Details
            </span>
            <ShieldCheck className="h-4 w-4 text-cyan-400" />
          </div>

          <h2 className="mt-3 text-lg font-semibold text-white">
            {selectedGame.title}
          </h2>
          <p className="mt-0.5 font-mono text-xs text-zinc-400">
            {selectedGame.id}
          </p>

          <dl className="mt-4 space-y-2.5 text-xs">
            <div className="flex justify-between border-b border-zinc-800/70 pb-2">
              <dt className="text-zinc-400">Distribution Policy</dt>
              <dd className="text-zinc-200">{selectedGame.distribution}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/70 pb-2">
              <dt className="text-zinc-400">Version</dt>
              <dd className="text-zinc-200">{selectedGame.version}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/70 pb-2">
              <dt className="text-zinc-400">Estimated Size</dt>
              <dd className="text-zinc-200">{selectedGame.sizeLabel}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/70 pb-2">
              <dt className="text-zinc-400">Min Android</dt>
              <dd className="text-zinc-200">{selectedGame.minAndroid}</dd>
            </div>
            <div className="flex justify-between">
              <dt className="text-zinc-400">Native ABIs</dt>
              <dd className="font-mono text-zinc-200">
                {selectedGame.abis.join(", ")}
              </dd>
            </div>
          </dl>

          <button
            type="button"
            disabled
            className="mt-5 w-full cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 py-2 text-xs font-medium text-zinc-500"
          >
            Download Available in Phase 6 / 7
          </button>
        </Card>
      </div>
    </div>
  );
}
