import { Activity, Cpu, HardDrive, MonitorCheck } from "lucide-react";
import { useEffect, useState } from "react";
import type {
  HardwareAssessmentDto,
  PerformanceProfile,
} from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { fetchHardwareAssessment } from "../lib/ipc";
import { Card, SectionHeader, StatTile } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

export function PerformanceView({ snapshot }: { snapshot: ShellSnapshot }) {
  const { diagnostics, settings } = snapshot;
  const [selectedProfile, setSelectedProfile] = useState<PerformanceProfile>(
    settings.activePerformanceProfile
  );
  const [assessment, setAssessment] = useState<HardwareAssessmentDto | null>(
    null
  );

  useEffect(() => {
    let cancelled = false;
    fetchHardwareAssessment()
      .then((res) => {
        if (!cancelled && res) {
          setAssessment(res);
        }
      })
      .catch(() => {
        // Browser preview mode
      });
    return () => {
      cancelled = true;
    };
  }, [settings.activePerformanceProfile]);

  const memoryValue =
    diagnostics.totalMemoryMb !== null && diagnostics.availableMemoryMb !== null
      ? `${(diagnostics.availableMemoryMb / 1024).toFixed(1)} / ${(diagnostics.totalMemoryMb / 1024).toFixed(1)} GB`
      : "Unavailable";

  const gpuLabel =
    assessment && assessment.gpuAdapters.length > 0
      ? assessment.gpuAdapters[0]
      : "Unavailable outside Tauri";

  const freeDiskLabel =
    assessment?.freeStorageMb !== null && assessment?.freeStorageMb !== undefined
      ? `${(assessment.freeStorageMb / 1024).toFixed(1)} GB free`
      : "Unavailable";

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Performance Engine"
        subtitle="Low-resource PC optimization, honest hardware classification, and adaptive Windows/Android resource clamping."
        actions={
          <StatusPill
            label={
              assessment
                ? `Tier: ${assessment.tier}`
                : "Live Win32 Hardware Probe"
            }
            tone={assessment?.tier === "compatible" ? "emerald" : "cyan"}
          />
        }
      />

      <PreviewNoticeBanner
        title="Honest Hardware Assessment (Zero Fabricated FPS)"
        detail="RAM, CPU logical threads, GPU display adapters, free storage, and WHPX capability are probed directly from Windows APIs via Rust (`ff-performance`)."
      />

      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatTile
          icon={<Cpu className="h-4 w-4 text-cyan-400" />}
          label="CPU Architecture"
          value={`${diagnostics.cpuArch} (${diagnostics.cpuLogicalCores}T)`}
          hint={diagnostics.cpuIdentifier ?? "Processor identifier unavailable"}
          accent="cyan"
        />
        <StatTile
          icon={<HardDrive className="h-4 w-4 text-violet-400" />}
          label="Available / Total RAM"
          value={memoryValue}
          hint={`Storage: ${freeDiskLabel}`}
          accent="violet"
        />
        <StatTile
          icon={<MonitorCheck className="h-4 w-4 text-cyan-400" />}
          label="Display Adapter (Win32)"
          value={gpuLabel}
          hint="Live GPU % / VRAM sensors vary by vendor"
          accent="cyan"
        />
        <StatTile
          icon={<Activity className="h-4 w-4 text-emerald-400" />}
          label="Clamped VM Target"
          value={
            assessment
              ? `${assessment.clampedVmSpec.vcpuCount} vCPU • ${(assessment.clampedVmSpec.memoryMb / 1024).toFixed(1)} GB`
              : "Host-protected"
          }
          hint="Adaptive sampling: 1.5s active / 7s bg / idle paused"
          accent="emerald"
        />
      </section>

      {assessment && assessment.reasons.length > 0 && (
        <Card>
          <h2 className="text-sm font-semibold text-zinc-100">
            Hardware Classification Notes
          </h2>
          <ul className="mt-3 space-y-1.5 text-xs text-zinc-300">
            {assessment.reasons.map((reason) => (
              <li key={reason}>• {reason}</li>
            ))}
          </ul>
        </Card>
      )}

      <Card>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-semibold text-zinc-100">
              Performance Profiles
            </h2>
            <p className="mt-0.5 text-xs text-zinc-400">
              Recommended by probe:{" "}
              <span className="font-mono text-cyan-300">
                {assessment?.recommendedProfile ?? settings.activePerformanceProfile}
              </span>
              . Change default saved profile in Settings.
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
