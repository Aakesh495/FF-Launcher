import {
  ChevronLeft,
  ChevronRight,
  Download,
  Pause,
  Play,
  RefreshCw,
  Search,
  ShieldCheck,
  Sparkles,
  Store,
  X,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type {
  DownloadRecordDto,
  StoreEntryViewItemDto,
} from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import { SAMPLE_CATALOG_ENTRIES } from "../data/previewCatalog";
import {
  cancelDownload,
  fetchStorePage,
  installDownloadedApk,
  isTauriRuntime,
  pauseDownload,
  resumeDownload,
  startStoreDownload,
  subscribeDownloadProgress,
} from "../lib/ipc";

const DEFAULT_CATEGORIES = ["All", "Battle Royale", "Open Source", "Utilities"];
const PAGE_SIZE = 4;

function previewItems(): StoreEntryViewItemDto[] {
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
    artworkAccent: "from-violet-600/30 via-cyan-500/20 to-zinc-900",
    tags: [g.category],
    compatibilityNote: g.summary,
    description: g.summary,
    installStatus: "available",
    downloadId: null,
    downloadedBytes: 0,
    totalBytes: null,
  }));
}

function artworkInitials(title: string): string {
  return title
    .split(/\s+/)
    .slice(0, 2)
    .map((w) => w[0]?.toUpperCase() ?? "")
    .join("");
}

function statusTone(
  status: string
): "emerald" | "cyan" | "amber" | "red" | "violet" | "neutral" {
  switch (status) {
    case "installed":
    case "downloaded":
    case "completed":
      return "emerald";
    case "downloading":
    case "installing":
    case "queued":
      return "cyan";
    case "paused":
      return "amber";
    case "failed":
      return "red";
    default:
      return "neutral";
  }
}

