import { Cpu, HardDrive, Layers, Terminal } from "lucide-react";
import type { ShellSnapshot } from "../lib/ipc";
import { StatusPill } from "../components/StatusPill";

interface DashboardViewProps {
  snapshot: ShellSnapshot;
  onOpenRuntime: () => void;
}

export function DashboardView({ snapshot, onOpenRuntime }: DashboardViewProps) {
  const { bootstrap, diagnostics, runtime, roadmap, source } = snapshot;

  const memorySummary =
    diagnostics.totalMemoryMb !== null && diagnostics.availableMemoryMb !== null
      ? `${(diagnostics.availableMemoryMb / 1024).toFixed(1)} GB free / ${(diagnostics.totalMemoryMb / 1024).toFixed(1)} GB total`
      : "Unavailable";

  return (
    <div className="space-y-6">
      <section className="rounded-xl border border-zinc-800/90 bg-gradient-to-br from-[#121521] via-[#0e1018] to-[#0b0d14] p-6">
        <div className="flex flex-wrap items-start justify-between gap-4">
          <div className="space-y-2">
            <div className="flex flex-wrap items-center gap-2">
              <StatusPill label={bootstrap.phase} tone="violet" />
              <StatusPill
                label={
                  source === "tauri_ipc"
                    ? "Live Rust IPC Connected"
                    : "Browser Preview Fallback"
                }
                tone={source === "tauri_ipc" ? "emerald" : "amber"}
              />
            </div>
            <h1 className="text-2xl font-semibold tracking-tight text-white">
              Welcome to FF Launcher
            </h1>
            <p className="max-w-2xl text-sm leading-relaxed text-zinc-400">
              Independent Windows x64 Android gaming platform. Phase 0 architecture
              decisions and Phase 1 desktop shell, Rust core crates, and host
              diagnostics are live.
            </p>
          </div>
          <button
            type="button"
            onClick={onOpenRuntime}
            className="rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-4 py-2 text-sm font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25"
          >
            Inspect FF Runtime
          </button>
        </div>
      </section>

      <section className="grid grid-cols-1 gap-4 md:grid-cols-3">
        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-4">
          <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
            <Cpu className="h-4 w-4 text-cyan-400" />
            Host CPU & Arch
          </div>
          <div className="mt-2 text-lg font-semibold text-zinc-100">
            {diagnostics.cpuArch} • {diagnostics.cpuLogicalCores} logical cores
          </div>
          <p className="mt-1 truncate text-xs text-zinc-400">
            {diagnostics.cpuIdentifier ?? "Processor identifier unavailable"}
          </p>
        </div>

        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-4">
          <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
            <HardDrive className="h-4 w-4 text-violet-400" />
            Host Memory (Live Win32)
          </div>
          <div className="mt-2 text-lg font-semibold text-zinc-100">
            {memorySummary}
          </div>
          <p className="mt-1 text-xs text-zinc-400">
            Profile preset: {bootstrap.performanceProfile}
          </p>
        </div>

        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-4">
          <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
            <Layers className="h-4 w-4 text-cyan-400" />
            FF Runtime Status
          </div>
          <div className="mt-2 flex items-center gap-2 text-lg font-semibold capitalize text-zinc-100">
            <span>{runtime.lifecycleState}</span>
            <StatusPill
              label={runtime.imageInstalled ? "Image Ready" : "No Image (Ph 4)"}
              tone={runtime.imageInstalled ? "emerald" : "neutral"}
            />
          </div>
          <p className="mt-1 text-xs text-zinc-400">{runtime.backendKind}</p>
        </div>
      </section>

      <section className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-5">
          <h2 className="text-sm font-semibold text-zinc-100">
            Engineering Roadmap Progress
          </h2>
          <div className="mt-4 space-y-2.5">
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
        </div>

        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-5">
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Terminal className="h-4 w-4 text-violet-400" />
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
              <dt className="text-zinc-400">Diagnostic Notes</dt>
              <dd className="mt-1 space-y-1 text-zinc-300">
                {diagnostics.notes.map((note) => (
                  <div key={note}>• {note}</div>
                ))}
              </dd>
            </div>
          </dl>
        </div>
      </section>
    </div>
  );
}
