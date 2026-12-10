import { StatusPill } from "../components/StatusPill";

interface PlaceholderModuleViewProps {
  title: string;
  phaseLabel: string;
  description: string;
  plannedCapabilities: string[];
}

export function PlaceholderModuleView({
  title,
  phaseLabel,
  description,
  plannedCapabilities,
}: PlaceholderModuleViewProps) {
  return (
    <div className="space-y-6">
      <div className="flex flex-wrap items-center justify-between gap-4">
        <div>
          <h1 className="text-xl font-semibold text-white">{title}</h1>
          <p className="mt-1 text-sm text-zinc-400">{description}</p>
        </div>
        <StatusPill label={`Scheduled: ${phaseLabel}`} tone="violet" />
      </div>

      <div className="rounded-xl border border-zinc-800/80 bg-[#10131d] p-5">
        <div className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
          Phase 1 Shell Notice — No Mock/Fake Backend Metrics
        </div>
        <p className="mt-2 text-sm text-zinc-300">
          This module is wired into the application shell navigation and will be
          backed by validated Rust services in {phaseLabel}. Planned scope:
        </p>
        <ul className="mt-4 grid grid-cols-1 gap-2 sm:grid-cols-2">
          {plannedCapabilities.map((cap) => (
            <li
              key={cap}
              className="rounded-lg border border-zinc-800/70 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-300"
            >
              • {cap}
            </li>
          ))}
        </ul>
      </div>
    </div>
  );
}
