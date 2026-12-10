import { Download, FileArchive, Search, ShieldAlert } from "lucide-react";
import { useState } from "react";
import type { ApkInspectionReportDto } from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import { inspectLocalApk } from "../lib/ipc";

export function DownloadsView() {
  const [apkPath, setApkPath] = useState("");
  const [inspecting, setInspecting] = useState(false);
  const [report, setReport] = useState<ApkInspectionReportDto | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleInspect = async () => {
    setInspecting(true);
    setError(null);
    try {
      const result = await inspectLocalApk(apkPath);
      setReport(result);
    } catch (err) {
      setReport(null);
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setInspecting(false);
    }
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Downloads & APK Manager"
        subtitle="Inspect user-imported APKs (manifest, ABIs, signatures, SHA-256) and manage package downloads."
        actions={<StatusPill label="ff-apk-manager Active" tone="cyan" />}
      />

      <PreviewNoticeBanner
        title="Security Policy Enforced"
        detail="SHA-256 checksums verify file integrity only and never prove an APK is safe. FF Launcher never silently installs an APK without explicit user confirmation."
        tone="warning"
      />

      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <FileArchive className="h-4 w-4 text-violet-400" />
              Inspect Local APK File
            </h2>
            <StatusPill label="Standard .apk" tone="neutral" />
          </div>

          <div className="mt-4 flex flex-col gap-2 sm:flex-row">
            <input
              type="text"
              value={apkPath}
              onChange={(e) => setApkPath(e.target.value)}
              placeholder="Enter local path, e.g. D:\Games\sample.apk"
              className="flex-1 rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 font-mono text-xs text-zinc-100 placeholder:text-zinc-500 focus:border-cyan-500/50 focus:outline-none"
            />
            <button
              type="button"
              disabled={inspecting || !apkPath.trim()}
              onClick={handleInspect}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-2 text-xs font-medium text-cyan-200 transition-colors hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:opacity-50"
            >
              <Search className="h-3.5 w-3.5" />
              {inspecting ? "Inspecting..." : "Inspect APK"}
            </button>
          </div>

          {error && (
            <div className="mt-3 rounded-lg border border-red-500/40 bg-red-950/20 p-3 text-xs text-red-200">
              {error}
            </div>
          )}

          {report && (
            <div className="mt-4 space-y-3 rounded-xl border border-zinc-800 bg-[#0b0d14] p-4 text-xs">
              <div className="flex flex-wrap items-center justify-between gap-2">
                <span className="font-mono font-semibold text-white">
                  {report.packageName ?? "Unknown package"}
                </span>
                <StatusPill
                  label={report.compatibility}
                  tone={
                    report.compatibility === "compatible" ? "emerald" : "amber"
                  }
                />
              </div>

              <dl className="space-y-1.5 text-zinc-300">
                <div className="flex justify-between">
                  <dt className="text-zinc-500">Version</dt>
                  <dd>
                    {report.versionName ?? "?"} (code {report.versionCode ?? "?"})
                  </dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-500">Min Android SDK</dt>
                  <dd>{report.minSdkVersion ?? "Unspecified"}</dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-500">ABIs</dt>
                  <dd className="font-mono">
                    {report.supportedAbis.length > 0
                      ? report.supportedAbis.join(", ")
                      : "Universal / Java-only"}
                  </dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-500">Signatures</dt>
                  <dd>
                    v1: {report.hasV1Signature ? "Yes" : "No"} • v2/v3:{" "}
                    {report.hasV2OrV3SigBlock ? "Yes" : "No"}
                  </dd>
                </div>
                <div>
                  <dt className="text-zinc-500">SHA-256</dt>
                  <dd className="mt-0.5 break-all font-mono text-[11px] text-cyan-300">
                    {report.sha256}
                  </dd>
                </div>
              </dl>

              <div className="space-y-1 border-t border-zinc-800 pt-2 text-[11px] text-amber-200/90">
                {report.securityWarnings.map((w) => (
                  <div key={w} className="flex items-start gap-1.5">
                    <ShieldAlert className="mt-0.5 h-3 w-3 shrink-0" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>
            </div>
          )}
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Download className="h-4 w-4 text-cyan-400" />
              Active Download Queue
            </h2>
            <StatusPill label="Idle (0 active)" tone="neutral" />
          </div>
          <div className="mt-6 rounded-xl border border-dashed border-zinc-800 bg-[#0b0d14] p-8 text-center">
            <p className="text-xs leading-relaxed text-zinc-400">
              No active downloads. `ff-downloads` supports resumable HTTPS
              streaming (`.part` Range headers), pause/cancel tokens, and
              mandatory SHA-256 verification when invoked by authorized store
              downloads.
            </p>
          </div>
        </Card>
      </div>
    </div>
  );
}
