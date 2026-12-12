import { FolderCog, Save, Sliders } from "lucide-react";
import { useState } from "react";
import type {
  AppSettingsDto,
  GraphicsBackend,
  PerformanceProfile,
  UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

interface SettingsViewProps {
  snapshot: ShellSnapshot;
  onSaveSettings: (input: UpdateAppSettingsInputDto) => Promise<AppSettingsDto>;
}

export function SettingsView({ snapshot, onSaveSettings }: SettingsViewProps) {
  const { bootstrap, settings, source } = snapshot;
  const [profile, setProfile] = useState<PerformanceProfile>(
    settings.activePerformanceProfile
  );
  const [graphics, setGraphics] = useState<GraphicsBackend>(
    settings.preferredGraphicsBackend
  );
  const [reduceAnimations, setReduceAnimations] = useState(
    settings.reduceUiAnimations
  );
  const [adaptiveMonitoring, setAdaptiveMonitoring] = useState(
    settings.adaptiveMonitoringEnabled
  );
  const [saving, setSaving] = useState(false);
  const [saveMessage, setSaveMessage] = useState<string | null>(null);

  const handleSave = async () => {
    setSaving(true);
    setSaveMessage(null);
    try {
      await onSaveSettings({
        activePerformanceProfile: profile,
        preferredGraphicsBackend: graphics,
        reduceUiAnimations: reduceAnimations,
        adaptiveMonitoringEnabled: adaptiveMonitoring,
        customVcpuCount: settings.customVcpuCount,
        customMemoryMb: settings.customMemoryMb,
        customFpsCap: settings.customFpsCap,
      });
      setSaveMessage(
        source === "tauri_ipc"
          ? "Saved to local SQLite database."
          : "Updated in browser preview memory."
      );
    } catch (err) {
      setSaveMessage(
        `Save failed: ${err instanceof Error ? err.message : String(err)}`
      );
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Settings"
        subtitle="Offline-first local settings stored in SQLite (`ff_launcher.sqlite`)."
        actions={
          <div className="flex items-center gap-2">
            <StatusPill
              label={
                source === "tauri_ipc"
                  ? "SQLite Persistence Active"
                  : "Browser Preview Memory"
              }
              tone={source === "tauri_ipc" ? "emerald" : "amber"}
            />
            <button
              type="button"
              disabled={saving}
              onClick={handleSave}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-1.5 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25 disabled:opacity-60"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {saving ? "Saving..." : "Save Settings"}
            </button>
          </div>
        }
      />

      {saveMessage && (
        <div
          role={saveMessage.startsWith("Save failed:") ? "alert" : "status"}
          aria-live="polite"
          className="rounded-lg border border-cyan-500/35 bg-cyan-500/10 px-4 py-2.5 text-xs text-cyan-200"
        >
          {saveMessage}
        </div>
      )}

      <Card>
        <h2 className="mb-3 flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Sliders className="h-4 w-4 text-cyan-400" aria-hidden="true" />
          Default Performance Profile
        </h2>
        <ProfileSelector selected={profile} onChange={setProfile} />
      </Card>

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <h2 className="text-sm font-semibold text-zinc-100">
            Graphics & Interface Preferences
          </h2>
          <div className="mt-4 space-y-4 text-xs">
            <label className="block">
              <span className="text-zinc-300">Preferred Graphics Backend</span>
              <select
                value={graphics}
                onChange={(e) => setGraphics(e.target.value as GraphicsBackend)}
                className="mt-1.5 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
              >
                <option value="auto">Auto (gfxstream + ANGLE)</option>
                <option value="vulkan">Vulkan Passthrough</option>
                <option value="direct3d11_angle">Direct3D 11 (ANGLE)</option>
                <option value="swiftshader_fallback">
                  SwiftShader CPU Fallback (Diagnostics Only)
                </option>
              </select>
            </label>

            <label className="flex items-center justify-between rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <div>
                <div className="font-medium text-zinc-200">
                  Reduce UI Animations (Potato Mode UX)
                </div>
                <div className="mt-0.5 text-zinc-400">
                  Minimizes transitions on integrated or low-end GPUs.
                </div>
              </div>
              <input
                type="checkbox"
                checked={reduceAnimations}
                onChange={(e) => setReduceAnimations(e.target.checked)}
                className="h-4 w-4 accent-cyan-400"
              />
            </label>

            <label className="flex items-center justify-between rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3">
              <div>
                <div className="font-medium text-zinc-200">
                  Adaptive Performance Sampling
                </div>
                <div className="mt-0.5 text-zinc-400">
                  Slows monitoring intervals in background/idle states.
                </div>
              </div>
              <input
                type="checkbox"
                checked={adaptiveMonitoring}
                onChange={(e) => setAdaptiveMonitoring(e.target.checked)}
                className="h-4 w-4 accent-cyan-400"
              />
            </label>
          </div>
        </Card>

        <Card>
          <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <FolderCog className="h-4 w-4 text-violet-400" aria-hidden="true" />
            Resolved Local Storage Directories
          </h2>
          <dl className="mt-4 space-y-3 text-xs">
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Data Directory (SQLite DB)</dt>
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
              <dt className="text-zinc-400">Last Saved Timestamp</dt>
              <dd className="mt-1 font-mono text-zinc-300">
                {settings.updatedAt}
              </dd>
            </div>
          </dl>
        </Card>
      </div>
    </div>
  );
}
