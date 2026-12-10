import { FolderCog, Sliders } from "lucide-react";
import { useState } from "react";
import type { GraphicsBackend, PerformanceProfile } from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { ProfileSelector } from "../components/ProfileSelector";
import { StatusPill } from "../components/StatusPill";

export function SettingsView({ snapshot }: { snapshot: ShellSnapshot }) {
  const { bootstrap } = snapshot;
  const [profile, setProfile] = useState<PerformanceProfile>(
    bootstrap.performanceProfile
  );
  const [graphics, setGraphics] = useState<GraphicsBackend>("auto");
  const [reduceAnimations, setReduceAnimations] = useState(false);

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Settings"
        subtitle="Configure launcher behavior, default runtime resources, graphics backend preferences, and local storage paths."
        actions={<StatusPill label="SQLite Persistence in Phase 3" tone="amber" />}
      />

      <PreviewNoticeBanner
        title="Phase 2 Interactive Preview"
        detail="Controls below preview Phase 3 settings schemas. Local SQLite persistence (`ff-database`) will save changes offline starting in Phase 3."
      />

      <Card>
        <h2 className="mb-3 flex items-center gap-2 text-sm font-semibold text-zinc-100">
          <Sliders className="h-4 w-4 text-cyan-400" />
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
          </div>
        </Card>

        <Card>
          <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <FolderCog className="h-4 w-4 text-violet-400" />
            Resolved Local Storage Directories
          </h2>
          <dl className="mt-4 space-y-3 text-xs">
            <div className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3">
              <dt className="text-zinc-400">Data Directory</dt>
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
          </dl>
        </Card>
      </div>
    </div>
  );
}
