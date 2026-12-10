import { invoke } from "@tauri-apps/api/core";
import {
  IPC_COMMANDS,
  type ApkInspectionReportDto,
  type AppBootstrapDto,
  type AppSettingsDto,
  type DiagnosticEventDto,
  type HardwareAssessmentDto,
  type HostDiagnosticsDto,
  type LocalProfileDto,
  type PhaseRoadmapItemDto,
  type RuntimeOverviewDto,
  type StoreCatalogueResponseDto,
  type UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";

export interface ShellSnapshot {
  source: "tauri_ipc" | "browser_preview_fallback";
  bootstrap: AppBootstrapDto;
  diagnostics: HostDiagnosticsDto;
  runtime: RuntimeOverviewDto;
  roadmap: PhaseRoadmapItemDto[];
  profile: LocalProfileDto;
  settings: AppSettingsDto;
  diagnosticEvents: DiagnosticEventDto[];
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
        phase: "Phase 3 — Local Core & Guest System (Browser Preview)",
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
        cpuLogicalCores:
          typeof navigator !== "undefined"
            ? navigator.hardwareConcurrency || 0
            : 0,
        cpuIdentifier: null,
        totalMemoryMb: null,
        availableMemoryMb: null,
        virtualizationSupport: "unknown_requires_probe",
        qemuSystem: { found: false, path: null, version: null },
        qemuImg: { found: false, path: null, version: null },
        adb: { found: false, path: null, version: null },
        notes: [
          "Open via Tauri desktop app to query real Windows host diagnostics and SQLite persistence.",
        ],
      },
      runtime: {
        runtimeId: "ff-aosp-x86_64",
        runtimeName: "FF Android Runtime",
        runtimeVersion: "0.1.0-alpha",
        targetAndroidVersion: "Android 14 (AOSP x86_64 target)",
        targetAbi: "x86_64",
        backendKind: "qemu-whpx (planned Phase 4 PoC)",
        graphicsBackend: "auto",
        lifecycleState: "uninitialized",
        imageInstalled: false,
        summary:
          "Browser preview fallback active; launch via Tauri host for live Rust & SQLite state.",
      },
      roadmap: [
        {
          phase: 0,
          name: "Technical Research & Feasibility",
          status: "completed",
          summary:
            "ADR-001 finalized: QEMU + WHPX + AOSP x86_64 + gfxstream/ANGLE strategy.",
        },
        {
          phase: 3,
          name: "Local Core & Guest System",
          status: "completed",
          summary: "SQLite persistence, migrations, offline guest profiles.",
        },
      ],
      profile: {
        id: "guest-default",
        displayName: "Guest Gamer",
        isGuest: true,
        createdAt: "preview",
      },
      settings: {
        profileId: "guest-default",
        activePerformanceProfile: "balanced",
        preferredGraphicsBackend: "auto",
        reduceUiAnimations: false,
        adaptiveMonitoringEnabled: true,
        updatedAt: "preview",
      },
      diagnosticEvents: [],
    };
  }

  const [
    bootstrap,
    diagnostics,
    runtime,
    roadmap,
    profile,
    settings,
    diagnosticEvents,
  ] = await Promise.all([
    invoke<AppBootstrapDto>(IPC_COMMANDS.GET_APP_BOOTSTRAP),
    invoke<HostDiagnosticsDto>(IPC_COMMANDS.GET_HOST_DIAGNOSTICS),
    invoke<RuntimeOverviewDto>(IPC_COMMANDS.GET_RUNTIME_OVERVIEW),
    invoke<PhaseRoadmapItemDto[]>(IPC_COMMANDS.GET_ROADMAP_STATUS),
    invoke<LocalProfileDto>(IPC_COMMANDS.GET_GUEST_PROFILE),
    invoke<AppSettingsDto>(IPC_COMMANDS.GET_APP_SETTINGS),
    invoke<DiagnosticEventDto[]>(IPC_COMMANDS.LIST_DIAGNOSTIC_EVENTS, {
      limit: 10,
    }),
  ]);

  return {
    source: "tauri_ipc",
    bootstrap,
    diagnostics,
    runtime,
    roadmap,
    profile,
    settings,
    diagnosticEvents,
  };
}

export async function saveAppSettings(
  input: UpdateAppSettingsInputDto
): Promise<AppSettingsDto> {
  if (!isTauriRuntime()) {
    return {
      profileId: "guest-default",
      ...input,
      updatedAt: new Date().toISOString(),
    };
  }
  return invoke<AppSettingsDto>(IPC_COMMANDS.UPDATE_APP_SETTINGS, { input });
}

export async function saveGuestDisplayName(
  displayName: string
): Promise<LocalProfileDto> {
  if (!isTauriRuntime()) {
    return {
      id: "guest-default",
      displayName: displayName.trim() || "Guest Gamer",
      isGuest: true,
      createdAt: "preview",
    };
  }
  return invoke<LocalProfileDto>(IPC_COMMANDS.UPDATE_GUEST_DISPLAY_NAME, {
    displayName,
  });
}

export async function fetchStoreCatalogue(
  query?: string,
  category?: string
): Promise<StoreCatalogueResponseDto | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<StoreCatalogueResponseDto>(IPC_COMMANDS.GET_STORE_CATALOGUE, {
    query: query ?? null,
    category: category ?? null,
  });
}

export async function inspectLocalApk(
  apkPath: string
): Promise<ApkInspectionReportDto> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Local APK inspection requires the native Tauri desktop runtime."
    );
  }
  return invoke<ApkInspectionReportDto>(IPC_COMMANDS.INSPECT_APK_FILE, {
    apkPath,
  });
}

export async function fetchHardwareAssessment(): Promise<HardwareAssessmentDto | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<HardwareAssessmentDto>(IPC_COMMANDS.GET_HARDWARE_ASSESSMENT);
}
