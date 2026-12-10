interface StatusPillProps {
  label: string;
  tone?: "neutral" | "violet" | "cyan" | "emerald" | "amber";
}

const TONE_CLASSES: Record<NonNullable<StatusPillProps["tone"]>, string> = {
  neutral: "border-zinc-700/80 bg-zinc-900/90 text-zinc-300",
  violet: "border-violet-500/40 bg-violet-500/10 text-violet-300",
  cyan: "border-cyan-500/40 bg-cyan-500/10 text-cyan-300",
  emerald: "border-emerald-500/40 bg-emerald-500/10 text-emerald-300",
  amber: "border-amber-500/40 bg-amber-500/10 text-amber-300",
};

export function StatusPill({ label, tone = "neutral" }: StatusPillProps) {
  return (
    <span
      className={`inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium tracking-wide ${TONE_CLASSES[tone]}`}
    >
      {label}
    </span>
  );
}
