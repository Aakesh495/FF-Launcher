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

export interface HostDiagnosticsDto {
  osName: string;
  osBuild: string;
  cpuArch: string;
  cpuLogicalCores: number;
  cpuIdentifier: string | null;
  totalMemoryMb: number | null;
  availableMemoryMb: number | null;
  virtualizationSupport: "unknown_requires_probe" | "supported" | "unsupported";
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

export const IPC_COMMANDS = {
  GET_APP_BOOTSTRAP: "get_app_bootstrap",
  GET_HOST_DIAGNOSTICS: "get_host_diagnostics",
  GET_RUNTIME_OVERVIEW: "get_runtime_overview",
  GET_ROADMAP_STATUS: "get_roadmap_status",
} as const;
