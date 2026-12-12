import {
  Activity,
  BatteryCharging,
  Cpu,
  Gauge,
  HardDrive,
  MonitorCheck,
  PauseCircle,
  RefreshCw,
  Save,
  Sliders,
  Thermometer,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type {
  AppSettingsDto,
  HardwareAssessmentDto,
  LiveTelemetrySnapshotDto,
  MonitoringMode,
  PerformanceProfile,
  UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { fetchHardwareAssessment, fetchLiveTelemetry } from "../lib/ipc";
import { Card, SectionHeader, StatTile } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

type TelemetryPreference = "auto" | "background" | "idle";

interface PerformanceViewProps {
  snapshot: ShellSnapshot;
  onSaveSettings: (input: UpdateAppSettingsInputDto) => Promise<AppSettingsDto>;
}

function clampInt(value: number, min: number, max: number): number {
  if (!Number.isFinite(value)) return min;
  return Math.max(min, Math.min(max, Math.round(value)));
}

export function PerformanceView({
  snapshot,
  onSaveSettings,
}: PerformanceViewProps) {
  const { diagnostics, settings, runtimeSession, source } = snapshot;
  const runtimeRunning = runtimeSession.lifecycleState === "running";

  const [selectedProfile, setSelectedProfile] = useState<PerformanceProfile>(
    settings.activePerformanceProfile
  );
  const [customVcpu, setCustomVcpu] = useState<number>(
    settings.customVcpuCount ?? 4
  );
  const [customMemoryMb, setCustomMemoryMb] = useState<number>(
    settings.customMemoryMb ?? 3072
  );
  const [customFpsCap, setCustomFpsCap] = useState<number>(
    settings.customFpsCap ?? 60
  );

  const [assessment, setAssessment] = useState<HardwareAssessmentDto | null>(
    null
  );
  const [telemetry, setTelemetry] = useState<LiveTelemetrySnapshotDto | null>(
    null
  );
  const [telemetryPreference, setTelemetryPreference] =
    useState<TelemetryPreference>(
      settings.adaptiveMonitoringEnabled ? "auto" : "idle"
    );
  const [sampling, setSampling] = useState(false);
  const [saving, setSaving] = useState(false);
  const [saveMessage, setSaveMessage] = useState<string | null>(null);

  useEffect(() => {
    setSelectedProfile(settings.activePerformanceProfile);
    if (settings.customVcpuCount !== undefined) {
      setCustomVcpu(settings.customVcpuCount);
    }
    if (settings.customMemoryMb !== undefined) {
      setCustomMemoryMb(settings.customMemoryMb);
    }
    if (settings.customFpsCap !== undefined) {
      setCustomFpsCap(settings.customFpsCap);
    }
  }, [
    settings.activePerformanceProfile,
    settings.customVcpuCount,
    settings.customMemoryMb,
    settings.customFpsCap,
  ]);

  const effectiveMode: MonitoringMode =
    telemetryPreference === "idle"
      ? "idle"
      : telemetryPreference === "background"
        ? "background"
        : runtimeRunning
          ? "active"
          : "idle";

  const cadenceMs =
    effectiveMode === "active"
      ? 1500
      : effectiveMode === "background"
        ? 7000
        : null;

  const refreshAssessment = useCallback(async () => {
    try {
      const res = await fetchHardwareAssessment();
      if (res) {
        setAssessment(res);
      }
    } catch {
      // Browser preview fallback
    }
  }, []);

  const sampleTelemetry = useCallback(
    async (modeOverride?: MonitoringMode) => {
      setSampling(true);
      try {
        const res = await fetchLiveTelemetry(modeOverride ?? effectiveMode);
        if (res) {
          setTelemetry(res);
        }
      } catch {
        // Browser preview fallback
      } finally {
        setSampling(false);
      }
    },
    [effectiveMode]
  );

  useEffect(() => {
    void refreshAssessment();
  }, [
    refreshAssessment,
    settings.activePerformanceProfile,
    settings.customVcpuCount,
    settings.customMemoryMb,
    settings.customFpsCap,
  ]);

  useEffect(() => {
    // Perform one immediate read when entering the view, then poll only on non-idle cadence.
    void sampleTelemetry(effectiveMode);
    if (cadenceMs === null) {
      return;
    }
    const timer = window.setInterval(() => {
      void sampleTelemetry(effectiveMode);
    }, cadenceMs);
    return () => {
      window.clearInterval(timer);
    };
  }, [effectiveMode, cadenceMs, sampleTelemetry]);

  const handleSaveProfile = async () => {
    setSaving(true);
    setSaveMessage(null);
    const vcpu = clampInt(customVcpu, 1, 32);
    const mem = clampInt(customMemoryMb, 512, 32768);
    const fps = clampInt(customFpsCap, 15, 144);
    setCustomVcpu(vcpu);
    setCustomMemoryMb(mem);
    setCustomFpsCap(fps);
    try {
      await onSaveSettings({
        activePerformanceProfile: selectedProfile,
        preferredGraphicsBackend: settings.preferredGraphicsBackend,
        reduceUiAnimations: settings.reduceUiAnimations,
        adaptiveMonitoringEnabled: telemetryPreference !== "idle",
        customVcpuCount: vcpu,
        customMemoryMb: mem,
        customFpsCap: fps,
      });
      await refreshAssessment();
      setSaveMessage(
        source === "tauri_ipc"
          ? "Saved performance profile & host-protected limits to SQLite."
          : "Updated profile in browser preview memory."
      );
    } catch (err) {
      setSaveMessage(
        `Save failed: ${err instanceof Error ? err.message : String(err)}`
      );
    } finally {
      setSaving(false);
    }
  };

  const memoryValue =
    telemetry?.hostMemoryUsedMb !== null &&
    telemetry?.hostMemoryUsedMb !== undefined &&
    telemetry?.hostMemoryTotalMb !== null &&
    telemetry?.hostMemoryTotalMb !== undefined
      ? `${(telemetry.hostMemoryUsedMb / 1024).toFixed(1)} / ${(telemetry.hostMemoryTotalMb / 1024).toFixed(1)} GB (${telemetry.hostMemoryPercent?.toFixed(0) ?? "—"}%)`
      : diagnostics.totalMemoryMb !== null &&
          diagnostics.availableMemoryMb !== null
        ? `${(diagnostics.availableMemoryMb / 1024).toFixed(1)} / ${(diagnostics.totalMemoryMb / 1024).toFixed(1)} GB free`
        : "Unavailable";

  const cpuValue =
    telemetry?.hostCpuUsagePercent !== null &&
    telemetry?.hostCpuUsagePercent !== undefined
      ? `${telemetry.hostCpuUsagePercent.toFixed(1)}%`
      : `${diagnostics.cpuArch} (${diagnostics.cpuLogicalCores}T)`;

  const gpuLabel =
    telemetry && telemetry.gpuAdapters.length > 0
      ? telemetry.gpuAdapters[0]
      : assessment && assessment.gpuAdapters.length > 0
        ? assessment.gpuAdapters[0]
        : "Unavailable outside Tauri";

  const freeDiskLabel =
    (telemetry?.freeStorageMb ?? assessment?.freeStorageMb) !== null &&
    (telemetry?.freeStorageMb ?? assessment?.freeStorageMb) !== undefined
      ? `${(((telemetry?.freeStorageMb ?? assessment?.freeStorageMb) ?? 0) / 1024).toFixed(1)} GB free`
      : "Unavailable";

  const hasUnsavedChanges =
    selectedProfile !== settings.activePerformanceProfile ||
    (selectedProfile === "custom" &&
      (customVcpu !== (settings.customVcpuCount ?? 4) ||
        customMemoryMb !== (settings.customMemoryMb ?? 3072) ||
        customFpsCap !== (settings.customFpsCap ?? 60)));

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Performance Center"
        subtitle="Host-aware VM resource clamping, real Win32 process telemetry, and zero-overhead adaptive cadence."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            <StatusPill
              label={
                cadenceMs === null
                  ? "Idle (Polling Paused)"
                  : `${effectiveMode === "active" ? "Active" : "Background"} (${(cadenceMs / 1000).toFixed(1)}s)`
              }
              tone={
                effectiveMode === "active"
                  ? "emerald"
                  : effectiveMode === "background"
                    ? "cyan"
                    : "neutral"
              }
            />
            <StatusPill
              label={
                assessment
                  ? `Tier: ${assessment.tier}`
                  : "Live Win32 Hardware Probe"
              }
              tone={assessment?.tier === "compatible" ? "emerald" : "cyan"}
            />
          </div>
        }
      />

      <PreviewNoticeBanner
        title="Honest Telemetry Policy (No Fabricated FPS or Fake Sensors)"
        detail="CPU %, host RAM, launcher working set, QEMU/emulator process tree CPU & memory, and Windows Energy Saver power state use native Win32 kernel APIs. Unsupported non-admin hardware sensors (CPU die temp, GPU %, per-process VRAM) are explicitly reported as Unavailable."
      />

      <section className="grid grid-cols-1 gap-4 sm:grid-cols-2 xl:grid-cols-4">
        <StatTile
          icon={<Cpu className="h-4 w-4 text-cyan-400" aria-hidden="true" />}
          label="Host CPU Utilization"
          value={cpuValue}
          hint={`${diagnostics.cpuLogicalCores} logical threads • ${diagnostics.cpuIdentifier ?? diagnostics.cpuArch}`}
          accent="cyan"
        />
        <StatTile
          icon={<HardDrive className="h-4 w-4 text-violet-400" aria-hidden="true" />}
          label="Host RAM In Use"
          value={memoryValue}
          hint={`Disk: ${freeDiskLabel} • Launcher: ${telemetry?.launcherMemoryMb !== null && telemetry?.launcherMemoryMb !== undefined ? `${telemetry.launcherMemoryMb} MB` : "—"}`}
          accent="violet"
        />
        <StatTile
          icon={<MonitorCheck className="h-4 w-4 text-cyan-400" aria-hidden="true" />}
          label="Display Adapter (Win32)"
          value={gpuLabel}
          hint={`GPU %: ${telemetry?.gpuUsagePercent !== null && telemetry?.gpuUsagePercent !== undefined ? `${telemetry.gpuUsagePercent.toFixed(1)}%` : "Unavailable"} • VRAM: ${telemetry?.gpuMemoryMb !== null && telemetry?.gpuMemoryMb !== undefined ? `${telemetry.gpuMemoryMb} MB` : "Unavailable"}`}
          accent="cyan"
        />
        <StatTile
          icon={<Activity className="h-4 w-4 text-emerald-400" aria-hidden="true" />}
          label="Clamped VM Target"
          value={
            assessment
              ? `${assessment.clampedVmSpec.vcpuCount} vCPU • ${(assessment.clampedVmSpec.memoryMb / 1024).toFixed(1)} GB`
              : "Host-protected"
          }
          hint={
            assessment
              ? `${assessment.clampedVmSpec.width}×${assessment.clampedVmSpec.height} @ ${assessment.clampedVmSpec.fpsCap} FPS`
              : "Probing clamped limits..."
          }
          accent="emerald"
        />
      </section>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex flex-wrap items-center justify-between gap-2">
            <div>
              <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
                <Gauge className="h-4 w-4 text-cyan-400" aria-hidden="true" />
                Live Launcher & Runtime VM Telemetry
              </h2>
              <p className="mt-0.5 text-xs text-zinc-400">
                Direct Win32 Toolhelp & ProcessTimes tree snapshot (`emulator` + `qemu-system-x86_64`).
              </p>
            </div>
            <button
              type="button"
              onClick={() => void sampleTelemetry(effectiveMode)}
              disabled={sampling}
              className="inline-flex items-center gap-1.5 rounded-lg border border-zinc-700 bg-zinc-900/70 px-3 py-1.5 text-xs font-medium text-zinc-200 transition-colors hover:border-cyan-500/40 hover:text-cyan-200 disabled:opacity-60"
            >
              <RefreshCw
                aria-hidden="true"
                className={`h-3.5 w-3.5 ${sampling ? "animate-spin" : ""}`}
              />
              Sample Now
            </button>
          </div>

          <dl className="mt-4 grid grid-cols-2 gap-3 text-xs">
            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Runtime Process State</dt>
              <dd className="mt-1 font-mono text-sm font-semibold text-zinc-100">
                {telemetry?.runtimePid
                  ? `PID ${telemetry.runtimePid}`
                  : runtimeRunning
                    ? "Running (PID pending)"
                    : "Stopped"}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">VM Tree CPU Usage</dt>
              <dd className="mt-1 font-mono text-sm font-semibold text-zinc-100">
                {telemetry?.runtimeCpuPercent !== null &&
                telemetry?.runtimeCpuPercent !== undefined
                  ? `${telemetry.runtimeCpuPercent.toFixed(1)}%`
                  : telemetry?.runtimePid
                    ? "Calibrating delta..."
                    : "Unavailable"}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">VM Working Set RAM</dt>
              <dd className="mt-1 font-mono text-sm font-semibold text-zinc-100">
                {telemetry?.runtimeWorkingSetMb !== null &&
                telemetry?.runtimeWorkingSetMb !== undefined
                  ? `${telemetry.runtimeWorkingSetMb} MB`
                  : "Unavailable"}
              </dd>
            </div>
            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">VM Private Commit</dt>
              <dd className="mt-1 font-mono text-sm font-semibold text-zinc-100">
                {telemetry?.runtimePrivateCommitMb !== null &&
                telemetry?.runtimePrivateCommitMb !== undefined
                  ? `${telemetry.runtimePrivateCommitMb} MB`
                  : "Unavailable"}
              </dd>
            </div>
          </dl>

          <div className="mt-4 flex flex-wrap items-center justify-between gap-2 border-t border-zinc-800/70 pt-3 text-xs">
            <span className="text-zinc-400">Monitoring Cadence</span>
            <div className="flex flex-wrap gap-1.5" role="group" aria-label="Monitoring cadence">
              {(
                [
                  { id: "auto", label: "Auto (1.5s Active / Idle)" },
                  { id: "background", label: "Background (7s)" },
                  { id: "idle", label: "Paused (0ms)" },
                ] as const
              ).map((option) => {
                const active = telemetryPreference === option.id;
                return (
                  <button
                    key={option.id}
                    type="button"
                    aria-pressed={active}
                    onClick={() => setTelemetryPreference(option.id)}
                    className={`rounded-md border px-2.5 py-1 text-[11px] font-medium transition-colors ${
                      active
                        ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-200"
                        : "border-zinc-800 bg-[#0b0d14] text-zinc-400 hover:border-zinc-700 hover:text-zinc-200"
                    }`}
                  >
                    {option.id === "idle" && (
                      <PauseCircle className="mr-1 inline h-3 w-3" aria-hidden="true" />
                    )}
                    {option.label}
                  </button>
                );
              })}
            </div>
          </div>
        </Card>

        <Card>
          <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Thermometer className="h-4 w-4 text-violet-400" aria-hidden="true" />
            Power, Throttling & Honest Sensor Boundaries
          </h2>
          <div className="mt-4 grid grid-cols-1 gap-3 sm:grid-cols-2 text-xs">
            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <div className="flex items-center gap-1.5 text-zinc-400">
                <BatteryCharging className="h-3.5 w-3.5 text-emerald-400" aria-hidden="true" />
                Windows Power & Throttling
              </div>
              <div className="mt-1 font-medium text-zinc-100">
                {telemetry?.thermalThrottlingStatus ??
                  "Unavailable outside Tauri"}
              </div>
              <div className="mt-1 text-[11px] text-zinc-400">
                {telemetry?.acPowerOnline === true
                  ? "AC Power Plugged In"
                  : telemetry?.acPowerOnline === false
                    ? "Running on Battery"
                    : "Power source unknown"}
                {telemetry?.batteryPercent !== null &&
                telemetry?.batteryPercent !== undefined
                  ? ` • ${telemetry.batteryPercent}%`
                  : ""}
              </div>
            </div>

            <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <div className="text-zinc-400">Hardware Die / GPU Telemetry</div>
              <div className="mt-1 font-mono text-zinc-200">
                CPU Temp:{" "}
                <span className="text-amber-300">
                  {telemetry?.cpuTempCelsius !== null &&
                  telemetry?.cpuTempCelsius !== undefined
                    ? `${telemetry.cpuTempCelsius.toFixed(1)} °C`
                    : "Unavailable"}
                </span>
              </div>
              <div className="mt-1 font-mono text-zinc-200">
                GPU Load / VRAM:{" "}
                <span className="text-amber-300">
                  {telemetry?.gpuUsagePercent !== null &&
                  telemetry?.gpuUsagePercent !== undefined
                    ? `${telemetry.gpuUsagePercent.toFixed(1)}%`
                    : "Unavailable"}
                </span>
              </div>
            </div>
          </div>

          {telemetry && telemetry.sensorNotes.length > 0 && (
            <ul className="mt-3 space-y-1 text-[11px] text-zinc-400">
              {telemetry.sensorNotes.map((note) => (
                <li key={note}>• {note}</li>
              ))}
            </ul>
          )}
        </Card>
      </div>

      <Card>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Sliders className="h-4 w-4 text-cyan-400" aria-hidden="true" />
              Resource Allocation Profile
            </h2>
            <p className="mt-0.5 text-xs text-zinc-400">
              Host recommendation:{" "}
              <span className="font-mono text-cyan-300">
                {assessment?.recommendedProfile ??
                  settings.activePerformanceProfile}
              </span>
              . Active saved:{" "}
              <span className="font-mono text-emerald-300">
                {settings.activePerformanceProfile}
              </span>
              .
            </p>
          </div>
          <div className="flex items-center gap-2">
            {hasUnsavedChanges && (
              <StatusPill label="Unsaved Profile Changes" tone="amber" />
            )}
            <button
              type="button"
              disabled={saving}
              onClick={() => void handleSaveProfile()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-1.5 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25 disabled:opacity-60"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {saving ? "Saving..." : "Save Profile & Resources"}
            </button>
          </div>
        </div>

        {saveMessage && (
          <div
            role={saveMessage.startsWith("Save failed:") ? "alert" : "status"}
            aria-live="polite"
            className="mb-4 rounded-lg border border-cyan-500/35 bg-cyan-500/10 px-4 py-2.5 text-xs text-cyan-200"
          >
            {saveMessage}
          </div>
        )}

        <ProfileSelector
          selected={selectedProfile}
          onChange={setSelectedProfile}
        />

        {selectedProfile === "custom" && (
          <div className="mt-4 grid grid-cols-1 gap-4 rounded-xl border border-violet-500/30 bg-[#0b0d14] p-4 sm:grid-cols-3 text-xs">
            <label className="block">
              <span className="font-medium text-zinc-200">
                Custom vCPUs (1–32, host-clamped)
              </span>
              <input
                type="number"
                min={1}
                max={32}
                value={customVcpu}
                onChange={(e) =>
                  setCustomVcpu(Number.parseInt(e.target.value, 10) || 1)
                }
                className="mt-1.5 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 font-mono text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
              />
              <span className="mt-1 block text-[11px] text-zinc-400">
                Host safe cap reserves at least 2 threads for Windows.
              </span>
            </label>

            <label className="block">
              <span className="font-medium text-zinc-200">
                Custom RAM MB (512–32768)
              </span>
              <input
                type="number"
                min={512}
                max={32768}
                step={256}
                value={customMemoryMb}
                onChange={(e) =>
                  setCustomMemoryMb(
                    Number.parseInt(e.target.value, 10) || 512
                  )
                }
                className="mt-1.5 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 font-mono text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
              />
              <span className="mt-1 block text-[11px] text-zinc-400">
                Clamped automatically so Windows keeps safe headroom.
              </span>
            </label>

            <label className="block">
              <span className="font-medium text-zinc-200">
                Custom FPS Cap (15–144)
              </span>
              <input
                type="number"
                min={15}
                max={144}
                step={5}
                value={customFpsCap}
                onChange={(e) =>
                  setCustomFpsCap(Number.parseInt(e.target.value, 10) || 30)
                }
                className="mt-1.5 w-full rounded-lg border border-zinc-800 bg-zinc-950 px-3 py-2 font-mono text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
              />
              <span className="mt-1 block text-[11px] text-zinc-400">
                Guest surface frame-pacing target.
              </span>
            </label>
          </div>
        )}
      </Card>

      {assessment && assessment.reasons.length > 0 && (
        <Card>
          <h2 className="text-sm font-semibold text-zinc-100">
            Host Compatibility & Clamping Notes
          </h2>
          <ul className="mt-3 space-y-1.5 text-xs text-zinc-300">
            {assessment.reasons.map((reason) => (
              <li key={reason}>• {reason}</li>
            ))}
          </ul>
        </Card>
      )}
    </div>
  );
}
