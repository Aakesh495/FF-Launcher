import {
  AlertTriangle,
  Cpu,
  Maximize2,
  Minimize2,
  Monitor,
  Play,
  RefreshCw,
  RotateCcw,
  Square,
  Terminal,
} from "lucide-react";
import { useState } from "react";
import type {
  RuntimeBootStage,
  RuntimeLifecycleState,
  RuntimeSessionStatusDto,
} from "@shared/contracts/ipc";
import { Card } from "./Panel";
import { StatusPill } from "./StatusPill";
import {
  openAndroidDisplay,
  recoverRuntime,
  restartRuntime,
  setAndroidFullscreen,
  startRuntime,
  stopRuntime,
} from "../lib/ipc";

const BOOT_PIPELINE_STEPS: Array<{ stage: RuntimeBootStage; label: string }> = [
  { stage: "validating_prerequisites", label: "Validate Prerequisites" },
  { stage: "starting_qemu", label: "Start QEMU WHPX" },
  { stage: "connecting_qmp", label: "Connect QMP" },
  { stage: "waiting_android_boot", label: "Android Boot" },
  { stage: "connecting_adb", label: "Connect ADB" },
  { stage: "verifying_device_state", label: "Verify Device & GPU" },
  { stage: "opening_display", label: "Open Display" },
];

export function toneForLifecycle(
  state: RuntimeLifecycleState
): "emerald" | "cyan" | "amber" | "red" | "neutral" {
  switch (state) {
    case "running":
      return "emerald";
    case "starting":
    case "stopping":
      return "cyan";
    case "error":
      return "red";
    case "uninitialized":
      return "amber";
    default:
      return "neutral";
  }
}

interface RuntimeControlCenterProps {
  session: RuntimeSessionStatusDto;
  isTauri: boolean;
  onSessionUpdate: (next: RuntimeSessionStatusDto) => void;
}

