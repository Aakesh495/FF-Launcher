export type NavSectionId =
  | "dashboard"
  | "store"
  | "library"
  | "downloads"
  | "runtime"
  | "performance"
  | "settings"
  | "account";

export type RuntimeLifecycleState =
  | "uninitialized"
  | "stopped"
  | "starting"
  | "running"
  | "stopping"
  | "error";

export type PerformanceProfile = "potato" | "balanced" | "performance";

export type GraphicsBackend =
  | "auto"
  | "vulkan"
  | "direct3d11_angle"
  | "swiftshader_fallback";

export interface AppBootstrapDto {
  appName: string;
  appVersion: string;
  phase: string;
  accountMode: "guest";
  performanceProfile: PerformanceProfile;
  dataDir: string;
  logsDir: string;
  runtimeState: RuntimeLifecycleState;
}

export interface ToolAvailabilityDto {
  found: boolean;
  path: string | null;
  version: string | null;
}

export interface HostDiagnosticsDto {
  osName: string;
  osBuild: string;
  cpuArch: string;
  cpuLogicalCores: number;
  cpuIdentifier: string | null;
  totalMemoryMb: number | null;
  availableMemoryMb: number | null;
  virtualizationSupport: "unknown_requires_probe" | "supported" | "unsupported";
  qemuSystem: ToolAvailabilityDto;
  qemuImg: ToolAvailabilityDto;
  adb: ToolAvailabilityDto;
  notes: string[];
}

export interface RuntimeOverviewDto {
  runtimeId: string;
  runtimeName: string;
  runtimeVersion: string;
  targetAndroidVersion: string;
  targetAbi: string;
  backendKind: string;
  graphicsBackend: GraphicsBackend;
  lifecycleState: RuntimeLifecycleState;
  imageInstalled: boolean;
  summary: string;
}

export interface PhaseRoadmapItemDto {
  phase: number;
  name: string;
  status: "completed" | "in_progress" | "pending";
  summary: string;
}

export interface LocalProfileDto {
  id: string;
  displayName: string;
  isGuest: boolean;
  createdAt: string;
}

export interface AppSettingsDto {
  profileId: string;
  activePerformanceProfile: PerformanceProfile;
  preferredGraphicsBackend: GraphicsBackend;
  reduceUiAnimations: boolean;
  adaptiveMonitoringEnabled: boolean;
  updatedAt: string;
}

export interface UpdateAppSettingsInputDto {
  activePerformanceProfile: PerformanceProfile;
  preferredGraphicsBackend: GraphicsBackend;
  reduceUiAnimations: boolean;
  adaptiveMonitoringEnabled: boolean;
}

export interface DiagnosticEventDto {
  id: number;
  category: string;
  severity: string;
  message: string;
  createdAt: string;
}

export interface StoreEntryDto {
  id: string;
  packageName: string;
  title: string;
  publisher: string;
  category: string;
  distributionSource: string;
  version: string;
  sizeBytes: number | null;
  minAndroidApi: number;
  supportedAbis: string[];
  featured: boolean;
  popular: boolean;
  recentlyAdded: boolean;
  downloadUrl: string | null;
  sha256: string | null;
  artworkUrl?: string | null;
  artworkAccent?: string | null;
  tags?: string[];
  compatibilityNote: string;
  description: string;
}

export interface StoreEntryViewItemDto extends StoreEntryDto {
  installStatus: string;
  downloadId: string | null;
  downloadedBytes: number;
  totalBytes: number | null;
}

export interface StorePageResponseDto {
  catalogueVersion: string;
  policyNote: string;
  entries: StoreEntryViewItemDto[];
  categories: string[];
  page: number;
  pageSize: number;
  totalEntries: number;
  totalPages: number;
  cacheHit: boolean;
}

export interface DownloadRecordDto {
  id: string;
  gameId: string | null;
  packageName: string | null;
  title: string | null;
  sourceUrl: string;
  destinationPath: string;
  totalBytes: number | null;
  downloadedBytes: number;
  sha256: string | null;
  status: string;
  errorMessage: string | null;
  updatedAt: string;
}

export interface StoreInstallResultDto {
  packageName: string;
  inspection: ApkInspectionReportDto;
  installed: boolean;
}

export interface StoreCatalogueResponseDto {
  catalogueVersion: string;
  policyNote: string;
  entries: StoreEntryDto[];
}

export interface ObbExpansionInfoDto {
  id: string | null;
  fileName: string;
  installLocation: string;
  installPath: string;
  compressedSizeBytes: number;
  uncompressedSizeBytes: number;
}

