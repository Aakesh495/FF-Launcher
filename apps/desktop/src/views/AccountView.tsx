import { CheckCircle2, Cloud, Lock, Save, UserCheck } from "lucide-react";
import { useState } from "react";
import type { LocalProfileDto } from "@shared/contracts/ipc";
import type { ShellSnapshot } from "../lib/ipc";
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

interface AccountViewProps {
  snapshot: ShellSnapshot;
  onSaveDisplayName: (displayName: string) => Promise<LocalProfileDto>;
}

export function AccountView({ snapshot, onSaveDisplayName }: AccountViewProps) {
  const [displayName, setDisplayName] = useState(snapshot.profile.displayName);
  const [saving, setSaving] = useState(false);
  const [status, setStatus] = useState<string | null>(null);

  const handleSave = async () => {
    setSaving(true);
    setStatus(null);
    try {
      const updated = await onSaveDisplayName(displayName);
      setDisplayName(updated.displayName);
      setStatus("Local guest profile updated.");
    } catch (err) {
      setStatus(err instanceof Error ? err.message : String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Guest Mode & Optional Account"
        subtitle="FF Launcher works completely offline without mandatory registration."
        actions={<StatusPill label="Guest Mode Active" tone="emerald" />}
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
            <UserCheck className="h-4 w-4 text-emerald-400" aria-hidden="true" />
            Active Session: {snapshot.profile.displayName}
          </div>

          <div className="mt-4 flex flex-col gap-2 sm:flex-row">
            <label htmlFor="guest-display-name-input" className="sr-only">
              Local guest display name
            </label>
            <input
              id="guest-display-name-input"
              type="text"
              value={displayName}
              onChange={(e) => setDisplayName(e.target.value)}
              maxLength={40}
              placeholder="Local guest display name"
              className="flex-1 rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-100 placeholder:text-zinc-400 focus:border-cyan-500/50 focus:outline-none"
            />
            <button
              type="button"
              disabled={saving}
              onClick={handleSave}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-2 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25 disabled:opacity-60"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              {saving ? "Saving..." : "Update Name"}
            </button>
          </div>
          {status && (
            <p
              role={status === "Local guest profile updated." ? "status" : "alert"}
              aria-live="polite"
              className="mt-2 text-xs text-cyan-300"
            >
              {status}
            </p>
          )}

          <p className="mt-4 text-xs leading-relaxed text-zinc-400">
            Guest capabilities available offline:
          </p>
          <ul className="mt-3 space-y-2">
            {GUEST_CAPABILITIES.map((cap) => (
              <li
                key={cap}
                className="flex items-center gap-2 rounded-lg border border-zinc-800/70 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-200"
              >
                <CheckCircle2 className="h-3.5 w-3.5 shrink-0 text-emerald-400" aria-hidden="true" />
                {cap}
              </li>
            ))}
          </ul>
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <div className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Cloud className="h-4 w-4 text-violet-400" aria-hidden="true" />
              Optional Cloud Sync
            </div>
            <StatusPill label="Coming Soon" tone="violet" />
          </div>
          <p className="mt-3 text-xs leading-relaxed text-zinc-400">
            Optional cloud synchronization for launcher settings, library
            metadata, and download history is planned for a future release.
          </p>
          <div className="mt-4 flex items-start gap-2.5 rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-3 text-xs text-zinc-300">
            <Lock className="mt-0.5 h-4 w-4 shrink-0 text-cyan-400" aria-hidden="true" />
            <span>
              Security boundary: FF Launcher accounts remain separate from
              individual Android game logins. Game passwords are never stored,
              and launcher tokens use Windows Credential Manager / DPAPI.
            </span>
          </div>
          <button
            type="button"
            disabled
            className="mt-5 cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-4 py-2 text-xs font-medium text-zinc-400"
          >
            Sign In (Not Yet Available)
          </button>
        </Card>
      </div>
    </div>
  );
}
