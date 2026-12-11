import {
  Activity,
  Cpu,
  Download,
  Gamepad2,
  Keyboard,
  LayoutDashboard,
  Settings,
  ShieldCheck,
  Store,
  UserCircle2,
} from "lucide-react";
import type { NavSectionId } from "@shared/contracts/ipc";

export interface NavItem {
  id: NavSectionId;
  label: string;
  phaseBadge?: string;
  icon: typeof LayoutDashboard;
}

export const NAV_ITEMS: NavItem[] = [
  { id: "dashboard", label: "Dashboard", icon: LayoutDashboard },
  { id: "store", label: "FF Store", phaseBadge: "Ph 3", icon: Store },
  { id: "library", label: "My Games", phaseBadge: "Ph 6", icon: Gamepad2 },
  { id: "downloads", label: "Downloads", phaseBadge: "APK", icon: Download },
  { id: "controls", label: "Controls", phaseBadge: "Ph 5", icon: Keyboard },
  { id: "runtime", label: "FF Runtime", phaseBadge: "Ph 1", icon: Cpu },
  { id: "performance", label: "Performance", phaseBadge: "Ph 7", icon: Activity },
  { id: "settings", label: "Settings", phaseBadge: "Local", icon: Settings },
  { id: "account", label: "Account", phaseBadge: "Optional", icon: UserCircle2 },
];

interface SidebarProps {
  activeSection: NavSectionId;
  onSelectSection: (section: NavSectionId) => void;
  appVersion: string;
}

export function Sidebar({
  activeSection,
  onSelectSection,
  appVersion,
}: SidebarProps) {
  return (
    <aside className="flex h-full w-64 shrink-0 flex-col border-r border-zinc-800/80 bg-[#0b0d14]">
      <div className="flex items-center gap-3 border-b border-zinc-800/80 px-5 py-4">
        <div className="flex h-9 w-9 items-center justify-center rounded-lg border border-violet-500/40 bg-gradient-to-br from-violet-600/30 to-cyan-500/20 text-cyan-300 shadow-sm">
          <ShieldCheck className="h-5 w-5" />
        </div>
        <div>
          <div className="text-sm font-semibold tracking-wide text-zinc-100">
            FF LAUNCHER
          </div>
          <div className="text-[11px] text-zinc-400">
            Windows x64 • v{appVersion}
          </div>
        </div>
      </div>

      <nav className="flex-1 space-y-1 overflow-y-auto px-3 py-4" aria-label="Primary">
        {NAV_ITEMS.map((item) => {
          const Icon = item.icon;
          const isActive = activeSection === item.id;
          return (
            <button
              key={item.id}
              type="button"
              aria-current={isActive ? "page" : undefined}
              onClick={() => onSelectSection(item.id)}
              className={`group flex w-full items-center justify-between rounded-lg px-3 py-2.5 text-left text-sm transition-colors ${
                isActive
                  ? "border border-violet-500/40 bg-violet-500/15 text-white"
                  : "border border-transparent text-zinc-400 hover:bg-zinc-800/50 hover:text-zinc-100"
              }`}
            >
              <span className="flex items-center gap-3">
                <Icon
                  aria-hidden="true"
                  className={`h-4 w-4 transition-colors ${
                    isActive
                      ? "text-cyan-300"
                      : "text-zinc-400 group-hover:text-zinc-200"
                  }`}
                />
                <span className="font-medium">{item.label}</span>
              </span>
              {item.phaseBadge && (
                <span className="rounded bg-zinc-900/90 px-1.5 py-0.5 text-[10px] font-medium text-zinc-400 ring-1 ring-zinc-800">
                  {item.phaseBadge}
                </span>
              )}
            </button>
          );
        })}
      </nav>

      <div className="border-t border-zinc-800/80 p-4">
        <div className="rounded-lg border border-zinc-800 bg-[#10131d] p-3">
          <div className="flex items-center justify-between">
            <span className="text-xs font-medium text-zinc-200">Guest Mode</span>
            <span className="h-2 w-2 rounded-full bg-emerald-400" />
          </div>
          <p className="mt-1 text-[11px] leading-relaxed text-zinc-400">
            No account required. Local-first architecture active.
          </p>
        </div>
      </div>
    </aside>
  );
}
