import { invoke } from "@tauri-apps/api/core";
import {
  IPC_COMMANDS,
  type AppBootstrapDto,
  type HostDiagnosticsDto,
  type PhaseRoadmapItemDto,
  type RuntimeOverviewDto,
} from "@shared/contracts/ipc";

export interface ShellSnapshot {
  source: "tauri_ipc" | "browser_preview_fallback";
  bootstrap: AppBootstrapDto;
  diagnostics: HostDiagnosticsDto;
  runtime: RuntimeOverviewDto;
  roadmap: PhaseRoadmapItemDto[];
}

export function isTauriRuntime(): boolean {
  return (
    typeof window !== "undefined" &&
    ("__TAURI_INTERNALS__" in window || "__TAURI__" in window)
  );
}

export async function fetchShellSnapshot(): Promise<ShellSnapshot> {
  if (!isTauriRuntime()) {
    return {
      source: "browser_preview_fallback",
      bootstrap: {
        appName: "FF Launcher",
        appVersion: "0.1.0",
        phase: "Phase 1 — Greenfield Foundation (Browser Preview)",
        accountMode: "guest",
        performanceProfile: "balanced",
        dataDir: "Unavailable in browser preview (requires Tauri host)",
        logsDir: "Unavailable in browser preview (requires Tauri host)",
        runtimeState: "uninitialized",
      },
      diagnostics: {
        osName: "Unavailable outside Tauri host",
        osBuild: "Browser preview",
        cpuArch: "Unknown",
        cpuLogicalCores: typeof navigator !== "undefined" ? navigator.hardwareConcurrency || 0 : 0,
        cpuIdentifier: null,
        totalMemoryMb: null,
        availableMemoryMb: null,
        virtualizationSupport: "unknown_requires_probe",
        notes: [
          "Open via Tauri desktop app to query real Windows host diagnostics from Rust.",
        ],
      },
      runtime: {
        runtimeId: "ff-aosp-x86_64",
        runtimeName: "FF Android Runtime",
        runtimeVersion: "0.1.0-alpha (Phase 1)",
        targetAndroidVersion: "Android 14 (AOSP x86_64 target)",
        targetAbi: "x86_64",
        backendKind: "qemu-whpx (planned Phase 4 PoC)",
        graphicsBackend: "auto",
        lifecycleState: "uninitialized",
        imageInstalled: false,
        summary: "Browser preview fallback active; launch via Tauri host for live Rust state.",
      },
      roadmap: [
        {
          phase: 0,
          name: "Technical Research & Feasibility",
          status: "completed",
          summary: "ADR-001 finalized: QEMU + WHPX + AOSP x86_64 + gfxstream/ANGLE strategy.",
        },
        {
          phase: 1,
          name: "Greenfield Foundation",
          status: "in_progress",
          summary: "Monorepo, Tauri 2 shell, React + TS + Tailwind, Rust core crates.",
        },
      ],
    };
  }

  const [bootstrap, diagnostics, runtime, roadmap] = await Promise.all([
    invoke<AppBootstrapDto>(IPC_COMMANDS.GET_APP_BOOTSTRAP),
    invoke<HostDiagnosticsDto>(IPC_COMMANDS.GET_HOST_DIAGNOSTICS),
    invoke<RuntimeOverviewDto>(IPC_COMMANDS.GET_RUNTIME_OVERVIEW),
    invoke<PhaseRoadmapItemDto[]>(IPC_COMMANDS.GET_ROADMAP_STATUS),
  ]);

  return {
    source: "tauri_ipc",
    bootstrap,
    diagnostics,
    runtime,
    roadmap,
  };
}
