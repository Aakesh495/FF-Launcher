import { Activity, Cpu, Monitor, Save, Shield } from "lucide-react";
import { useEffect, useState } from "react";
import type {
  AppSettingsDto,
  PerformanceProfile,
  RuntimeSessionStatusDto,
  UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { ProfileSelector } from "../components/ProfileSelector";
import {
  RuntimeControlCenter,
  toneForLifecycle,
} from "../components/RuntimeControlCenter";
import { StatusPill } from "../components/StatusPill";

interface RuntimeViewProps {
  snapshot: ShellSnapshot;
  onSessionUpdate: (next: RuntimeSessionStatusDto) => void;
  onSaveSettings: (input: UpdateAppSettingsInputDto) => Promise<AppSettingsDto>;
}

export function RuntimeView({
  snapshot,
  onSessionUpdate,
  onSaveSettings,
}: RuntimeViewProps) {
  const { runtime, runtimeSession, diagnostics, settings, source } = snapshot;
  const [selectedProfile, setSelectedProfile] = useState<PerformanceProfile>(
    settings.activePerformanceProfile
  );
  const [savingPreset, setSavingPreset] = useState(false);
  const [presetMessage, setPresetMessage] = useState<string | null>(null);

  useEffect(() => {
    setSelectedProfile(settings.activePerformanceProfile);
  }, [settings.activePerformanceProfile]);

  const handleSavePreset = async () => {
    setSavingPreset(true);
    setPresetMessage(null);
    try {
      await onSaveSettings({
        activePerformanceProfile: selectedProfile,
        preferredGraphicsBackend: settings.preferredGraphicsBackend,
        reduceUiAnimations: settings.reduceUiAnimations,
        adaptiveMonitoringEnabled: settings.adaptiveMonitoringEnabled,
        customVcpuCount: settings.customVcpuCount,
        customMemoryMb: settings.customMemoryMb,
        customFpsCap: settings.customFpsCap,
      });
      setPresetMessage(
        source === "tauri_ipc"
          ? "Saved active preset to SQLite. Applied on next runtime start."
          : "Updated preset in browser preview memory."
      );
    } catch (err) {
      setPresetMessage(
        `Save failed: ${err instanceof Error ? err.message : String(err)}`
      );
    } finally {
      setSavingPreset(false);
    }
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="FF Runtime"
        subtitle="Backend-agnostic Android runtime engine powered by WHPX + AOSP gfxstream (pure 64-bit x86_64)."
        actions={
          <StatusPill
            label={`State: ${runtimeSession.lifecycleState}`}
            tone={toneForLifecycle(runtimeSession.lifecycleState)}
          />
        }
      />

      <RuntimeControlCenter
        session={runtimeSession}
        isTauri={source === "tauri_ipc"}
        onSessionUpdate={onSessionUpdate}
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Cpu className="h-4 w-4 text-cyan-400" aria-hidden="true" />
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
            <Shield className="h-4 w-4 text-violet-400" aria-hidden="true" />
            Host Prerequisites & Session Health
          </div>
          <p className="mt-3 text-xs leading-relaxed text-zinc-300">
            {runtime.summary}
          </p>
          <div className="mt-4 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3 text-xs text-zinc-300">
            <div className="flex items-center justify-between">
              <span className="text-zinc-400">WHPX Probe Status</span>
              <span className="font-mono text-cyan-300">
                {diagnostics.virtualizationSupport}
              </span>
            </div>
            <div className="mt-2 grid grid-cols-1 gap-1.5 border-t border-zinc-800/70 pt-2 sm:grid-cols-3">
              <div>
                <span className="text-zinc-400">QEMU: </span>
                <span className="font-mono text-zinc-100">
                  {diagnostics.qemuSystem.found ? "Ready" : "Missing"}
                </span>
              </div>
              <div>
                <span className="text-zinc-400">qemu-img: </span>
                <span className="font-mono text-zinc-100">
                  {diagnostics.qemuImg.found ? "Ready" : "Missing"}
                </span>
              </div>
              <div>
                <span className="text-zinc-400">ADB: </span>
                <span className="font-mono text-zinc-100">
                  {diagnostics.adb.found ? "Ready" : "Missing"}
                </span>
              </div>
            </div>
            <div className="mt-2 space-y-1 border-t border-zinc-800/70 pt-2 text-zinc-300">
              {diagnostics.notes.map((note) => (
                <div key={note}>• {note}</div>
              ))}
            </div>
          </div>
        </Card>
      </div>

      <Card>
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <Monitor className="h-4 w-4 text-cyan-400" aria-hidden="true" />
            Virtual Device Resource Presets
          </div>
          <div className="flex flex-wrap items-center gap-2">
            <div className="flex items-center gap-1.5 text-xs text-zinc-400">
              <Activity className="h-3.5 w-3.5" aria-hidden="true" />
              <span>Clamped at launch against live Win32 host capacity</span>
            </div>
            <button
              type="button"
              disabled={
                savingPreset || selectedProfile === settings.activePerformanceProfile
              }
              onClick={() => void handleSavePreset()}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3 py-1.5 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {savingPreset ? "Saving..." : "Save Preset"}
            </button>
          </div>
        </div>
        {presetMessage && (
          <div
            role={presetMessage.startsWith("Save failed:") ? "alert" : "status"}
            aria-live="polite"
            className="mb-3 rounded-lg border border-cyan-500/35 bg-cyan-500/10 px-3.5 py-2 text-xs text-cyan-200"
          >
            {presetMessage}
          </div>
        )}
        <ProfileSelector
          selected={selectedProfile}
          onChange={setSelectedProfile}
        />
      </Card>
    </div>
  );
}
