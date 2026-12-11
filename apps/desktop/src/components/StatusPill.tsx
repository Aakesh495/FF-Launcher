import { AlertTriangle, CheckCircle2, Circle, Loader2, XCircle } from "lucide-react";

interface StatusPillProps {
  label: string;
  tone?: "neutral" | "violet" | "cyan" | "emerald" | "amber" | "red";
}

const TONE_CLASSES: Record<NonNullable<StatusPillProps["tone"]>, string> = {
  neutral: "border-zinc-700/80 bg-zinc-900/90 text-zinc-200",
  violet: "border-violet-500/40 bg-violet-500/10 text-violet-200",
  cyan: "border-cyan-500/40 bg-cyan-500/10 text-cyan-200",
  emerald: "border-emerald-500/40 bg-emerald-500/10 text-emerald-200",
  amber: "border-amber-500/40 bg-amber-500/10 text-amber-200",
  red: "border-red-500/40 bg-red-500/15 text-red-200",
};

function ToneIcon({ tone }: { tone: NonNullable<StatusPillProps["tone"]> }) {
  switch (tone) {
    case "emerald":
      return <CheckCircle2 className="h-3 w-3 shrink-0" aria-hidden="true" />;
    case "cyan":
      return <Loader2 className="h-3 w-3 shrink-0" aria-hidden="true" />;
    case "amber":
      return <AlertTriangle className="h-3 w-3 shrink-0" aria-hidden="true" />;
    case "red":
      return <XCircle className="h-3 w-3 shrink-0" aria-hidden="true" />;
    default:
      return <Circle className="h-2.5 w-2.5 shrink-0 fill-current opacity-80" aria-hidden="true" />;
  }
}

export function StatusPill({ label, tone = "neutral" }: StatusPillProps) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium tracking-wide ${TONE_CLASSES[tone]}`}
    >
      <ToneIcon tone={tone} />
      <span>{label}</span>
    </span>
  );
}
