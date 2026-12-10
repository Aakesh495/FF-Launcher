import type { ReactNode } from "react";

interface CardProps {
  children: ReactNode;
  className?: string;
}

export function Card({ children, className = "" }: CardProps) {
  return (
    <div
      className={`rounded-xl border border-zinc-800/80 bg-[#10131d]/95 p-5 shadow-[0_8px_30px_rgba(0,0,0,0.28)] transition-colors duration-150 ${className}`}
    >
      {children}
    </div>
  );
}

interface SectionHeaderProps {
  title: string;
  subtitle: string;
  actions?: ReactNode;
}

export function SectionHeader({ title, subtitle, actions }: SectionHeaderProps) {
  return (
    <div className="flex flex-wrap items-start justify-between gap-4">
      <div>
        <h1 className="text-xl font-semibold tracking-tight text-white sm:text-2xl">
          {title}
        </h1>
        <p className="mt-1 max-w-2xl text-sm text-zinc-400">{subtitle}</p>
      </div>
      {actions && <div className="flex flex-wrap items-center gap-2">{actions}</div>}
    </div>
  );
}

interface StatTileProps {
  icon: ReactNode;
  label: string;
  value: string;
  hint: string;
  accent?: "cyan" | "violet" | "emerald";
}

const ACCENT_RING: Record<NonNullable<StatTileProps["accent"]>, string> = {
  cyan: "border-cyan-500/20 hover:border-cyan-500/40",
  violet: "border-violet-500/20 hover:border-violet-500/40",
  emerald: "border-emerald-500/20 hover:border-emerald-500/40",
};

export function StatTile({
  icon,
  label,
  value,
  hint,
  accent = "cyan",
}: StatTileProps) {
  return (
    <div
      className={`rounded-xl border bg-[#10131d] p-4 transition-colors duration-150 ${ACCENT_RING[accent]}`}
    >
      <div className="flex items-center gap-2 text-xs font-medium uppercase tracking-wider text-zinc-400">
        {icon}
        <span>{label}</span>
      </div>
      <div className="mt-2.5 text-lg font-semibold tracking-tight text-zinc-100">
        {value}
      </div>
      <p className="mt-1 truncate text-xs text-zinc-400">{hint}</p>
    </div>
  );
}
