import { invoke } from "@tauri-apps/api/core";
import { listen, type UnlistenFn } from "@tauri-apps/api/event";
import {
  DOWNLOAD_PROGRESS_EVENT,
  IPC_COMMANDS,
  RUNTIME_STATUS_EVENT,
  type ApkInspectionReportDto,
  type AppBootstrapDto,
  type AppSettingsDto,
  type ControlProfileDto,
  type DiagnosticEventDto,
  type DownloadRecordDto,
  type GameLaunchResultDto,
  type HardwareAssessmentDto,
  type HostDiagnosticsDto,
  type InputDispatchResultDto,
  type LiveTelemetrySnapshotDto,
  type LocalProfileDto,
  type MonitoringMode,
  type MyGamesSnapshotDto,
  type PhaseRoadmapItemDto,
  type RuntimeOverviewDto,
  type RuntimeProfileDescriptorDto,
  type RuntimeSessionStatusDto,
  type StoreCatalogueResponseDto,
  type StoreInstallResultDto,
  type StorePageResponseDto,
  type UpdateAppSettingsInputDto,
  type UpsertControlProfileInputDto,
} from "@shared/contracts/ipc";

export interface ShellSnapshot {
  source: "tauri_ipc" | "browser_preview_fallback";
  bootstrap: AppBootstrapDto;
  diagnostics: HostDiagnosticsDto;
  runtime: RuntimeOverviewDto;
  runtimeSession: RuntimeSessionStatusDto;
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
        runtimeVersion: "0.3.0-whpx-gfxstream",
        targetAndroidVersion: "Android 14 (AOSP x86_64 pure 64-bit)",
        targetAbi: "x86_64",
        backendKind: "qemu-whpx-gfxstream",
        graphicsBackend: "auto",
        lifecycleState: "uninitialized",
        imageInstalled: false,
        summary:
          "Browser preview fallback active; launch via Tauri host for live Rust & SQLite state.",
      },
      runtimeSession: {
        lifecycleState: "uninitialized",
        bootStage: "idle",
        bootProgress: 0,
        statusMessage: "Open via FF Launcher desktop app to start the WHPX Android runtime.",
        qmpStatus: null,
        adbSerial: null,
        adbState: "disconnected",
        androidVersion: null,
        androidAbi: null,
        zygoteMode: null,
        rendererBackend: null,
        whpxActive: false,
        displayOpen: false,
        displayFullscreen: false,
        hostPid: null,
        vcpuCount: null,
        memoryMb: null,
        sessionStartedAt: null,
        bootDurationMs: null,
        lastError: null,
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
    runtimeSession,
    roadmap,
    profile,
    settings,
    diagnosticEvents,
  ] = await Promise.all([
    invoke<AppBootstrapDto>(IPC_COMMANDS.GET_APP_BOOTSTRAP),
    invoke<HostDiagnosticsDto>(IPC_COMMANDS.GET_HOST_DIAGNOSTICS),
    invoke<RuntimeOverviewDto>(IPC_COMMANDS.GET_RUNTIME_OVERVIEW),
    invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.GET_RUNTIME_SESSION_STATUS),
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
    runtimeSession,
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

export async function fetchLiveTelemetry(
  mode?: MonitoringMode
): Promise<LiveTelemetrySnapshotDto | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<LiveTelemetrySnapshotDto>(IPC_COMMANDS.GET_LIVE_TELEMETRY, {
    mode: mode ?? null,
  });
}

export async function fetchRuntimeCapabilities(): Promise<
  RuntimeProfileDescriptorDto[]
> {
  if (!isTauriRuntime()) {
    return [
      {
        runtimeId: "ff-aosp-x86_64",
        displayName: "FF AOSP 14 x86_64 (WHPX + gfxstream)",
        targetAndroidVersion: "Android 14 (API 34)",
        supportedAbis: ["x86_64"],
        backendKind: "qemu-whpx-gfxstream",
        whpxAccelerated: true,
        hardwareGpuSupported: true,
        armTranslationAvailable: false,
        gmsAvailable: false,
        toolchainReady: false,
        imageProvisioned: false,
        isActive: true,
        performanceNote:
          "Browser preview mode — native x86_64 WHPX + gfxstream runtime.",
        missingPrerequisite: "Requires native Tauri desktop runtime.",
      },
      {
        runtimeId: "ff-aosp-arm64-tcg",
        displayName: "FF AOSP 14 ARM64 (QEMU TCG Emulation — Experimental)",
        targetAndroidVersion: "Android 14 (API 34)",
        supportedAbis: ["arm64-v8a", "armeabi-v7a"],
        backendKind: "qemu-aarch64-tcg",
        whpxAccelerated: false,
        hardwareGpuSupported: false,
        armTranslationAvailable: false,
        gmsAvailable: false,
        toolchainReady: false,
        imageProvisioned: false,
        isActive: false,
        performanceNote:
          "Software TCG emulation on x86_64 Windows hosts (~5-15x slower than WHPX; no WHPX).",
        missingPrerequisite:
          "Requires native Tauri runtime and clean AOSP arm64-v8a image.",
      },
    ];
  }
  return invoke<RuntimeProfileDescriptorDto[]>(
    IPC_COMMANDS.GET_RUNTIME_CAPABILITIES
  );
}