export function RuntimeControlCenter({
  session,
  isTauri,
  onSessionUpdate,
}: RuntimeControlCenterProps) {
  const [actionError, setActionError] = useState<string | null>(null);
  const [pendingAction, setPendingAction] = useState<string | null>(null);

  const isRunning = session.lifecycleState === "running";
  const isBusy =
    session.lifecycleState === "starting" ||
    session.lifecycleState === "stopping" ||
    pendingAction !== null;

  const invokeAction = async (
    name: string,
    fn: () => Promise<RuntimeSessionStatusDto>
  ) => {
    setActionError(null);
    setPendingAction(name);
    try {
      const next = await fn();
      onSessionUpdate(next);
    } catch (err) {
      setActionError(err instanceof Error ? err.message : String(err));
    } finally {
      setPendingAction(null);
    }
  };

  const activeStepIndex = BOOT_PIPELINE_STEPS.findIndex(
    (s) => s.stage === session.bootStage
  );

  return (
    <Card className="border-violet-500/25 bg-gradient-to-br from-[#131726] via-[#0e111b] to-[#0b0d14]">
      <div className="flex flex-wrap items-start justify-between gap-4">
        <div className="space-y-1.5">
          <div className="flex flex-wrap items-center gap-2">
            <h2 className="text-base font-semibold text-white sm:text-lg">
              FF Android Runtime Control
            </h2>
            <StatusPill
              label={`State: ${session.lifecycleState}`}
              tone={toneForLifecycle(session.lifecycleState)}
            />
            <StatusPill
              label={`ADB: ${session.adbState}`}
              tone={
                session.adbState === "device"
                  ? "emerald"
                  : session.adbState === "connecting"
                    ? "cyan"
                    : "neutral"
              }
            />
            {session.whpxActive && (
              <StatusPill label="WHPX Active" tone="cyan" />
            )}
          </div>
          <p className="text-xs text-zinc-300" aria-live="polite">
            {session.statusMessage}
          </p>
        </div>

        <div className="flex flex-wrap items-center gap-2.5">
          <button
            type="button"
            disabled={!isTauri || isBusy || isRunning}
            onClick={() => invokeAction("start", () => startRuntime(false))}
            aria-label="Start Android runtime"
            className="inline-flex items-center gap-2 rounded-xl border border-emerald-400/50 bg-emerald-500/20 px-6 py-3 text-sm font-semibold tracking-wide text-emerald-100 shadow-sm transition-colors hover:bg-emerald-500/30 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <Play className="h-4 w-4 fill-current" aria-hidden="true" />
            START
          </button>

          <button
            type="button"
            disabled={!isTauri || (!isRunning && session.lifecycleState !== "starting")}
            onClick={() => invokeAction("stop", () => stopRuntime())}
            aria-label="Stop Android runtime"
            className="inline-flex items-center gap-2 rounded-xl border border-zinc-700 bg-zinc-900 px-4 py-3 text-xs font-semibold text-zinc-100 transition-colors hover:border-red-500/50 hover:bg-red-950/30 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <Square className="h-3.5 w-3.5" aria-hidden="true" />
            STOP
          </button>

          <button
            type="button"
            disabled={!isTauri || isBusy || !isRunning}
            onClick={() => invokeAction("restart", () => restartRuntime(false))}
            aria-label="Restart Android runtime"
            className="inline-flex items-center gap-2 rounded-xl border border-cyan-500/40 bg-cyan-500/15 px-4 py-3 text-xs font-semibold text-cyan-100 transition-colors hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <RefreshCw className="h-3.5 w-3.5" aria-hidden="true" />
            RESTART
          </button>

          <button
            type="button"
            disabled={!isTauri || !isRunning}
            onClick={() => invokeAction("display", () => openAndroidDisplay())}
            aria-label="Open Android display window"
            className="inline-flex items-center gap-2 rounded-xl border border-violet-500/40 bg-violet-500/15 px-3.5 py-3 text-xs font-medium text-violet-100 transition-colors hover:bg-violet-500/25 disabled:cursor-not-allowed disabled:opacity-45"
          >
            <Monitor className="h-3.5 w-3.5" aria-hidden="true" />
            Open Display
          </button>

          <button
            type="button"
            disabled={!isTauri || !isRunning}
            aria-pressed={session.displayFullscreen}
            onClick={() =>
              invokeAction("fullscreen", () =>
                setAndroidFullscreen(!session.displayFullscreen)
              )
            }
            aria-label={
              session.displayFullscreen
                ? "Exit Android display fullscreen"
                : "Enter Android display fullscreen"
            }
            className="inline-flex items-center gap-2 rounded-xl border border-zinc-700 bg-zinc-900 px-3.5 py-3 text-xs font-medium text-zinc-200 transition-colors hover:border-cyan-500/40 hover:text-white disabled:cursor-not-allowed disabled:opacity-45"
          >
            {session.displayFullscreen ? (
              <>
                <Minimize2 className="h-3.5 w-3.5" aria-hidden="true" />
                Exit Fullscreen
              </>
            ) : (
              <>
                <Maximize2 className="h-3.5 w-3.5" aria-hidden="true" />
                Fullscreen
              </>
            )}
          </button>
        </div>
      </div>

      {/* Boot Progress Bar + 7-Stage Pipeline */}
      <div className="mt-5 space-y-2.5">
        <div className="flex items-center justify-between text-xs text-zinc-300">
          <span>Boot Progress</span>
          <span className="font-mono text-cyan-300">{session.bootProgress}%</span>
        </div>
        <div
          role="progressbar"
          aria-label="Android runtime boot progress"
          aria-valuemin={0}
          aria-valuemax={100}
          aria-valuenow={session.bootProgress}
          aria-valuetext={`${session.bootProgress}% — ${session.statusMessage}`}
          className="h-2.5 w-full overflow-hidden rounded-full bg-zinc-800"
        >
          <div
            className="h-full rounded-full bg-gradient-to-r from-violet-500 via-cyan-400 to-emerald-400 transition-all duration-300"
            style={{ width: `${session.bootProgress}%` }}
          />
        </div>
        <div className="grid grid-cols-2 gap-1.5 pt-1 sm:grid-cols-4 lg:grid-cols-7">
          {BOOT_PIPELINE_STEPS.map((step, idx) => {
            const done =
              session.bootStage === "ready" ||
              (activeStepIndex >= 0 && idx < activeStepIndex);
            const active = activeStepIndex === idx;
            return (
              <div
                key={step.stage}
                className={`rounded-md border px-2 py-1.5 text-[11px] font-medium ${
                  done
                    ? "border-emerald-500/40 bg-emerald-500/10 text-emerald-200"
                    : active
                      ? "border-cyan-500/50 bg-cyan-500/15 text-cyan-100"
                      : "border-zinc-800 bg-[#0b0d14] text-zinc-400"
                }`}
              >
                {idx + 1}. {step.label}
              </div>
            );
          })}
        </div>
      </div>

      {/* Error Recovery Banner */}
      {(session.lifecycleState === "error" || session.lastError || actionError) && (
        <div
          role="alert"
          className="mt-4 flex flex-wrap items-center justify-between gap-3 rounded-xl border border-red-500/40 bg-red-950/30 p-3.5 text-xs text-red-100"
        >
          <div className="flex items-start gap-2">
            <AlertTriangle className="mt-0.5 h-4 w-4 shrink-0 text-red-300" aria-hidden="true" />
            <div>
              <div className="font-semibold">Runtime Attention Required</div>
              <div className="mt-0.5 text-red-200">
                {actionError ?? session.lastError ?? session.statusMessage}
              </div>
            </div>
          </div>
          <button
            type="button"
            disabled={!isTauri || pendingAction === "recover"}
            onClick={() => invokeAction("recover", () => recoverRuntime())}
            className="inline-flex items-center gap-1.5 rounded-lg border border-red-400/50 bg-red-500/20 px-3 py-1.5 text-xs font-semibold text-white hover:bg-red-500/35 disabled:opacity-50"
          >
            <RotateCcw className="h-3.5 w-3.5" aria-hidden="true" />
            Recover Runtime
          </button>
        </div>
      )}

      {/* Session & Hardware Telemetry */}
      <dl className="mt-4 grid grid-cols-2 gap-2.5 border-t border-zinc-800/80 pt-4 text-xs sm:grid-cols-3 lg:grid-cols-6">
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="flex items-center gap-1 text-zinc-400">
            <Terminal className="h-3 w-3" aria-hidden="true" /> ADB Serial
          </dt>
          <dd className="mt-1 truncate font-mono text-zinc-100">
            {session.adbSerial ?? "Not attached"}
          </dd>
        </div>
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="text-zinc-400">QMP / Host PID</dt>
          <dd className="mt-1 truncate font-mono text-zinc-100">
            {session.qmpStatus ?? "offline"} • {session.hostPid ?? "—"}
          </dd>
        </div>
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="text-zinc-400">Android ABI / Zygote</dt>
          <dd className="mt-1 truncate font-mono text-zinc-100">
            {session.androidAbi ?? "x86_64"} • {session.zygoteMode ?? "zygote64"}
          </dd>
        </div>
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="flex items-center gap-1 text-zinc-400">
            <Cpu className="h-3 w-3" aria-hidden="true" /> Allocation
          </dt>
          <dd className="mt-1 truncate font-mono text-zinc-100">
            {session.vcpuCount ? `${session.vcpuCount} vCPU • ${session.memoryMb} MB` : "Host-clamped"}
          </dd>
        </div>
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="text-zinc-400">Boot Timing</dt>
          <dd className="mt-1 truncate font-mono text-zinc-100">
            {session.bootDurationMs !== null
              ? `${(session.bootDurationMs / 1000).toFixed(2)} s`
              : "—"}
          </dd>
        </div>
        <div className="rounded-lg border border-zinc-800/80 bg-[#0b0d14] p-2.5">
          <dt className="text-zinc-400">Active GPU Renderer</dt>
          <dd
            className="mt-1 truncate font-mono text-cyan-200"
            title={session.rendererBackend ?? "Pending boot verification"}
          >
            {session.rendererBackend ?? "Pending boot"}
          </dd>
        </div>
      </dl>
    </Card>
  );
}
