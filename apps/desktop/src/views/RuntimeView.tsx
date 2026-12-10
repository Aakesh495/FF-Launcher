import type { ShellSnapshot } from "../lib/ipc";
import { StatusPill } from "../components/StatusPill";

interface RuntimeViewProps {
  snapshot: ShellSnapshot;
}

export function RuntimeView({ snapshot }: RuntimeViewProps) {
  const { runtime, diagnostics } = snapshot;

  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold text-white">FF Runtime</h1>
          <p className="mt-1 text-sm text-zinc-400">
            Backend-agnostic runtime interface (`ff-runtime-api`). VM execution
            and AOSP image booting are scheduled for Phase 4.
          </p>
        </div>
        <StatusPill label={`State: ${runtime.lifecycleState}`} tone="amber" />
      </div>

      <div className="grid grid-cols-1 gap-4 md:grid-cols-2">
        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-5">
          <h2 className="text-sm font-semibold text-zinc-100">
            Runtime Descriptor
          </h2>
          <dl className="mt-4 space-y-2.5 text-xs">
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">Runtime ID</dt>
              <dd className="font-mono text-zinc-200">{runtime.runtimeId}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">Version</dt>
              <dd className="text-zinc-200">{runtime.runtimeVersion}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">Target Android</dt>
              <dd className="text-zinc-200">{runtime.targetAndroidVersion}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">ABI</dt>
              <dd className="font-mono text-zinc-200">{runtime.targetAbi}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">Virtualization Target</dt>
              <dd className="text-zinc-200">{runtime.backendKind}</dd>
            </div>
            <div className="flex justify-between">
              <dt className="text-zinc-400">Graphics Target</dt>
              <dd className="font-mono text-zinc-200">{runtime.graphicsBackend}</dd>
            </div>
          </dl>
        </div>

        <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-5">
          <h2 className="text-sm font-semibold text-zinc-100">
            Virtualization Readiness
          </h2>
          <p className="mt-3 text-xs leading-relaxed text-zinc-300">
            {runtime.summary}
          </p>
          <div className="mt-4 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3 text-xs text-zinc-400">
            <div>
              WHPX status:{" "}
              <span className="font-mono text-zinc-200">
                {diagnostics.virtualizationSupport}
              </span>
            </div>
            <div className="mt-2 space-y-1">
              {diagnostics.notes.map((n) => (
                <div key={n}>• {n}</div>
              ))}
            </div>
          </div>
          <div className="mt-4 flex gap-2">
            <button
              type="button"
              disabled
              className="cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-500"
            >
              Boot Runtime (Phase 4)
            </button>
            <button
              type="button"
              disabled
              className="cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-500"
            >
              Shutdown (Phase 4)
            </button>
          </div>
        </div>
      </div>
    </div>
  );
}