export async function selectRuntimeProfile(
  runtimeId: string
): Promise<RuntimeProfileDescriptorDto[]> {
  if (!isTauriRuntime()) {
    throw new Error("Switching runtime profiles requires the native Tauri desktop app.");
  }
  return invoke<RuntimeProfileDescriptorDto[]>(
    IPC_COMMANDS.SELECT_RUNTIME_PROFILE,
    { runtimeId }
  );
}

export async function fetchRuntimeSessionStatus(): Promise<RuntimeSessionStatusDto | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.GET_RUNTIME_SESSION_STATUS);
}

export async function startRuntime(
  headless = false
): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Starting the Android runtime requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.START_RUNTIME, { headless });
}

export async function stopRuntime(): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Stopping the Android runtime requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.STOP_RUNTIME);
}

export async function restartRuntime(
  headless = false
): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Restarting the Android runtime requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.RESTART_RUNTIME, { headless });
}

export async function recoverRuntime(): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Runtime recovery requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.RECOVER_RUNTIME);
}

export async function openAndroidDisplay(): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Opening Android display requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.OPEN_ANDROID_DISPLAY);
}

export async function setAndroidFullscreen(
  fullscreen: boolean
): Promise<RuntimeSessionStatusDto> {
  if (!isTauriRuntime()) {
    throw new Error("Fullscreen control requires the Tauri desktop app.");
  }
  return invoke<RuntimeSessionStatusDto>(IPC_COMMANDS.SET_ANDROID_FULLSCREEN, {
    fullscreen,
  });
}

export async function subscribeRuntimeStatus(
  handler: (status: RuntimeSessionStatusDto) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<RuntimeSessionStatusDto>(RUNTIME_STATUS_EVENT, (event) => {
    handler(event.payload);
  });
}

export async function fetchStorePage(params: {
  query?: string;
  category?: string;
  featuredOnly?: boolean;
  page?: number;
  pageSize?: number;
}): Promise<StorePageResponseDto | null> {
  if (!isTauriRuntime()) {
    return null;
  }
  return invoke<StorePageResponseDto>(IPC_COMMANDS.GET_STORE_PAGE, {
    query: params.query ?? null,
    category: params.category ?? null,
    featuredOnly: params.featuredOnly ?? false,
    page: params.page ?? 1,
    pageSize: params.pageSize ?? 4,
  });
}

export async function startStoreDownload(
  entryId: string
): Promise<DownloadRecordDto> {
  if (!isTauriRuntime()) {
    throw new Error("Starting package downloads requires the Tauri desktop app.");
  }
  return invoke<DownloadRecordDto>(IPC_COMMANDS.START_STORE_DOWNLOAD, {
    entryId,
  });
}

export async function pauseDownload(
  downloadId: string
): Promise<DownloadRecordDto> {
  return invoke<DownloadRecordDto>(IPC_COMMANDS.PAUSE_DOWNLOAD, { downloadId });
}

export async function resumeDownload(
  downloadId: string
): Promise<DownloadRecordDto> {
  return invoke<DownloadRecordDto>(IPC_COMMANDS.RESUME_DOWNLOAD, { downloadId });
}

export async function cancelDownload(
  downloadId: string
): Promise<DownloadRecordDto> {
  return invoke<DownloadRecordDto>(IPC_COMMANDS.CANCEL_DOWNLOAD, { downloadId });
}

export async function listDownloads(): Promise<DownloadRecordDto[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<DownloadRecordDto[]>(IPC_COMMANDS.LIST_DOWNLOADS);
}