export function StoreView() {
  const [query, setQuery] = useState("");
  const [category, setCategory] = useState<string>("All");
  const [featuredOnly, setFeaturedOnly] = useState(false);
  const [page, setPage] = useState(1);
  const [categories, setCategories] = useState<string[]>(DEFAULT_CATEGORIES);
  const [entries, setEntries] = useState<StoreEntryViewItemDto[]>(() =>
    isTauriRuntime() ? [] : previewItems()
  );
  const [totalEntries, setTotalEntries] = useState(entries.length);
  const [totalPages, setTotalPages] = useState(1);
  const [cacheHit, setCacheHit] = useState(false);
  const [loading, setLoading] = useState(() => isTauriRuntime());
  const [policyNote, setPolicyNote] = useState(
    "Authorized & open-source FF Store catalogue. Never scrapes Google Play."
  );
  const [catalogueVersion, setCatalogueVersion] = useState("preview");
  const [selectedId, setSelectedId] = useState<string>(entries[0]?.id ?? "");
  const [actionError, setActionError] = useState<string | null>(null);
  const [installNotice, setInstallNotice] = useState<string | null>(null);
  const [confirmInstallId, setConfirmInstallId] = useState<string | null>(null);
  const [busyAction, setBusyAction] = useState(false);

  const loadPage = useCallback(async () => {
    setLoading(true);
    try {
      const res = await fetchStorePage({
        query,
        category,
        featuredOnly,
        page,
        pageSize: PAGE_SIZE,
      });
      if (res) {
        setEntries(res.entries);
        setCategories(res.categories);
        setTotalEntries(res.totalEntries);
        setTotalPages(res.totalPages);
        setCacheHit(res.cacheHit);
        setPolicyNote(res.policyNote);
        setCatalogueVersion(res.catalogueVersion);
      }
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setLoading(false);
    }
  }, [query, category, featuredOnly, page]);

  useEffect(() => {
    void loadPage();
  }, [loadPage]);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    subscribeDownloadProgress((rec: DownloadRecordDto) => {
      if (cancelled) {
        return;
      }
      setEntries((prev) =>
        prev.map((item) => {
          if (item.id !== rec.gameId && item.downloadId !== rec.id) {
            return item;
          }
          const nextStatus =
            rec.status === "completed"
              ? item.installStatus === "installed"
                ? "installed"
                : "downloaded"
              : rec.status === "cancelled"
                ? "available"
                : rec.status;
          return {
            ...item,
            downloadId: rec.id,
            downloadedBytes: rec.downloadedBytes,
            totalBytes: rec.totalBytes ?? item.totalBytes,
            installStatus: nextStatus,
          };
        })
      );
      if (rec.errorMessage) {
        setActionError(rec.errorMessage);
      }
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  const visibleEntries = useMemo(() => {
    if (isTauriRuntime()) {
      return entries;
    }
    const q = query.trim().toLowerCase();
    return entries.filter((item) => {
      const matchesCat = category === "All" || item.category === category;
      const matchesFeatured = !featuredOnly || item.featured;
      const matchesQuery =
        !q ||
        item.title.toLowerCase().includes(q) ||
        item.packageName.toLowerCase().includes(q) ||
        item.publisher.toLowerCase().includes(q);
      return matchesCat && matchesFeatured && matchesQuery;
    });
  }, [entries, query, category, featuredOnly]);

  const selectedGame =
    visibleEntries.find((g) => g.id === selectedId) ?? visibleEntries[0] ?? null;

  const progressPct =
    selectedGame && selectedGame.totalBytes && selectedGame.totalBytes > 0
      ? Math.min(
          100,
          Math.round(
            (selectedGame.downloadedBytes / selectedGame.totalBytes) * 100
          )
        )
      : 0;

  const runAction = async (fn: () => Promise<void>) => {
    setActionError(null);
    setInstallNotice(null);
    setBusyAction(true);
    try {
      await fn();
      await loadPage();
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyAction(false);
    }
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="FF Store"
        subtitle="Discover authorized free, open-source, and publisher-approved Android games with SHA-256 verification."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            {cacheHit && <StatusPill label="Catalogue Cached" tone="cyan" />}
            <StatusPill
              label={
                isTauriRuntime()
                  ? `Catalogue ${catalogueVersion}`
                  : "Browser Preview Catalogue"
              }
              tone="violet"
            />
          </div>
        }
      />

      <PreviewNoticeBanner
        title="Authorized Distribution Policy (FF Store)"
        detail={policyNote}
      />

      {actionError && (
        <div
          role="alert"
          className="rounded-lg border border-red-500/40 bg-red-950/30 px-4 py-3 text-xs text-red-200"
        >
          {actionError}
        </div>
      )}

      {installNotice && (
        <div
          aria-live="polite"
          className="rounded-lg border border-emerald-500/40 bg-emerald-950/30 px-4 py-3 text-xs text-emerald-200"
        >
          {installNotice}
        </div>
      )}

      <div className="flex flex-col gap-3 sm:flex-row sm:items-center sm:justify-between">
        <div className="relative flex-1 sm:max-w-md">
          <Search
            className="pointer-events-none absolute left-3 top-1/2 h-4 w-4 -translate-y-1/2 text-zinc-400"
            aria-hidden="true"
          />
          <input
            type="search"
            aria-label="Search games or package ID"
            value={query}
            onChange={(e) => {
              setQuery(e.target.value);
              setPage(1);
            }}
            placeholder="Search games, tags, or package ID..."
            className="w-full rounded-lg border border-zinc-800 bg-[#10131d] py-2 pl-9 pr-3 text-sm text-zinc-100 placeholder:text-zinc-400 focus:border-cyan-500/50 focus:outline-none"
          />
        </div>

        <div className="flex flex-wrap items-center gap-1.5">
          <button
            type="button"
            aria-pressed={featuredOnly}
            onClick={() => {
              setFeaturedOnly((v) => !v);
              setPage(1);
            }}
            className={`inline-flex items-center gap-1 rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
              featuredOnly
                ? "border-violet-500/50 bg-violet-500/20 text-violet-100"
                : "border-zinc-800 bg-[#10131d] text-zinc-300 hover:text-white"
            }`}
          >
            <Sparkles className="h-3.5 w-3.5" aria-hidden="true" />
            Featured
          </button>

          {categories.map((cat) => (
            <button
              key={cat}
              type="button"
              aria-pressed={category === cat}
              onClick={() => {
                setCategory(cat);
                setPage(1);
              }}
              className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
                category === cat
                  ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-100"
                  : "border-zinc-800 bg-[#10131d] text-zinc-300 hover:text-white"
              }`}
            >
              {cat}
            </button>
          ))}
        </div>
      </div>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <div className="space-y-3 lg:col-span-2">
          {loading && visibleEntries.length === 0 ? (
            <Card>
              <div
                role="status"
                aria-live="polite"
                className="flex items-center justify-center gap-2 py-8 text-sm text-zinc-300"
              >
                <RefreshCw className="h-4 w-4 animate-spin text-cyan-400" aria-hidden="true" />
                Loading authorized FF Store catalogue...
              </div>
            </Card>
          ) : visibleEntries.length === 0 ? (
            <Card>
              <div className="py-8 text-center text-sm text-zinc-300">
                No catalogue entries match "{query}".
              </div>
            </Card>
          ) : (
            visibleEntries.map((game) => {
              const isSelected = selectedGame?.id === game.id;
              return (
                <button
                  key={game.id}
                  type="button"
                  aria-pressed={isSelected}
                  onClick={() => {
                    setSelectedId(game.id);
                    setConfirmInstallId(null);
                  }}
                  className={`flex w-full flex-col gap-3 rounded-xl border p-4 text-left transition-colors ${
                    isSelected
                      ? "border-violet-500/50 bg-gradient-to-r from-violet-500/15 to-[#10131d]"
                      : "border-zinc-800/80 bg-[#10131d] hover:border-zinc-700"
                  }`}
                >
                  <div className="flex flex-wrap items-start justify-between gap-2">
                    <div className="flex items-center gap-3">
                      <div
                        className={`flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-white/10 bg-gradient-to-br ${
                          game.artworkAccent ??
                          "from-violet-600/30 via-cyan-500/20 to-zinc-900"
                        } text-sm font-bold text-white shadow-inner`}
                      >
                        {artworkInitials(game.title)}
                      </div>
                      <div>
                        <div className="flex flex-wrap items-center gap-2">
                          <span className="text-sm font-semibold text-white">
                            {game.title}
                          </span>
                          {game.featured && (
                            <StatusPill label="Featured" tone="violet" />
                          )}
                          {game.installStatus !== "available" && (
                            <StatusPill
                              label={game.installStatus}
                              tone={statusTone(game.installStatus)}
                            />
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

          {totalPages > 1 && (
            <div className="flex items-center justify-between rounded-xl border border-zinc-800/80 bg-[#10131d] px-4 py-2.5 text-xs text-zinc-300">
              <span>
                Page {page} of {totalPages} ({totalEntries} titles)
              </span>
              <div className="flex items-center gap-2">
                <button
                  type="button"
                  disabled={page <= 1}
                  onClick={() => setPage((p) => Math.max(1, p - 1))}
                  className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:bg-zinc-800 disabled:opacity-45"
                >
                  <ChevronLeft className="h-3.5 w-3.5" aria-hidden="true" />
                  Prev
                </button>
                <button
                  type="button"
                  disabled={page >= totalPages}
                  onClick={() => setPage((p) => Math.min(totalPages, p + 1))}
                  className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-zinc-200 hover:bg-zinc-800 disabled:opacity-45"
                >
                  Next
                  <ChevronRight className="h-3.5 w-3.5" aria-hidden="true" />
                </button>
              </div>
            </div>
          )}
        </div>

        {selectedGame && (
          <Card className="h-fit">
            <div className="flex items-center justify-between">
              <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
                Game Details
              </span>
              <ShieldCheck className="h-4 w-4 text-cyan-400" aria-hidden="true" />
            </div>

            <div
              className={`mt-3 flex h-24 items-end rounded-xl border border-white/10 bg-gradient-to-br p-3 ${
                selectedGame.artworkAccent ??
                "from-violet-600/30 via-cyan-500/20 to-zinc-900"
              }`}
            >
              <div className="flex items-center gap-2.5">
                <Store className="h-5 w-5 text-cyan-200" aria-hidden="true" />
                <div>
                  <h2 className="text-base font-semibold text-white">
                    {selectedGame.title}
                  </h2>
                  <p className="font-mono text-[11px] text-zinc-200">
                    {selectedGame.packageName}
                  </p>
                </div>
              </div>
            </div>

            <p className="mt-3 text-xs leading-relaxed text-zinc-300">
              {selectedGame.description}
            </p>

            {selectedGame.tags && selectedGame.tags.length > 0 && (
              <div className="mt-2.5 flex flex-wrap gap-1.5">
                {selectedGame.tags.map((tag) => (
                  <span
                    key={tag}
                    className="rounded border border-zinc-800 bg-[#0b0d14] px-2 py-0.5 text-[11px] text-zinc-300"
                  >
                    {tag}
                  </span>
                ))}
              </div>
            )}

            <div className="mt-3 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5 text-[11px] leading-relaxed text-zinc-300">
              {selectedGame.compatibilityNote}
            </div>
            {!selectedGame.supportedAbis.includes("x86_64") &&
              !selectedGame.supportedAbis.includes("universal") && (
                <div className="mt-2 rounded-lg border border-amber-500/35 bg-amber-950/20 p-2.5 text-[11px] leading-relaxed text-amber-200">
                  <strong>Compatibility Notice:</strong> Native ARM libraries (
                  <span className="font-mono">
                    {selectedGame.supportedAbis.join(", ")}
                  </span>
                  ) are not supported on the current pure x86_64 AOSP runtime
                  without verified ARM translation and GMS/Play Integrity checks.
                </div>
              )}

            <dl className="mt-4 space-y-2 text-xs">
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Install Status</dt>
                <dd className="font-mono text-cyan-200">
                  {selectedGame.installStatus}
                </dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Distribution Source</dt>
                <dd className="font-mono text-zinc-200">
                  {selectedGame.distributionSource}
                </dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Size</dt>
                <dd className="text-zinc-200">
                  {selectedGame.sizeBytes
                    ? `${(selectedGame.sizeBytes / (1024 * 1024)).toFixed(2)} MB`
                    : "Pending authorized source"}
                </dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Min Android API</dt>
                <dd className="text-zinc-200">API {selectedGame.minAndroidApi}</dd>
              </div>
              <div className="flex justify-between border-b border-zinc-800/70 pb-2">
                <dt className="text-zinc-400">Native ABIs</dt>
                <dd className="font-mono text-zinc-200">
                  {selectedGame.supportedAbis.join(", ")}
                </dd>
              </div>
              {selectedGame.sha256 && (
                <div>
                  <dt className="text-zinc-400">Expected SHA-256</dt>
                  <dd className="mt-0.5 break-all font-mono text-[11px] text-cyan-300">
                    {selectedGame.sha256}
                  </dd>
                </div>
              )}
            </dl>

            {(selectedGame.installStatus === "downloading" ||
              selectedGame.installStatus === "paused" ||
              selectedGame.installStatus === "queued") && (
              <div className="mt-4 space-y-1.5">
                <div className="flex justify-between text-xs text-zinc-300">
                  <span>Download Progress</span>
                  <span className="font-mono text-cyan-300">{progressPct}%</span>
                </div>
                <div
                  role="progressbar"
                  aria-label="Store package download progress"
                  aria-valuemin={0}
                  aria-valuemax={100}
                  aria-valuenow={progressPct}
                  className="h-2 w-full overflow-hidden rounded-full bg-zinc-800"
                >
                  <div
                    className="h-full rounded-full bg-gradient-to-r from-violet-500 to-cyan-400"
                    style={{ width: `${progressPct}%` }}
                  />
                </div>
              </div>
            )}

            <div className="mt-5 flex flex-wrap gap-2">
              {selectedGame.installStatus === "downloading" &&
                selectedGame.downloadId && (
                  <>
                    <button
                      type="button"
                      disabled={busyAction}
                      onClick={() =>
                        runAction(async () => {
                          await pauseDownload(selectedGame.downloadId!);
                        })
                      }
                      className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-amber-500/40 bg-amber-500/15 py-2 text-xs font-medium text-amber-100 hover:bg-amber-500/25"
                    >
                      <Pause className="h-3.5 w-3.5" aria-hidden="true" />
                      Pause
                    </button>
                    <button
                      type="button"
                      disabled={busyAction}
                      onClick={() =>
                        runAction(async () => {
                          await cancelDownload(selectedGame.downloadId!);
                        })
                      }
                      className="inline-flex items-center justify-center gap-1 rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-2 text-xs font-medium text-red-100 hover:bg-red-500/25"
                    >
                      <X className="h-3.5 w-3.5" aria-hidden="true" />
                      Cancel
                    </button>
                  </>
                )}

              {(selectedGame.installStatus === "paused" ||
                selectedGame.installStatus === "failed") &&
                selectedGame.downloadId && (
                  <>
                    <button
                      type="button"
                      disabled={busyAction}
                      onClick={() =>
                        runAction(async () => {
                          await resumeDownload(selectedGame.downloadId!);
                        })
                      }
                      className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 py-2 text-xs font-medium text-cyan-100 hover:bg-cyan-500/25"
                    >
                      <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
                      {selectedGame.installStatus === "paused" ? "Resume" : "Retry"}
                    </button>
                    <button
                      type="button"
                      disabled={busyAction}
                      onClick={() =>
                        runAction(async () => {
                          await cancelDownload(selectedGame.downloadId!);
                        })
                      }
                      className="inline-flex items-center justify-center gap-1 rounded-lg border border-red-500/40 bg-red-500/15 px-3 py-2 text-xs font-medium text-red-100 hover:bg-red-500/25"
                    >
                      <X className="h-3.5 w-3.5" aria-hidden="true" />
                      Cancel
                    </button>
                  </>
                )}

              {selectedGame.installStatus === "downloaded" &&
                selectedGame.downloadId && (
                  <div className="w-full space-y-2">
                    {confirmInstallId === selectedGame.downloadId ? (
                      <div className="space-y-2 rounded-lg border border-cyan-500/40 bg-[#0b0d14] p-3 text-xs text-zinc-200">
                        <p>
                          Confirm installing verified{" "}
                          <span className="font-mono">{selectedGame.packageName}</span>{" "}
                          to the running Android runtime?
                        </p>
                        <div className="flex gap-2">
                          <button
                            type="button"
                            disabled={busyAction}
                            onClick={() =>
                              runAction(async () => {
                                const res = await installDownloadedApk(
                                  selectedGame.downloadId!,
                                  true
                                );
                                setInstallNotice(
                                  `Installed ${res.packageName} cleanly onto Android runtime.`
                                );
                                setConfirmInstallId(null);
                              })
                            }
                            className="flex-1 rounded-lg border border-emerald-500/40 bg-emerald-500/20 py-1.5 font-semibold text-emerald-100 hover:bg-emerald-500/30"
                          >
                            Confirm Install
                          </button>
                          <button
                            type="button"
                            onClick={() => setConfirmInstallId(null)}
                            className="rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-zinc-300"
                          >
                            Cancel
                          </button>
                        </div>
                      </div>
                    ) : (
                      <button
                        type="button"
                        disabled={busyAction}
                        onClick={() => setConfirmInstallId(selectedGame.downloadId)}
                        className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 py-2 text-xs font-semibold text-emerald-100 hover:bg-emerald-500/30"
                      >
                        <Play className="h-3.5 w-3.5" aria-hidden="true" />
                        Install to FF Runtime
                      </button>
                    )}
                  </div>
                )}

              {(selectedGame.installStatus === "available" ||
                selectedGame.installStatus === "installed") && (
                <button
                  type="button"
                  disabled={!selectedGame.downloadUrl || !isTauriRuntime() || busyAction}
                  onClick={() =>
                    runAction(async () => {
                      await startStoreDownload(selectedGame.id);
                    })
                  }
                  className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 py-2 text-xs font-semibold text-cyan-100 transition-colors hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:border-zinc-700 disabled:bg-zinc-900 disabled:text-zinc-400"
                >
                  <Download className="h-3.5 w-3.5" aria-hidden="true" />
                  {!selectedGame.downloadUrl
                    ? "No Authorized Download URL Configured"
                    : selectedGame.installStatus === "installed"
                      ? "Re-Download Verified APK"
                      : "Download Package"}
                </button>
              )}
            </div>
          </Card>
        )}
      </div>
    </div>
  );
}