export interface ApkInspectionReportDto {
  filePath: string;
  fileSizeBytes: number;
  format: "standard_apk" | "split_apks_bundle" | "xapk_bundle";
  sha256: string;
  packageName: string | null;
  versionName: string | null;
  versionCode: number | null;
  minSdkVersion: number | null;
  permissions: string[];
  supportedAbis: string[];
  hasV1Signature: boolean;
  hasV2OrV3SigBlock: boolean;
  splitApkNames: string[];
  obbExpansions: ObbExpansionInfoDto[];
  hasGmsDependencyHint: boolean;
  requiresArmTranslation: boolean;
  compatibility:
    | "compatible"
    | "compatible_with_limitations"
    | "incompatible_architecture"
    | "unsupported_android_version"
    | "invalid_package";
  securityWarnings: string[];
  requiresUserConfirmation: boolean;
}

export interface VmResourceSpecDto {
  vcpuCount: number;
  memoryMb: number;
  width: number;
  height: number;
  dpi: number;
  fpsCap: number;
  storageQuotaMb: number;
  graphicsBackend: GraphicsBackend;
}

export interface HardwareAssessmentDto {
  tier:
    | "compatible"
    | "compatible_with_limitations"
    | "not_recommended"
    | "unsupported";
  recommendedProfile: PerformanceProfile;
  clampedVmSpec: VmResourceSpecDto;
  gpuAdapters: string[];
  freeStorageMb: number | null;
  reasons: string[];
}

export type RuntimeBootStage =
  | "idle"
  | "validating_prerequisites"
  | "starting_qemu"
  | "connecting_qmp"
  | "waiting_android_boot"
  | "connecting_adb"
  | "verifying_device_state"
  | "opening_display"
  | "ready"
  | "stopping"
  | "restarting"
  | "recovering"
  | "error";

export interface RuntimeSessionStatusDto {
  lifecycleState: RuntimeLifecycleState;
  bootStage: RuntimeBootStage;
  bootProgress: number;
  statusMessage: string;
  qmpStatus: string | null;
  adbSerial: string | null;
  adbState: string;
  androidVersion: string | null;
  androidAbi: string | null;
  zygoteMode: string | null;
  rendererBackend: string | null;
  whpxActive: boolean;
  displayOpen: boolean;
  displayFullscreen: boolean;
  hostPid: number | null;
  vcpuCount: number | null;
  memoryMb: number | null;
  sessionStartedAt: string | null;
  bootDurationMs: number | null;
  lastError: string | null;
}

export const RUNTIME_STATUS_EVENT = "runtime://status";
export const DOWNLOAD_PROGRESS_EVENT = "downloads://progress";

export const IPC_COMMANDS = {
  GET_APP_BOOTSTRAP: "get_app_bootstrap",
  GET_HOST_DIAGNOSTICS: "get_host_diagnostics",
  GET_RUNTIME_OVERVIEW: "get_runtime_overview",
  GET_RUNTIME_SESSION_STATUS: "get_runtime_session_status",
  START_RUNTIME: "start_runtime",
  STOP_RUNTIME: "stop_runtime",
  RESTART_RUNTIME: "restart_runtime",
  RECOVER_RUNTIME: "recover_runtime",
  OPEN_ANDROID_DISPLAY: "open_android_display",
  SET_ANDROID_FULLSCREEN: "set_android_fullscreen",
  GET_ROADMAP_STATUS: "get_roadmap_status",
  GET_GUEST_PROFILE: "get_guest_profile",
  UPDATE_GUEST_DISPLAY_NAME: "update_guest_display_name",
  GET_APP_SETTINGS: "get_app_settings",
  UPDATE_APP_SETTINGS: "update_app_settings",
  LIST_DIAGNOSTIC_EVENTS: "list_diagnostic_events",
  GET_STORE_CATALOGUE: "get_store_catalogue",
  GET_STORE_PAGE: "get_store_page",
  START_STORE_DOWNLOAD: "start_store_download",
  PAUSE_DOWNLOAD: "pause_download",
  RESUME_DOWNLOAD: "resume_download",
  CANCEL_DOWNLOAD: "cancel_download",
  LIST_DOWNLOADS: "list_downloads",
  INSTALL_DOWNLOADED_APK: "install_downloaded_apk",
  INSPECT_APK_FILE: "inspect_apk_file",
  INSTALL_LOCAL_PACKAGE: "install_local_package",
  GET_HARDWARE_ASSESSMENT: "get_hardware_assessment",
} as const;
