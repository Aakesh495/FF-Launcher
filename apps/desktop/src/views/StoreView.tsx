import { Search, ShieldCheck, Store } from "lucide-react";
import { useEffect, useMemo, useState } from "react";
import type { StoreEntryDto } from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import { SAMPLE_CATALOG_ENTRIES } from "../data/previewCatalog";
import { fetchStoreCatalogue, isTauriRuntime } from "../lib/ipc";

const CATEGORIES = ["All", "Battle Royale", "Open Source", "Utilities"] as const;

function fallbackEntries(): StoreEntryDto[] {
  return SAMPLE_CATALOG_ENTRIES.map((g) => ({
    id: g.id,
    packageName: g.id,
    title: g.title,
    publisher: g.publisher,
    category: g.category,
    distributionSource: g.distribution,
    version: g.version,
    sizeBytes: null,
    minAndroidApi: 24,
    supportedAbis: g.abis,
    featured: Boolean(g.featured),
    popular: false,
    recentlyAdded: false,
    downloadUrl: null,
    sha256: null,
    compatibilityNote: g.summary,
    description: g.summary,
  }));
}

export function StoreView() {
  const [query, setQuery] = useState("");
  const [category, setCategory] =
    useState<(typeof CATEGORIES)[number]>("All");
  const [entries, setEntries] = useState<StoreEntryDto[]>(() => fallbackEntries());
  const [policyNote, setPolicyNote] = useState(
    "Local development catalogue for Phase 6. Contains only authorized, open-source, or explicit test entries."
  );
  const [catalogueVersion, setCatalogueVersion] = useState("preview");
  const [selectedId, setSelectedId] = useState<string>(entries[0]?.id ?? "");

  useEffect(() => {
    let cancelled = false;
    fetchStoreCatalogue(query, category)
      .then((res) => {
        if (!cancelled && res) {
          setEntries(res.entries);
          setPolicyNote(res.policyNote);
          setCatalogueVersion(res.catalogueVersion);
        }
      })
      .catch(() => {
        // Retain fallback preview entries if invoked outside Tauri
      });
    return () => {
      cancelled = true;
    };
  }, [query, category]);

  const filtered = useMemo(() => {
    if (isTauriRuntime()) {
      return entries;
    }
    const q = query.trim().toLowerCase();
    return entries.filter((item) => {
      const matchesCat = category === "All" || item.category === category;
      const matchesQuery =
        !q ||
        item.title.toLowerCase().includes(q) ||
        item.packageName.toLowerCase().includes(q) ||
        item.publisher.toLowerCase().includes(q);
      return matchesCat && matchesQuery;
    });
  }, [entries, query, category]);

  const selectedGame =
    filtered.find((g) => g.id === selectedId) ?? filtered[0] ?? null;

  return (
    <div className="space-y-6">
      <SectionHeader
        title="FF Store"
        subtitle="Discover legally distributable free, open-source, and authorized publisher Android games without mandatory registration."
        actions={
          <StatusPill
            label={
              isTauriRuntime()
                ? `Dev Catalogue (${catalogueVersion})`
                : "Browser Preview Catalogue"
            }
            tone="violet"
          />
        }
      />

      <PreviewNoticeBanner
        title="Authorized Distribution Policy (`ff-store`)"
        detail={policyNote}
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
              const isSelected = selectedGame?.id === game.id;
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
                    <StatusPill
                      label={
                        game.supportedAbis.includes("x86_64")
                          ? "x86_64 Compatible"
                          : "ARM-Only (Needs Translation)"
                      }
                      tone={
                        game.supportedAbis.includes("x86_64")
                          ? "emerald"
                          : "amber"
                      }
                    />
                  </div>
                  <p className="text-xs leading-relaxed text-zinc-300">
                    {game.compatibilityNote}
                  </p>
                </button>
              );
            })
          )}
        </div>

        {selectedGame && (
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
              {selectedGame.packageName}
            </p>

            <dl className="mt-4 space-y-2.5 text-xs">
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Distribution Source</dt>
                <dd className="font-mono text-zinc-200">
                  {selectedGame.distributionSource}
                </dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Version</dt>
                <dd className="text-zinc-200">{selectedGame.version}</dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Size</dt>
                <dd className="text-zinc-200">
                  {selectedGame.sizeBytes
                    ? `${(selectedGame.sizeBytes / (1024 * 1024)).toFixed(1)} MB`
                    : "Pending authorized source"}
                </dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Min Android API</dt>
                <dd className="text-zinc-200">API {selectedGame.minAndroidApi}</dd>
              </div>
              <div className="flex justify-between">
                <dt className="text-zinc-400">Native ABIs</dt>
                <dd className="font-mono text-zinc-200">
                  {selectedGame.supportedAbis.join(", ")}
                </dd>
              </div>
            </dl>

            <button
              type="button"
              disabled={!selectedGame.downloadUrl}
              className="mt-5 w-full cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 py-2 text-xs font-medium text-zinc-500"
            >
              {selectedGame.downloadUrl
                ? "Download Package"
                : "No Authorized Download URL Configured"}
            </button>
          </Card>
        )}
      </div>
    </div>
  );
}
