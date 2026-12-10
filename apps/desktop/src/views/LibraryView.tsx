import { FolderOpen, Gamepad2, Store } from "lucide-react";
import { useState } from "react";
import type { NavSectionId } from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";

type LibraryFilter = "all" | "ready" | "downloaded" | "running";

const FILTERS: Array<{ id: LibraryFilter; label: string }> = [
  { id: "all", label: "All Entries (0)" },
  { id: "ready", label: "Ready to Launch (0)" },
  { id: "downloaded", label: "Downloaded Only (0)" },
  { id: "running", label: "Running Now (0)" },
];

export function LibraryView({
  onNavigate,
}: {
  onNavigate: (section: NavSectionId) => void;
}) {
  const [filter, setFilter] = useState<LibraryFilter>("all");

  return (
    <div className="space-y-6">
      <SectionHeader
        title="My Games"
        subtitle="Unified Android game library separating downloaded artifacts, installed packages, ready-to-launch games, and active sessions."
        actions={<StatusPill label="Phase 8 Backend Pending" tone="violet" />}
      />

      <PreviewNoticeBanner
        title="Honest Empty Library"
        detail="No fabricated installed games are displayed. Downloaded APKs are never treated as installed until verified and installed into the FF Android Runtime (Phases 7–8)."
      />

      <div className="flex flex-wrap gap-1.5">
        {FILTERS.map((f) => (
          <button
            key={f.id}
            type="button"
            onClick={() => setFilter(f.id)}
            className={`rounded-lg border px-3 py-1.5 text-xs font-medium transition-colors ${
              filter === f.id
                ? "border-violet-500/50 bg-violet-500/15 text-violet-200"
                : "border-zinc-800 bg-[#10131d] text-zinc-400 hover:text-zinc-200"
            }`}
          >
            {f.label}
          </button>
        ))}
      </div>

      <Card>
        <div className="flex flex-col items-center justify-center py-12 text-center">
          <div className="flex h-12 w-12 items-center justify-center rounded-xl border border-zinc-800 bg-[#0b0d14] text-zinc-400">
            <Gamepad2 className="h-6 w-6" />
          </div>
          <h2 className="mt-4 text-base font-semibold text-zinc-100">
            No games in "{filter}" state yet
          </h2>
          <p className="mt-1.5 max-w-md text-xs leading-relaxed text-zinc-400">
            Once Phase 4 (Android Runtime PoC), Phase 7 (APK Manager), and
            Phase 8 (Gaming Center) are wired, installed packages and imported
            APKs will appear here with launch status and runtime association.
          </p>
          <div className="mt-5 flex flex-wrap justify-center gap-2.5">
            <button
              type="button"
              onClick={() => onNavigate("store")}
              className="inline-flex items-center gap-2 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-2 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25"
            >
              <Store className="h-3.5 w-3.5" />
              Browse FF Store Preview
            </button>
            <button
              type="button"
              onClick={() => onNavigate("downloads")}
              className="inline-flex items-center gap-2 rounded-lg border border-zinc-700 bg-zinc-900 px-3.5 py-2 text-xs font-medium text-zinc-200 transition-colors hover:bg-zinc-800"
            >
              <FolderOpen className="h-3.5 w-3.5" />
              Inspect APK Import Flow
            </button>
          </div>
        </div>
      </Card>
    </div>
  );
}
