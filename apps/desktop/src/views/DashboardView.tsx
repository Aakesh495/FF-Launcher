import { useEffect, useState } from "react";
import {
  ArrowUpRight,
  Cpu,
  Download,
  Gamepad2,
  HardDrive,
  Layers,
  Settings,
  Sparkles,
  Terminal,
} from "lucide-react";
import type {
  MyGamesSnapshotDto,
  NavSectionId,
  RuntimeSessionStatusDto,
} from "@shared/contracts/ipc";
import { syncAndListMyGames, type ShellSnapshot } from "../lib/ipc";
import { Card, StatTile } from "../components/Panel";
import { RuntimeControlCenter } from "../components/RuntimeControlCenter";
import { StatusPill } from "../components/StatusPill";

interface DashboardViewProps {
  snapshot: ShellSnapshot;
  onNavigate: (section: NavSectionId) => void;
  onSessionUpdate: (next: RuntimeSessionStatusDto) => void;
}

export function DashboardView({
  snapshot,
  onNavigate,
  onSessionUpdate,
}: DashboardViewProps) {
  const { bootstrap, diagnostics, runtime, runtimeSession, roadmap, source } = snapshot;
  const [librarySummary, setLibrarySummary] = useState<MyGamesSnapshotDto>({
    runtimeRunning: false,
    games: [],
    launchHistory: [],
  });
  const [libraryLoading, setLibraryLoading] = useState(true);
  const [libraryError, setLibraryError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    setLibraryLoading(true);
    setLibraryError(null);
    void syncAndListMyGames()
      .then((res) => {
        if (!cancelled) {
          setLibrarySummary(res);
        }
      })
      .catch((err) => {
        if (!cancelled) {
          setLibraryError(err instanceof Error ? err.message : String(err));
        }
      })
      .finally(() => {
        if (!cancelled) {
          setLibraryLoading(false);
        }
      });
    return () => {
      cancelled = true;
    };
  }, [runtimeSession.lifecycleState]);

  const installedCount = librarySummary.games.filter(
    (g) => g.installState === "installed"
  ).length;
  const downloadedCount = librarySummary.games.filter(
    (g) => g.installState === "downloaded"
  ).length;

  const memorySummary =
    diagnostics.totalMemoryMb !== null && diagnostics.availableMemoryMb !== null
      ? `${(diagnostics.availableMemoryMb / 1024).toFixed(1)} GB free / ${(diagnostics.totalMemoryMb / 1024).toFixed(1)} GB`
      : "Unavailable";

  return (
    <div className="space-y-6">
      <section className="relative overflow-hidden rounded-2xl border border-violet-500/25 bg-gradient-to-br from-[#141827] via-[#0e111b] to-[#0a0c13] p-6">
        <div aria-hidden="true" className="pointer-events-none absolute -right-24 -top-24 h-64 w-64 rounded-full bg-violet-600/10 blur-3xl" />
        <div aria-hidden="true" className="pointer-events-none absolute -bottom-24 right-24 h-56 w-56 rounded-full bg-cyan-500/10 blur-3xl" />

        <div className="relative flex flex-wrap items-start justify-between gap-6">
          <div className="max-w-2xl space-y-2.5">
            <div className="flex flex-wrap items-center gap-2">
              <StatusPill label="FF Gaming Dashboard" tone="cyan" />
              <StatusPill
                label={
                  source === "tauri_ipc"
                    ? "Live Rust IPC Connected"
                    : "Browser Preview Mode"
                }
                tone={source === "tauri_ipc" ? "emerald" : "amber"}
              />
              <StatusPill label="Guest Mode Active" tone="violet" />
            </div>
            <h1 className="text-2xl font-semibold tracking-tight text-white sm:text-3xl">
              Welcome to FF Launcher
            </h1>
            <p className="text-sm leading-relaxed text-zinc-300">
              Independent Windows 11 x64 Android gaming platform built on Rust,
              Tauri 2, and our own AOSP runtime architecture. Built for both
              low-spec PCs and high-performance gaming rigs.
            </p>
          </div>

          <div className="flex flex-wrap items-center gap-2.5">
            <button
              type="button"
              onClick={() => onNavigate("runtime")}
              className="inline-flex items-center gap-2 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-4 py-2 text-sm font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25"
            >
              <Cpu className="h-4 w-4" aria-hidden="true" />
              FF Runtime
            </button>
            <button
              type="button"
              onClick={() => onNavigate("settings")}
              className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900/90 px-4 py-2 text-sm font-medium text-zinc-200 transition-colors hover:border-zinc-600 hover:bg-zinc-800"
            >
              <Settings className="h-4 w-4" aria-hidden="true" />
              Settings
            </button>
          </div>
        </div>
      </section>

      <RuntimeControlCenter
        session={runtimeSession}
        isTauri={source === "tauri_ipc"}
        onSessionUpdate={onSessionUpdate}
      />

      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatTile
          icon={<Cpu className="h-4 w-4 text-cyan-400" aria-hidden="true" />}
          label="Host CPU & Arch"
          value={`${diagnostics.cpuArch} • ${diagnostics.cpuLogicalCores} Threads`}
          hint={diagnostics.cpuIdentifier ?? "Processor identifier unavailable"}
          accent="cyan"
        />
        <StatTile
          icon={<HardDrive className="h-4 w-4 text-violet-400" aria-hidden="true" />}
          label="Host RAM (Live Win32)"
          value={memorySummary}
          hint={`Active preset: ${bootstrap.performanceProfile}`}
          accent="violet"
        />
        <StatTile
          icon={<Layers className="h-4 w-4 text-cyan-400" aria-hidden="true" />}
          label="FF Runtime"
          value={runtimeSession.lifecycleState}
          hint={
            runtime.imageInstalled
              ? `Pure 64-bit AOSP 14 provisioned (${runtimeSession.adbState})`
              : "AOSP image missing"
          }
          accent="cyan"
        />
        <StatTile
          icon={<Download className="h-4 w-4 text-emerald-400" aria-hidden="true" />}
          label="My Games & Downloads"
          value={
            libraryError
              ? "Sync Error"
              : libraryLoading
                ? "Syncing..."
                : `${installedCount} Installed`
          }
          hint={
            libraryError
              ? libraryError
              : `${downloadedCount} downloaded awaiting install • Open My Games`
          }
          accent="emerald"
        />
      </section>

      <section className="grid grid-cols-1 gap-4 lg:grid-cols-3">
        <Card className="lg:col-span-2">
          <div className="flex flex-wrap items-center justify-between gap-3">
            <div className="flex items-center gap-2">
              <Sparkles className="h-4 w-4 text-violet-400" aria-hidden="true" />
              <h2 className="text-sm font-semibold text-zinc-100">
                Primary Integration Target
              </h2>
            </div>
            <StatusPill label="ARM64 Blocked on x86_64" tone="amber" />
          </div>
          <div className="mt-4 flex flex-col justify-between gap-4 rounded-xl border border-zinc-800/80 bg-[#0b0d14] p-4 sm:flex-row sm:items-center">
            <div className="space-y-1.5">
              <div className="flex items-center gap-2">
                <Gamepad2 className="h-5 w-5 text-cyan-300" aria-hidden="true" />
                <span className="text-base font-semibold text-white">
                  Free Fire
                </span>
                <span className="rounded bg-zinc-800 px-2 py-0.5 font-mono text-[11px] text-zinc-300">
                  com.dts.freefireth
                </span>
              </div>
              <p className="max-w-xl text-xs leading-relaxed text-zinc-400">
                ARM64 commercial title requiring licensed GMS and authorized
                ARM64 binary translation (blocked on pure 64-bit AOSP x86_64).
                Use authorized x86_64 open-source builds or local APKs in Store.
              </p>
            </div>
            <button
              type="button"
              onClick={() => onNavigate("store")}
              className="inline-flex shrink-0 items-center gap-1.5 rounded-lg border border-violet-500/40 bg-violet-500/15 px-3.5 py-2 text-xs font-medium text-violet-200 transition-colors hover:bg-violet-500/25"
            >
              View in FF Store
              <ArrowUpRight className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>

          <h3 className="mt-5 text-xs font-semibold uppercase tracking-wider text-zinc-400">
            Platform Roadmap Progress
          </h3>
          <div className="mt-3 space-y-2">
            {roadmap.map((item) => (
              <div
                key={item.phase}
                className="flex items-start justify-between gap-3 rounded-lg border border-zinc-800/70 bg-[#0b0d14] px-3.5 py-2.5"
              >
                <div>
                  <div className="text-xs font-semibold text-zinc-200">
                    Phase {item.phase}: {item.name}
                  </div>
                  <div className="mt-0.5 text-xs text-zinc-400">
                    {item.summary}
                  </div>
                </div>
                <StatusPill
                  label={item.status.replace("_", " ")}
                  tone={
                    item.status === "completed"
                      ? "emerald"
                      : item.status === "in_progress"
                        ? "cyan"
                        : "neutral"
                  }
                />
              </div>
            ))}
          </div>
        </Card>

        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Terminal className="h-4 w-4 text-violet-400" aria-hidden="true" />
            Host Environment & Paths
          </div>
          <dl className="mt-4 space-y-3 text-xs">
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Local Data Directory</dt>
              <dd className="mt-1 break-all font-mono text-zinc-200">
                {bootstrap.dataDir}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Logs Directory</dt>
              <dd className="mt-1 break-all font-mono text-zinc-200">
                {bootstrap.logsDir}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Virtualization Probe</dt>
              <dd className="mt-1 font-mono text-cyan-300">
                {diagnostics.virtualizationSupport}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Diagnostic Notes</dt>
              <dd className="mt-1.5 space-y-1 text-zinc-300">
                {diagnostics.notes.map((note) => (
                  <div key={note}>• {note}</div>
                ))}
              </dd>
            </div>
          </dl>
        </Card>
      </section>
    </div>
  );
}
