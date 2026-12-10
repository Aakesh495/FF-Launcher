import { CheckCircle2, Cloud, Lock, UserCheck } from "lucide-react";
import { Card, SectionHeader } from "../components/Panel";
import { StatusPill } from "../components/StatusPill";

const GUEST_CAPABILITIES = [
  "Browse FF Store & inspect compatibility metadata",
  "Download authorized free and open-source games",
  "Import and validate local APK files",
  "Manage local library & launch supported games",
  "Use local SQLite settings & performance profiles",
  "Run hardware diagnostics & performance monitoring",
];

export function AccountView() {
  return (
    <div className="space-y-6">
      <SectionHeader
        title="Guest Mode & Optional Account"
        subtitle="FF Launcher never forces account registration to install or play games locally."
        actions={<StatusPill label="Guest Mode Active" tone="emerald" />}
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <UserCheck className="h-4 w-4 text-emerald-400" />
            Active Session: Local Guest Profile
          </div>
          <p className="mt-2 text-xs leading-relaxed text-zinc-400">
            All core launcher features operate offline and locally without an
            account:
          </p>
          <ul className="mt-4 space-y-2">
            {GUEST_CAPABILITIES.map((cap) => (
              <li
                key={cap}
                className="flex items-center gap-2 rounded-lg border border-zinc-800/70 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-200"
              >
                <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" />
                {cap}
              </li>
            ))}
          </ul>
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Cloud className="h-4 w-4 text-violet-400" />
              Optional Cloud Sync
            </div>
            <StatusPill label="Scheduled: Phase 10" tone="violet" />
          </div>
          <p className="mt-3 text-xs leading-relaxed text-zinc-400">
            Phase 10 introduces optional authentication for settings backup,
            library metadata sync, and download history sync.
          </p>
          <div className="mt-4 flex items-start gap-2.5 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3 text-xs text-zinc-300">
            <Lock className="mt-0.5 h-4 w-4 shrink-0 text-cyan-400" />
            <span>
              Security boundary: FF Launcher accounts remain separate from
              individual Android game logins. Game passwords are never stored,
              and launcher tokens use Windows Credential Manager / DPAPI.
            </span>
          </div>
          <button
            type="button"
            disabled
            className="mt-5 cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-4 py-2 text-xs font-medium text-zinc-500"
          >
            Sign In (Optional — Phase 10)
          </button>
        </Card>
      </div>
    </div>
  );
}