export async function installDownloadedApk(
  downloadId: string,
  userConfirmed: boolean
): Promise<StoreInstallResultDto> {
  return invoke<StoreInstallResultDto>(IPC_COMMANDS.INSTALL_DOWNLOADED_APK, {
    downloadId,
    userConfirmed,
  });
}

export async function installLocalPackage(
  packagePath: string,
  userConfirmed: boolean
): Promise<StoreInstallResultDto> {
  if (!isTauriRuntime()) {
    throw new Error(
      "Installing local packages requires the native Tauri desktop runtime."
    );
  }
  return invoke<StoreInstallResultDto>(IPC_COMMANDS.INSTALL_LOCAL_PACKAGE, {
    packagePath,
    userConfirmed,
  });
}

export async function subscribeDownloadProgress(
  handler: (record: DownloadRecordDto) => void
): Promise<UnlistenFn> {
  if (!isTauriRuntime()) {
    return () => {};
  }
  return listen<DownloadRecordDto>(DOWNLOAD_PROGRESS_EVENT, (event) => {
    handler(event.payload);
  });
}

export async function listControlProfiles(): Promise<ControlProfileDto[]> {
  if (!isTauriRuntime()) {
    return [];
  }
  return invoke<ControlProfileDto[]>(IPC_COMMANDS.LIST_CONTROL_PROFILES);
}

export async function upsertControlProfile(
  input: UpsertControlProfileInputDto
): Promise<ControlProfileDto> {
  if (!isTauriRuntime()) {
    throw new Error("Saving control profiles requires the Tauri desktop app.");
  }
  return invoke<ControlProfileDto>(IPC_COMMANDS.UPSERT_CONTROL_PROFILE, {
    input,
  });
}

export async function setActiveControlProfile(
  profileId: string
): Promise<ControlProfileDto> {
  return invoke<ControlProfileDto>(IPC_COMMANDS.SET_ACTIVE_CONTROL_PROFILE, {
    profileId,
  });
}

export async function deleteControlProfile(profileId: string): Promise<void> {
  return invoke<void>(IPC_COMMANDS.DELETE_CONTROL_PROFILE, { profileId });
}

export async function applyRuntimeDisplaySettings(params: {
  width: number;
  height: number;
  dpi: number;
  fpsCap: number;
  fullscreen?: boolean;
}): Promise<RuntimeSessionStatusDto> {
  return invoke<RuntimeSessionStatusDto>(
    IPC_COMMANDS.APPLY_RUNTIME_DISPLAY_SETTINGS,
    {
      width: params.width,
      height: params.height,
      dpi: params.dpi,
      fpsCap: params.fpsCap,
      fullscreen: params.fullscreen ?? null,
    }
  );
}

export async function dispatchControlAction(params: {
  profileId?: string;
  hostKey: string;
  down: boolean;
  normX?: number;
  normY?: number;
}): Promise<InputDispatchResultDto> {
  return invoke<InputDispatchResultDto>(IPC_COMMANDS.DISPATCH_CONTROL_ACTION, {
    profileId: params.profileId ?? null,
    hostKey: params.hostKey,
    down: params.down,
    normX: params.normX ?? null,
    normY: params.normY ?? null,
  });
}

export async function syncAndListMyGames(): Promise<MyGamesSnapshotDto> {
  if (!isTauriRuntime()) {
    return {
      runtimeRunning: false,
      games: [],
      launchHistory: [],
    };
  }
  return invoke<MyGamesSnapshotDto>(IPC_COMMANDS.SYNC_AND_LIST_MY_GAMES);
}

export async function launchInstalledGame(
  packageName: string
): Promise<GameLaunchResultDto> {
  if (!isTauriRuntime()) {
    throw new Error("Launching Android games requires the Tauri desktop app.");
  }
  return invoke<GameLaunchResultDto>(IPC_COMMANDS.LAUNCH_INSTALLED_GAME, {
    packageName,
  });
}

export async function stopRunningGame(packageName: string): Promise<void> {
  return invoke<void>(IPC_COMMANDS.STOP_RUNNING_GAME, { packageName });
}

export async function uninstallInstalledGame(
  packageName: string
): Promise<void> {
  return invoke<void>(IPC_COMMANDS.UNINSTALL_INSTALLED_GAME, { packageName });
}

export async function updateInstalledGame(
  packageName: string
): Promise<DownloadRecordDto> {
  return invoke<DownloadRecordDto>(IPC_COMMANDS.UPDATE_INSTALLED_GAME, {
    packageName,
  });
}
