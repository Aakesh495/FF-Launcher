import { CheckSquare, Download, FileArchive, ShieldAlert } from "lucide-react";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";

const APK_PIPELINE_STEPS = [
  {
    step: "1. File Selection & Format Validation",
    detail: "Verify local .apk archive integrity and canonicalized path safety.",
  },
  {
    step: "2. Manifest & ABI Inspection",
    detail: "Extract package ID, versionCode/Name, minSdkVersion, permissions, and native ABIs.",
  },
  {
    step: "3. SHA-256 Integrity Check",
    detail: "Compute SHA-256 digest (integrity verification only—does not prove malware safety).",
  },
  {
    step: "4. Explicit User Confirmation",
    detail: "Never silently install an APK. Display security warnings and require approval.",
  },
  {
    step: "5. Android Package Install",
    detail: "Install via supported Android package manager into the active FF Runtime instance.",
  },
];

export function DownloadsView() {
  return (
    <div className="space-y-6">
      <SectionHeader
        title="Downloads & APK Manager"
        subtitle="Track store downloads and safely inspect user-imported APKs before installation."
        actions={<StatusPill label="Phase 7 Implementation" tone="violet" />}
      />

      <PreviewNoticeBanner
        title="Security Policy Enforced"
        detail="SHA-256 checksums verify integrity only and never prove an APK is safe. Split APKs (.apks / .xapk) architecture is planned alongside standard .apk support in Phase 7."
        tone="warning"
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Download className="h-4 w-4 text-cyan-400" />
              Active Download Queue
            </h2>
            <StatusPill label="Idle (0 active)" tone="neutral" />
          </div>
          <div className="mt-6 rounded-xl border border-dashed border-zinc-800 bg-[#0b0d14] p-8 text-center">
            <p className="text-xs text-zinc-400">
              No downloads in queue. Pause, resume, retry, and download history
              persistence will be implemented in Phase 7 (`ff-downloads`).
            </p>
          </div>
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <FileArchive className="h-4 w-4 text-violet-400" />
              User-Imported APK Pipeline
            </h2>
            <button
              type="button"
              disabled
              className="cursor-not-allowed rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-xs font-medium text-zinc-500"
            >
              Select APK (Phase 7)
            </button>
          </div>

          <div className="mt-4 space-y-2.5">
            {APK_PIPELINE_STEPS.map((item) => (
              <div
                key={item.step}
                className="flex items-start gap-2.5 rounded-lg border border-zinc-800/70 bg-[#0b0d14] p-3 text-xs"
              >
                <CheckSquare className="mt-0.5 h-3.5 w-3.5 shrink-0 text-cyan-400" />
                <div>
                  <div className="font-semibold text-zinc-200">{item.step}</div>
                  <div className="mt-0.5 text-zinc-400">{item.detail}</div>
                </div>
              </div>
            ))}
          </div>

          <div className="mt-4 flex items-center gap-2 text-[11px] text-amber-300/90">
            <ShieldAlert className="h-3.5 w-3.5 shrink-0" />
            <span>
              Architecture-incompatible ARM-only APKs are flagged honestly
              without silent failure.
            </span>
          </div>
        </Card>
      </div>
    </div>
  );
}
