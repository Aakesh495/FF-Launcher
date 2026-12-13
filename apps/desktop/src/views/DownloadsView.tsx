import {
  CheckCircle2,
  Download,
  FileArchive,
  Pause,
  Play,
  RefreshCw,
  Search,
  ShieldAlert,
  X,
} from "lucide-react";
import { useCallback, useEffect, useState } from "react";
import type {
  ApkInspectionReportDto,
  DownloadRecordDto,
} from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import {
  cancelDownload,
  inspectLocalApk,
  installDownloadedApk,
  installLocalPackage,
  isTauriRuntime,
  listDownloads,
  pauseDownload,
  resumeDownload,
  subscribeDownloadProgress,
} from "../lib/ipc";

export function DownloadsView() {
  const [apkPath, setApkPath] = useState("");
  const [inspecting, setInspecting] = useState(false);
  const [installingLocal, setInstallingLocal] = useState(false);
  const [confirmLocalInstall, setConfirmLocalInstall] = useState(false);
  const [report, setReport] = useState<ApkInspectionReportDto | null>(null);
  const [localInstallNotice, setLocalInstallNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [downloads, setDownloads] = useState<DownloadRecordDto[]>([]);
  const [queueError, setQueueError] = useState<string | null>(null);
  const [queueNotice, setQueueNotice] = useState<string | null>(null);

  const loadQueue = useCallback(async () => {
    if (!isTauriRuntime()) {
      return;
    }
    try {
      const rows = await listDownloads();
      setDownloads(rows);
    } catch (err) {
      setQueueError(err instanceof Error ? err.message : String(err));
    }
  }, []);

  useEffect(() => {
    void loadQueue();
    let cancelled = false;
    let unlisten: (() => void) | undefined;

    subscribeDownloadProgress((rec) => {
      if (cancelled) {
        return;
      }
      setDownloads((prev) => {
        const idx = prev.findIndex((d) => d.id === rec.id);
        if (idx >= 0) {
          const next = [...prev];
          next[idx] = rec;
          return next;
        }
        return [rec, ...prev];
      });
      if (rec.errorMessage) {
        setQueueError(rec.errorMessage);
      }
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, [loadQueue]);

  const handleInspect = async () => {
    setInspecting(true);
    setConfirmLocalInstall(false);
    setLocalInstallNotice(null);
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

  const handleInstallLocal = async () => {
    if (!report) {
      return;
    }
    setInstallingLocal(true);
    setError(null);
    setLocalInstallNotice(null);
    try {
      const res = await installLocalPackage(report.filePath, true);
      setLocalInstallNotice(
        `Verified & installed ${res.packageName} onto running Android runtime.`
      );
      setConfirmLocalInstall(false);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setInstallingLocal(false);
    }
  };

  const activeCount = downloads.filter(
    (d) => d.status === "downloading" || d.status === "queued"
  ).length;

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Downloads & APK Manager"
        subtitle="Inspect user-imported APKs and manage verified store downloads with pause, resume, retry, and SHA-256 verification."
        actions={<StatusPill label="ff-downloads + APK Active" tone="cyan" />}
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
              <FileArchive className="h-4 w-4 text-violet-400" aria-hidden="true" />
              Inspect &amp; Install Local Package
            </h2>
            <StatusPill label=".apk / .apks / .xapk" tone="cyan" />
          </div>

          <div className="mt-4 flex flex-col gap-2 sm:flex-row">
            <input
              type="text"
              aria-label="Local package path"
              value={apkPath}
              onChange={(e) => setApkPath(e.target.value)}
              placeholder="Enter local path, e.g. D:\Games\bundle.xapk"
              className="flex-1 rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 font-mono text-xs text-zinc-100 placeholder:text-zinc-400 focus:border-cyan-500/50 focus:outline-none"
            />
            <button
              type="button"
              disabled={inspecting || !apkPath.trim()}
              onClick={handleInspect}
              className="inline-flex items-center justify-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3.5 py-2 text-xs font-medium text-cyan-100 transition-colors hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:opacity-50"
            >
              <Search className="h-3.5 w-3.5" aria-hidden="true" />
              {inspecting ? "Inspecting..." : "Inspect Package"}
            </button>
          </div>

          {error && (
            <div
              role="alert"
              className="mt-3 rounded-lg border border-red-500/40 bg-red-950/20 p-3 text-xs text-red-200"
            >
              {error}
            </div>
          )}

          {localInstallNotice && (
            <div
              aria-live="polite"
              className="mt-3 rounded-lg border border-emerald-500/40 bg-emerald-950/20 p-3 text-xs text-emerald-200"
            >
              {localInstallNotice}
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

              <dl className="space-y-1.5 text-zinc-200">
                <div className="flex justify-between">
                  <dt className="text-zinc-400">Version</dt>
                  <dd>
                    {report.versionName ?? "?"} (code {report.versionCode ?? "?"})
                  </dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-400">Min Android SDK</dt>
                  <dd>{report.minSdkVersion ?? "Unspecified"}</dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-400">ABIs</dt>
                  <dd className="font-mono">
                    {report.supportedAbis.length > 0
                      ? report.supportedAbis.join(", ")
                      : "Universal / Java-only"}
                  </dd>
                </div>
                <div className="flex justify-between">
                  <dt className="text-zinc-400">Signatures</dt>
                  <dd>
                    v1: {report.hasV1Signature ? "Yes" : "No"} • v2/v3:{" "}
                    {report.hasV2OrV3SigBlock ? "Yes" : "No"}
                  </dd>
                </div>
                <div>
                  <dt className="text-zinc-400">SHA-256</dt>
                  <dd className="mt-0.5 break-all font-mono text-[11px] text-cyan-300">
                    {report.sha256}
                  </dd>
                </div>
                {report.splitApkNames.length > 0 && (
                  <div className="flex justify-between">
                    <dt className="text-zinc-400">Split APKs</dt>
                    <dd className="font-mono text-zinc-200">
                      {report.splitApkNames.length} entries
                    </dd>
                  </div>
                )}
                {report.obbExpansions.length > 0 && (
                  <div className="flex justify-between">
                    <dt className="text-zinc-400">OBB Expansions</dt>
                    <dd className="font-mono text-zinc-200">
                      {report.obbExpansions.length} payload(s)
                    </dd>
                  </div>
                )}
              </dl>

              <div className="flex flex-wrap gap-1.5">
                <StatusPill label={`Format: ${report.format}`} tone="neutral" />
                {report.arm64Supported && (
                  <StatusPill label="ARM64 Present" tone="cyan" />
                )}
                {report.x8664Supported && (
                  <StatusPill label="x86_64 Native" tone="emerald" />
                )}
                {report.hasGmsDependencyHint && (
                  <StatusPill label="GMS Dependency Detected" tone="amber" />
                )}
                {report.requiresArmTranslation && (
                  <StatusPill label="ARM Translation Required" tone="red" />
                )}
              </div>

              {report.compatibilityExplanation && (
                <div
                  role={
                    report.compatibility === "incompatible_architecture" ||
                    report.compatibility === "unsupported_android_version" ||
                    report.compatibility === "invalid_package"
                      ? "alert"
                      : "note"
                  }
                  className="rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2.5 text-[11px] leading-relaxed text-zinc-200"
                >
                  <div>{report.compatibilityExplanation}</div>
                  {report.recommendedRuntimeId && (
                    <div className="mt-1 font-mono text-cyan-300">
                      Recommended Runtime Profile: {report.recommendedRuntimeId}
                    </div>
                  )}
                </div>
              )}

              <div className="space-y-1 border-t border-zinc-800 pt-2 text-[11px] text-amber-200/90">
                {report.securityWarnings.map((w) => (
                  <div key={w} className="flex items-start gap-1.5">
                    <ShieldAlert className="mt-0.5 h-3 w-3 shrink-0" aria-hidden="true" />
                    <span>{w}</span>
                  </div>
                ))}
              </div>

              {(report.compatibility === "compatible" ||
                report.compatibility === "compatible_with_limitations") && (
                <div className="border-t border-zinc-800 pt-3">
                  {confirmLocalInstall ? (
                    <div className="space-y-2 rounded-lg border border-cyan-500/40 bg-[#10131d] p-3 text-xs text-zinc-200">
                      <p>
                        Confirm installing{" "}
                        <span className="font-mono text-white">
                          {report.packageName}
                        </span>{" "}
                        to your running Android runtime? Never install untrusted
                        APKs.
                      </p>
                      <div className="flex gap-2">
                        <button
                          type="button"
                          disabled={installingLocal}
                          onClick={handleInstallLocal}
                          className="flex-1 rounded-lg border border-emerald-500/40 bg-emerald-500/20 py-1.5 font-semibold text-emerald-100 hover:bg-emerald-500/30 disabled:opacity-50"
                        >
                          {installingLocal
                            ? "Installing..."
                            : "Confirm Install to Runtime"}
                        </button>
                        <button
                          type="button"
                          onClick={() => setConfirmLocalInstall(false)}
                          className="rounded-lg border border-zinc-700 bg-zinc-900 px-3 py-1.5 text-zinc-300"
                        >
                          Cancel
                        </button>
                      </div>
                    </div>
                  ) : (
                    <button
                      type="button"
                      onClick={() => setConfirmLocalInstall(true)}
                      className="inline-flex w-full items-center justify-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 py-2 font-semibold text-emerald-100 hover:bg-emerald-500/30"
                    >
                      <Play className="h-3.5 w-3.5" aria-hidden="true" />
                      Install Verified Package to Runtime
                    </button>
                  )}
                </div>
              )}
            </div>
          )}
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Download className="h-4 w-4 text-cyan-400" aria-hidden="true" />
              Download Queue (SQLite Persisted)
            </h2>
            <StatusPill
              label={`${activeCount} Active • ${downloads.length} Total`}
              tone={activeCount > 0 ? "cyan" : "neutral"}
            />
          </div>

          {queueError && (
            <div
              role="alert"
              className="mt-3 rounded-lg border border-red-500/40 bg-red-950/20 p-3 text-xs text-red-200"
            >
              {queueError}
            </div>
          )}
          {queueNotice && (
            <div
              aria-live="polite"
              className="mt-3 rounded-lg border border-emerald-500/40 bg-emerald-950/20 p-3 text-xs text-emerald-200"
            >
              {queueNotice}
            </div>
          )}

          {downloads.length === 0 ? (
            <div className="mt-6 rounded-xl border border-dashed border-zinc-800 bg-[#0b0d14] p-8 text-center">
              <p className="text-xs leading-relaxed text-zinc-400">
                No downloads recorded yet. Start any authorized download from FF
                Store to stream with partial-file Range resume and SHA-256 verification.
              </p>
            </div>
          ) : (
            <div className="mt-4 space-y-3">
              {downloads.map((dl) => {
                const pct =
                  dl.totalBytes && dl.totalBytes > 0
                    ? Math.min(
                        100,
                        Math.round((dl.downloadedBytes / dl.totalBytes) * 100)
                      )
                    : dl.status === "completed"
                      ? 100
                      : 0;
                return (
                  <div
                    key={dl.id}
                    className="space-y-2 rounded-xl border border-zinc-800 bg-[#0b0d14] p-3.5 text-xs"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div>
                        <div className="font-semibold text-zinc-100">
                          {dl.title ?? dl.id}
                        </div>
                        <div className="font-mono text-[11px] text-zinc-400">
                          {(dl.downloadedBytes / (1024 * 1024)).toFixed(2)} MB
                          {dl.totalBytes
                            ? ` / ${(dl.totalBytes / (1024 * 1024)).toFixed(2)} MB`
                            : ""}
                        </div>
                      </div>
                      <StatusPill
                        label={dl.status}
                        tone={
                          dl.status === "completed"
                            ? "emerald"
                            : dl.status === "downloading"
                              ? "cyan"
                              : dl.status === "failed"
                                ? "red"
                                : "amber"
                        }
                      />
                    </div>

                    <div
                      role="progressbar"
                      aria-label={`${dl.title ?? dl.id} download progress`}
                      aria-valuemin={0}
                      aria-valuemax={100}
                      aria-valuenow={pct}
                      className="h-2 w-full overflow-hidden rounded-full bg-zinc-800"
                    >
                      <div
                        className="h-full rounded-full bg-gradient-to-r from-violet-500 to-cyan-400"
                        style={{ width: `${pct}%` }}
                      />
                    </div>

                    <div className="flex flex-wrap items-center justify-between gap-2">
                      {dl.sha256 ? (
                        <span className="inline-flex items-center gap-1 text-[11px] text-zinc-300">
                          <CheckCircle2
                            className="h-3 w-3 text-emerald-400"
                            aria-hidden="true"
                          />
                          SHA-256 Expected
                        </span>
                      ) : (
                        <span className="text-[11px] text-zinc-400">
                          No SHA-256 provided
                        </span>
                      )}

                      <div className="flex flex-wrap gap-1.5">
                        {dl.status === "downloading" && (
                          <button
                            type="button"
                            onClick={() => void pauseDownload(dl.id).then(loadQueue)}
                            className="inline-flex items-center gap-1 rounded border border-amber-500/40 bg-amber-500/15 px-2.5 py-1 text-amber-100"
                          >
                            <Pause className="h-3 w-3" aria-hidden="true" />
                            Pause
                          </button>
                        )}
                        {(dl.status === "paused" ||
                          dl.status === "failed" ||
                          dl.status === "cancelled") && (
                          <button
                            type="button"
                            onClick={() => void resumeDownload(dl.id).then(loadQueue)}
                            className="inline-flex items-center gap-1 rounded border border-cyan-500/40 bg-cyan-500/15 px-2.5 py-1 text-cyan-100"
                          >
                            <RefreshCw className="h-3 w-3" aria-hidden="true" />
                            {dl.status === "paused" ? "Resume" : "Retry"}
                          </button>
                        )}
                        {(dl.status === "downloading" ||
                          dl.status === "paused" ||
                          dl.status === "queued") && (
                          <button
                            type="button"
                            onClick={() => void cancelDownload(dl.id).then(loadQueue)}
                            className="inline-flex items-center gap-1 rounded border border-red-500/40 bg-red-500/15 px-2.5 py-1 text-red-100"
                          >
                            <X className="h-3 w-3" aria-hidden="true" />
                            Cancel
                          </button>
                        )}
                        {dl.status === "completed" && (
                          <button
                            type="button"
                            onClick={() =>
                              void installDownloadedApk(dl.id, true)
                                .then((res) =>
                                  setQueueNotice(
                                    `Installed verified package ${res.packageName} onto runtime.`
                                  )
                                )
                                .catch((e) =>
                                  setQueueError(
                                    e instanceof Error ? e.message : String(e)
                                  )
                                )
                            }
                            className="inline-flex items-center gap-1 rounded border border-emerald-500/40 bg-emerald-500/20 px-2.5 py-1 font-medium text-emerald-100"
                          >
                            <Play className="h-3 w-3" aria-hidden="true" />
                            Install to Runtime
                          </button>
                        )}
                      </div>
                    </div>
                  </div>
                );
              })}
            </div>
          )}
        </Card>
      </div>
    </div>
  );
}
