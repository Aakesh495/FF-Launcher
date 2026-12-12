import type { PerformanceProfile } from "@shared/contracts/ipc";
import { Gauge, Leaf, Sliders, Zap } from "lucide-react";

interface ProfileOption {
  id: PerformanceProfile;
  title: string;
  subtitle: string;
  presetSummary: string;
  icon: typeof Leaf;
}

const PROFILES: ProfileOption[] = [
  {
    id: "potato",
    title: "Low Resource (Potato)",
    subtitle: "Low-spec PCs & battery saving",
    presetSummary: "2 vCPU • 2 GB RAM • 720p • 30 FPS cap • reduced motion",
    icon: Leaf,
  },
  {
    id: "balanced",
    title: "Balanced Mode",
    subtitle: "Recommended everyday gaming",
    presetSummary: "4 vCPU • 4 GB RAM • 900p • 60 FPS cap • adaptive monitoring",
    icon: Gauge,
  },
  {
    id: "performance",
    title: "Performance Mode",
    subtitle: "Higher allocation where hardware permits",
    presetSummary: "6 vCPU • 6 GB RAM • 1080p • 90 FPS target • Vulkan priority",
    icon: Zap,
  },
  {
    id: "custom",
    title: "Custom Profile",
    subtitle: "Hardware-clamped manual tuning",
    presetSummary: "User vCPU, RAM MB & FPS cap clamped safely for host stability",
    icon: Sliders,
  },
];

interface ProfileSelectorProps {
  selected: PerformanceProfile;
  onChange: (profile: PerformanceProfile) => void;
  disabled?: boolean;
}

export function ProfileSelector({
  selected,
  onChange,
  disabled = false,
}: ProfileSelectorProps) {
  return (
    <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 xl:grid-cols-4">
      {PROFILES.map((profile) => {
        const Icon = profile.icon;
        const active = selected === profile.id;
        return (
          <button
            key={profile.id}
            type="button"
            aria-pressed={active}
            disabled={disabled}
            onClick={() => onChange(profile.id)}
            className={`flex flex-col items-start rounded-xl border p-4 text-left transition-all duration-150 ${
              active
                ? "border-cyan-400/60 bg-gradient-to-br from-violet-500/15 to-cyan-500/10 shadow-[0_0_24px_rgba(34,211,238,0.08)]"
                : "border-zinc-800/90 bg-[#0b0d14] hover:border-zinc-700 hover:bg-[#121623]"
            } ${disabled ? "cursor-not-allowed opacity-60" : ""}`}
          >
            <div className="flex w-full items-center justify-between">
              <div className="flex items-center gap-2">
                <Icon
                  aria-hidden="true"
                  className={`h-4 w-4 ${active ? "text-cyan-300" : "text-zinc-400"}`}
                />
                <span className="text-sm font-semibold text-zinc-100">
                  {profile.title}
                </span>
              </div>
              {active && (
                <span className="rounded-full bg-cyan-500/20 px-2 py-0.5 text-[10px] font-semibold uppercase tracking-wide text-cyan-200">
                  Active
                </span>
              )}
            </div>
            <p className="mt-1.5 text-xs text-zinc-400">{profile.subtitle}</p>
            <div className="mt-3 w-full rounded-lg border border-zinc-800/80 bg-[#080a0f] px-2.5 py-1.5 font-mono text-[11px] text-zinc-300">
              {profile.presetSummary}
            </div>
          </button>
        );
      })}
    </div>
  );
}
