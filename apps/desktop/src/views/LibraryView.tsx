import {
  Clock,
  Download,
  FolderOpen,
  Gamepad2,
  History,
  Play,
  RefreshCw,
  Square,
  Store,
  Trash2,
} from "lucide-react";
import { useCallback, useEffect, useMemo, useState } from "react";
import type {
  LibraryGameDto,
  MyGamesSnapshotDto,
  NavSectionId,
} from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import {
  isTauriRuntime,
  launchInstalledGame,
  stopRunningGame,
  syncAndListMyGames,
  uninstallInstalledGame,
  updateInstalledGame,
} from "../lib/ipc";

type LibraryFilter = "all" | "ready" | "downloaded" | "running";

export function LibraryView({
  onNavigate,
}: {
  onNavigate: (section: NavSectionId) => void;
}) {
  const [filter, setFilter] = useState<LibraryFilter>("all");
  const [snapshot, setSnapshot] = useState<MyGamesSnapshotDto>({
    runtimeRunning: false,
    games: [],
    launchHistory: [],
  });
  const [syncing, setSyncing] = useState(false);
  const [busyPkg, setBusyPkg] = useState<string | null>(null);
  const [confirmUninstallPkg, setConfirmUninstallPkg] = useState<string | null>(
    null
  );
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);

  const loadLibrary = useCallback(async () => {
    setSyncing(true);
    setError(null);
    try {
      const data = await syncAndListMyGames();
      setSnapshot(data);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setSyncing(false);
    }
  }, []);

  useEffect(() => {
    void loadLibrary();
  }, [loadLibrary]);

  const counts = useMemo(() => {
    const games = snapshot.games;
    return {
      all: games.length,
      ready: games.filter((g) => g.installState === "installed").length,
      downloaded: games.filter((g) => g.installState === "downloaded").length,
      running: games.filter((g) => g.isRunning).length,
    };
  }, [snapshot.games]);

  const filteredGames = useMemo(() => {
    return snapshot.games.filter((g) => {
      switch (filter) {
        case "all":
          return true;
        case "ready":
          return g.installState === "installed";
        case "downloaded":
          return g.installState === "downloaded";
        case "running":
          return g.isRunning;
      }
    });
  }, [snapshot.games, filter]);

  const handlePlay = async (game: LibraryGameDto) => {
    setBusyPkg(game.packageName);
    setError(null);
    setNotice(null);
    try {
      const res = await launchInstalledGame(game.packageName);
      setNotice(
        `Launched ${game.title} (${res.packageName})${
          res.pid ? ` • PID ${res.pid}` : ""
        }${res.controlProfileName ? ` • Controls: ${res.controlProfileName}` : ""}`
      );
      await loadLibrary();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyPkg(null);
    }
  };

  const handleStop = async (game: LibraryGameDto) => {
    setBusyPkg(game.packageName);
    setError(null);
    setNotice(null);
    try {
      await stopRunningGame(game.packageName);
      setNotice(`Stopped running Android process for ${game.title}.`);
      await loadLibrary();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyPkg(null);
    }
  };

  const handleUpdate = async (game: LibraryGameDto) => {
    setBusyPkg(game.packageName);
    setError(null);
    setNotice(null);
    try {
      await updateInstalledGame(game.packageName);
      setNotice(
        `Queued update download for ${game.title} in Downloads & APK Manager.`
      );
      onNavigate("downloads");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyPkg(null);
    }
  };

  const handleUninstall = async (game: LibraryGameDto) => {
    setBusyPkg(game.packageName);
    setError(null);
    setNotice(null);
    try {
      await uninstallInstalledGame(game.packageName);
      setConfirmUninstallPkg(null);
      setNotice(`Uninstalled ${game.packageName} cleanly from Android runtime.`);
      await loadLibrary();
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusyPkg(null);
    }
  };

  const filters: Array<{ id: LibraryFilter; label: string }> = [
    { id: "all", label: `All Entries (${counts.all})` },
    { id: "ready", label: `Ready to Launch (${counts.ready})` },
    { id: "downloaded", label: `Downloaded Only (${counts.downloaded})` },
    { id: "running", label: `Running Now (${counts.running})` },
  ];

  return (
    <div className="space-y-6">
      <SectionHeader
        title="My Games"
        subtitle="Real game library synchronized with Android guest PackageManager, separating downloaded artifacts, installed packages, and active processes."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <StatusPill
              label={
                snapshot.runtimeRunning
                  ? "Runtime PM Synced"
                  : "Runtime Stopped (Cached DB)"
              }
              tone={snapshot.runtimeRunning ? "emerald" : "neutral"}
            />
            <button
              type="button"
              disabled={syncing || !isTauriRuntime()}
              onClick={() => void loadLibrary()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3 py-1.5 text-xs font-medium text-cyan-100 transition-colors hover:bg-cyan-500/25 disabled:opacity-50"
            >
              <RefreshCw
                className={`h-3.5 w-3.5 ${syncing ? "animate-spin" : ""}`}
                aria-hidden="true"
              />
              {syncing ? "Syncing..." : "Sync Guest Packages"}
            </button>
          </div>
        }
      />

      <PreviewNoticeBanner
        title="Authentic Package Library"
        detail="Only genuinely installed Android packages (pm list packages -3) and verified local downloads appear here. Downloaded APKs remain marked Downloaded Only until installed onto the runtime."
      />

      {error && (
        <div
          role="alert"
          className="rounded-lg border border-red-500/40 bg-red-950/30 px-4 py-3 text-xs text-red-200"
        >
          {error}
        </div>
      )}

      {notice && (
        <div
          aria-live="polite"
          className="rounded-lg border border-emerald-500/40 bg-emerald-950/30 px-4 py-3 text-xs text-emerald-200"
        >
          {notice}
        </div>
      )}

      <div className="flex flex-wrap gap-1.5">
        {filters.map((f) => (
          <button
            key={f.id}
            type="button"
            aria-pressed={filter === f.id}
            onClick={() => setFilter(f.id)}
            className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
              filter === f.id
                ? "border-violet-500/50 bg-violet-500/15 text-violet-200"
                : "border-zinc-800 bg-[#10131d] text-zinc-400 hover:text-zinc-200"
            }`}
          >
            {f.label}
          </button>
        ))}
      </div>

      {filteredGames.length === 0 ? (
        <Card>
          <div className="flex flex-col items-center justify-center py-12 text-center">
            <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-800 bg-[#0b0d14] text-zinc-400">
              <Gamepad2 className="h-6 w-6" aria-hidden="true" />
            </div>
            <h2 className="mt-4 text-base font-semibold text-zinc-100">
              No games in "{filter}" state
            </h2>
            <p className="mt-1.5 max-w-md text-xs leading-relaxed text-zinc-400">
              Download a verified package from FF Store or import a local `.apk`
              / `.apks` / `.xapk` bundle to install onto the WHPX Android
              runtime.
            </p>
            <div className="mt-5 flex flex-wrap justify-center gap-2.5">
              <button
                type="button"
                onClick={() => onNavigate("store")}
                className="inline-flex items-center gap-2 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-2 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25"
              >
                <Store className="h-3.5 w-3.5" aria-hidden="true" />
                Browse FF Store
              </button>
              <button
                type="button"
                onClick={() => onNavigate("downloads")}
                className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-200 transition-colors hover:bg-zinc-800"
              >
                <FolderOpen className="h-3.5 w-3.5" aria-hidden="true" />
                Import Local Package
              </button>
            </div>
          </div>
        </Card>
      ) : (
        <div className="grid grid-cols-1 gap-4 md:grid-cols-2 xl:grid-cols-3">
          {filteredGames.map((game) => {
            const isBusy = busyPkg === game.packageName;
            const isInstalled = game.installState === "installed";
            const initials = game.title
              .split(/\s+/)
              .slice(0, 2)
              .map((w) => w[0]?.toUpperCase() ?? "")
              .join("");

            return (
              <Card key={game.packageName} className="overflow-hidden p-0">
                {/* Cover Banner */}
                <div
                  className={`relative h-28 w-full bg-gradient-to-br ${
                    game.artworkAccent ??
                    "from-violet-600/30 via-cyan-600/20 to-[#0b0d14]"
                  } p-4`}
                >
                  {game.artworkUrl && (
                    <img
                      src={game.artworkUrl}
                      alt={`${game.title} cover artwork`}
                      loading="lazy"
                      className="absolute inset-0 h-full w-full object-cover opacity-35"
                    />
                  )}
                  <div className="relative flex h-full items-end justify-between gap-3">
                    <div className="flex h-12 w-12 shrink-0 items-center justify-center rounded-xl border border-white/15 bg-[#0b0d14]/90 text-sm font-bold text-cyan-200 shadow-lg">
                      {initials || <Gamepad2 className="h-5 w-5" />}
                    </div>
                    <div className="flex flex-wrap justify-end gap-1.5">
                      {game.isRunning ? (
                        <StatusPill
                          label={`Running • PID ${game.runningPid ?? "?"}`}
                          tone="emerald"
                        />
                      ) : (
                        <StatusPill
                          label={
                            isInstalled ? "Installed & Ready" : game.installState
                          }
                          tone={isInstalled ? "cyan" : "amber"}
                        />
                      )}
                      {game.updateAvailable && (
                        <StatusPill label="Update Available" tone="violet" />
                      )}
                    </div>
                  </div>
                </div>

                {/* Details + Actions */}
                <div className="space-y-3 p-4">
                  <div>
                    <h2 className="truncate text-sm font-semibold text-white">
                      {game.title}
                    </h2>
                    <div className="truncate font-mono text-[11px] text-zinc-400">
                      {game.packageName}
                    </div>
                  </div>

                  <dl className="grid grid-cols-2 gap-2 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5 text-[11px]">
                    <div>
                      <dt className="text-zinc-400">Installed Version</dt>
                      <dd className="font-mono text-zinc-200">
                        {game.installedVersion ?? "Not installed"}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-zinc-400">Runtime Instance</dt>
                      <dd className="font-mono text-zinc-200">
                        {game.runtimeInstanceId}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-zinc-400">Installed Date</dt>
                      <dd className="truncate text-zinc-300">
                        {game.installedAt ?? "—"}
                      </dd>
                    </div>
                    <div>
                      <dt className="text-zinc-400">Last Played</dt>
                      <dd className="truncate text-zinc-300">
                        {game.lastLaunchedAt ?? "Never"}
                      </dd>
                    </div>
                  </dl>

                  {confirmUninstallPkg === game.packageName ? (
                    <div className="space-y-2 rounded-lg border border-red-500/40 bg-red-950/20 p-2.5 text-xs text-red-100">
                      <p>
                        Uninstall <span className="font-mono">{game.packageName}</span>{" "}
                        from Android runtime?
                      </p>
                      <div className="flex gap-2">
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => void handleUninstall(game)}
                          className="flex-1 rounded border border-red-500/50 bg-red-500/25 py-1.5 font-semibold text-white"
                        >
                          Confirm Uninstall
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmUninstallPkg(null)}
                          className="rounded border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-zinc-300"
                        >
                          Cancel
                        </button>
                      </div>
                    </div>
                  ) : (
                    <div className="flex flex-wrap gap-2 pt-1">
                      {isInstalled ? (
                        <button
                          type="button"
                          disabled={isBusy || !snapshot.runtimeRunning}
                          onClick={() => void handlePlay(game)}
                          className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 py-2 text-xs font-semibold text-emerald-100 hover:bg-emerald-500/30 disabled:cursor-not-allowed disabled:opacity-45"
                        >
                          <Play className="h-3.5 w-3.5" aria-hidden="true" />
                          {game.isRunning ? "Focus / Play" : "Play"}
                        </button>
                      ) : (
                        <button
                          type="button"
                          onClick={() => onNavigate("downloads")}
                          className="inline-flex flex-1 items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 py-2 text-xs font-medium text-cyan-100 hover:bg-cyan-500/25"
                        >
                          <Download className="h-3.5 w-3.5" aria-hidden="true" />
                          Install Downloaded File
                        </button>
                      )}

                      {game.isRunning && (
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => void handleStop(game)}
                          aria-label={`Stop ${game.title}`}
                          className="inline-flex items-center justify-center gap-1 rounded-lg border border-amber-500/40 bg-amber-500/15 px-3 py-2 text-xs font-medium text-amber-100 hover:bg-amber-500/25"
                        >
                          <Square className="h-3.5 w-3.5" aria-hidden="true" />
                          Stop
                        </button>
                      )}

                      {isInstalled && game.updateAvailable && (
                        <button
                          type="button"
                          disabled={isBusy}
                          onClick={() => void handleUpdate(game)}
                          className="inline-flex items-center justify-center gap-1 rounded-lg border border-violet-500/40 bg-violet-500/20 px-3 py-2 text-xs font-medium text-violet-100 hover:bg-violet-500/30"
                        >
                          <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
                          Update
                        </button>
                      )}

                      {isInstalled && (
                        <button
                          type="button"
                          disabled={isBusy || !snapshot.runtimeRunning}
                          onClick={() =>
                            setConfirmUninstallPkg(game.packageName)
                          }
                          aria-label={`Uninstall ${game.title}`}
                          className="inline-flex items-center justify-center rounded-lg border border-red-500/35 bg-red-500/10 px-2.5 py-2 text-xs text-red-200 hover:bg-red-500/25 disabled:opacity-40"
                        >
                          <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
                        </button>
                      )}
                    </div>
                  )}
                </div>
              </Card>
            );
          })}
        </div>
      )}

      {/* Launch History */}
      <Card>
        <div className="flex items-center justify-between">
          <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <History className="h-4 w-4 text-violet-400" aria-hidden="true" />
            Recent Launch History
          </h2>
          <StatusPill
            label={`${snapshot.launchHistory.length} Recorded`}
            tone="neutral"
          />
        </div>
        {snapshot.launchHistory.length === 0 ? (
          <p className="mt-3 text-xs text-zinc-400">
            No Android packages launched yet in this SQLite profile.
          </p>
        ) : (
          <ul className="mt-3 space-y-2 text-xs">
            {snapshot.launchHistory.map((item) => (
              <li
                key={item.id}
                className="flex flex-wrap items-center justify-between gap-2 rounded-lg border border-zinc-800/80 bg-[#0b0d14] px-3 py-2"
              >
                <div>
                  <span className="font-semibold text-zinc-100">
                    {item.title}
                  </span>{" "}
                  <span className="font-mono text-[11px] text-zinc-400">
                    ({item.packageName})
                  </span>
                </div>
                <div className="flex items-center gap-2 text-[11px] text-zinc-400">
                  {item.notes && (
                    <span className="font-mono text-cyan-300">{item.notes}</span>
                  )}
                  <span className="inline-flex items-center gap-1">
                    <Clock className="h-3 w-3" aria-hidden="true" />
                    {item.launchedAt}
                  </span>
                </div>
              </li>
            ))}
          </ul>
        )}
      </Card>
    </div>
  );
}
