import { AlertTriangle, CheckCircle2, Info, ShieldAlert } from "lucide-react";
import type { PreviewCatalogGame } from "../data/previewCatalog";

interface PreviewNoticeBannerProps {
  title: string;
  detail: string;
  tone?: "info" | "warning";
}

export function PreviewNoticeBanner({
  title,
  detail,
  tone = "info",
}: PreviewNoticeBannerProps) {
  const isWarn = tone === "warning";
  return (
    <div
      className={`flex items-start gap-3 rounded-xl border p-3.5 text-xs ${
        isWarn
          ? "border-amber-500/35 bg-amber-500/10 text-amber-200"
          : "border-violet-500/35 bg-violet-500/10 text-violet-200"
      }`}
    >
      {isWarn ? (
        <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-amber-300" aria-hidden="true" />
      ) : (
        <Info className="mt-0.5 h-4 w-4 shrink-0 text-violet-300" />
      )}
      <div>
        <div className="font-semibold">{title}</div>
        <p className="mt-0.5 leading-relaxed opacity-90">{detail}</p>
      </div>
    </div>
  );
}

export function CompatibilityBadge({
  status,
}: {
  status: PreviewCatalogGame["compatibilityStatus"];
}) {
  if (status === "x86_64_ready") {
    return (
      <span className="inline-flex items-center gap-1 rounded-full border border-emerald-500/40 bg-emerald-500/10 px-2 py-0.5 text-[11px] font-medium text-emerald-300">
        <CheckCircle2 className="h-3 w-3" />
        x86_64 PoC Target
      </span>
    );
  }
  return (
    <span className="inline-flex items-center gap-1 rounded-full border border-amber-500/40 bg-amber-500/10 px-2 py-0.5 text-[11px] font-medium text-amber-300">
      <ShieldAlert className="h-3 w-3" />
      Unverified (Phase 8 Gate)
    </span>
  );
}
