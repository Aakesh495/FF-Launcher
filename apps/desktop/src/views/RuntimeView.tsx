import { Activity, Cpu, Monitor, Shield } from "lucide-react";
import { useState } from "react";
import type { PerformanceProfile } from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

interface RuntimeViewProps {
  snapshot: ShellSnapshot;
}

export function RuntimeView({ snapshot }: RuntimeViewProps) {
  const { runtime, diagnostics, bootstrap } = snapshot;
  const [previewProfile, setPreviewProfile] = useState<PerformanceProfile>(
    bootstrap.performanceProfile
  );

  return (
    <div className="space-y-6">
      <SectionHeader
        title="FF Runtime"
        subtitle="Backend-agnostic Android runtime engine (`ff-runtime-api`). QEMU + WHPX VM lifecycle and AOSP image booting begin in Phase 4."
        actions={
          <StatusPill label={`State: ${runtime.lifecycleState}`} tone="amber" />
        }
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Cpu className="h-4 w-4 text-cyan-400" />
            Runtime Descriptor
          </div>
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
              <dt className="text-zinc-400">Target ABI</dt>
              <dd className="font-mono text-zinc-200">{runtime.targetAbi}</dd>
            </div>
            <div className="flex justify-between border-b border-zinc-800/60 pb-2">
              <dt className="text-zinc-400">Virtualization Backend</dt>
              <dd className="text-zinc-200">{runtime.backendKind}</dd>
            </div>
            <div className="flex justify-between">
              <dt className="text-zinc-400">Graphics Backend</dt>
              <dd className="font-mono text-zinc-200">{runtime.graphicsBackend}</dd>
            </div>
          </dl>
        </Card>

        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Shield className="h-4 w-4 text-violet-400" />
            Virtualization & Lifecycle Controls
          </div>
          <p className="mt-3 text-xs leading-relaxed text-zinc-300">
            {runtime.summary}
          </p>
          <div className="mt-4 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3 text-xs text-zinc-400">
            <div className="flex items-center justify-between">
              <span>WHPX Probe Status</span>
              <span className="font-mono text-cyan-300">
                {diagnostics.virtualizationSupport}
              </span>
            </div>
            <div className="mt-2 grid grid-cols-1 gap-1.5 border-t border-zinc-800/70 pt-2 sm:grid-cols-3">
              <div>
                <span className="text-zinc-500">QEMU: </span>
                <span className="font-mono text-zinc-200">
                  {diagnostics.qemuSystem.found ? "Ready" : "Missing"}
                </span>
              </div>
              <div>
                <span className="text-zinc-500">qemu-img: </span>
                <span className="font-mono text-zinc-200">
                  {diagnostics.qemuImg.found ? "Ready" : "Missing"}
                </span>
              </div>
              <div>
                <span className="text-zinc-500">ADB: </span>
                <span className="font-mono text-zinc-200">
                  {diagnostics.adb.found ? "Ready" : "Missing"}
                </span>
              </div>
            </div>
            <div className="mt-2 space-y-1 border-t border-zinc-800/70 pt-2">
              {diagnostics.notes.map((note) => (
                <div key={note}>• {note}</div>
              ))}
            </div>
          </div>

          <div className="mt-4 flex flex-wrap gap-2">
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
            <button
              type="button"
              disabled
              className="cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-500"
            >
              Snapshot / Recover (Phase 5)
            </button>
          </div>
        </Card>
      </div>

      <Card>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Monitor className="h-4 w-4 text-cyan-400" />
            Virtual Device Resource Presets (Preview)
          </div>
          <div className="flex items-center gap-1.5 text-xs text-zinc-400">
            <Activity className="h-3.5 w-3.5" />
            <span>SQLite persistence activates in Phase 3</span>
          </div>
        </div>
        <ProfileSelector
          selected={previewProfile}
          onChange={setPreviewProfile}
        />
      </Card>
    </div>
  );
}
