import { Activity, Cpu, HardDrive, MonitorCheck } from "lucide-react";
import { useState } from "react";
import type { PerformanceProfile } from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { Card, SectionHeader, StatTile } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

export function PerformanceView({ snapshot }: { snapshot: ShellSnapshot }) {
  const { diagnostics, bootstrap } = snapshot;
  const [selectedProfile, setSelectedProfile] = useState<PerformanceProfile>(
    bootstrap.performanceProfile
  );

  const memoryValue =
    diagnostics.totalMemoryMb !== null && diagnostics.availableMemoryMb !== null
      ? `${(diagnostics.availableMemoryMb / 1024).toFixed(1)} / ${(diagnostics.totalMemoryMb / 1024).toFixed(1)} GB`
      : "Unavailable";

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Performance Engine"
        subtitle="Low-resource PC optimization, honest hardware classification, and adaptive Windows/Android telemetry."
        actions={<StatusPill label="Live Win32 RAM/CPU + Phase 9 Sensors Pending" tone="cyan" />}
      />

      <PreviewNoticeBanner
        title="No Fabricated Sensor Readings"
        detail="CPU logical core count and Win32 host memory are live from Rust (`ff-diagnostics`). Live CPU %, GPU %, GPU VRAM, and runtime process metrics will be wired in Phase 9 (`ff-performance`) with adaptive 1–2s active / 5–10s background sampling."
      />

      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatTile
          icon={<Cpu className="h-4 w-4 text-cyan-400" />}
          label="CPU Architecture"
          value={`${diagnostics.cpuArch} (${diagnostics.cpuLogicalCores}T)`}
          hint="Live CPU % polling scheduled for Phase 9"
          accent="cyan"
        />
        <StatTile
          icon={<HardDrive className="h-4 w-4 text-violet-400" />}
          label="Available / Total RAM"
          value={memoryValue}
          hint="Live Win32 GlobalMemoryStatusEx"
          accent="violet"
        />
        <StatTile
          icon={<MonitorCheck className="h-4 w-4 text-cyan-400" />}
          label="GPU & VRAM Telemetry"
          value="Unavailable (Ph 9)"
          hint="Hardware sensors probed honestly in Phase 9"
          accent="cyan"
        />
        <StatTile
          icon={<Activity className="h-4 w-4 text-emerald-400" />}
          label="Runtime Overhead"
          value="0 MB (Stopped)"
          hint="Zero background VM processes when stopped"
          accent="emerald"
        />
      </section>

      <Card>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-zinc-100">
              Performance Profiles
            </h2>
            <p className="mt-0.5 text-xs text-zinc-400">
              Switch presets to preview resource envelopes. Persistent profile
              saving via SQLite arrives in Phase 3.
            </p>
          </div>
          <StatusPill label={`Previewing: ${selectedProfile}`} tone="violet" />
        </div>
        <ProfileSelector
          selected={selectedProfile}
          onChange={setSelectedProfile}
        />
      </Card>
    </div>
  );
}
