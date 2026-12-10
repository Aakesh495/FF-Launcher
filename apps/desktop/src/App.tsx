import { useEffect, useState } from "react";
import type { NavSectionId } from "@shared/contracts/ipc";
import { Sidebar } from "./components/Sidebar";
import { StatusPill } from "./components/StatusPill";
import { fetchShellSnapshot, type ShellSnapshot } from "./lib/ipc";
import { DashboardView } from "./views/DashboardView";
import { PlaceholderModuleView } from "./views/PlaceholderModuleView";
import { RuntimeView } from "./views/RuntimeView";

export function App() {
  const [activeSection, setActiveSection] = useState<NavSectionId>("dashboard");
  const [snapshot, setSnapshot] = useState<ShellSnapshot | null>(null);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    let cancelled = false;
    fetchShellSnapshot()
      .then((data) => {
        if (!cancelled) {
          setSnapshot(data);
        }
      })
      .catch((err: unknown) => {
        if (!cancelled) {
          setError(err instanceof Error ? err.message : String(err));
        }
      });

    return () => {
      cancelled = true;
    };
  }, []);

  const renderContent = () => {
    if (error) {
      return (
        <div className="rounded-xl border border-red-500/40 bg-red-950/20 p-5 text-sm text-red-200">
          Failed to initialize FF Launcher IPC state: {error}
        </div>
      );
    }

    if (!snapshot) {
      return (
        <div className="flex h-64 items-center justify-center text-sm text-zinc-400">
          Initializing FF Launcher core services...
        </div>
      );
    }

    switch (activeSection) {
      case "dashboard":
        return (
          <DashboardView
            snapshot={snapshot}
            onOpenRuntime={() => setActiveSection("runtime")}
          />
        );
      case "runtime":
        return <RuntimeView snapshot={snapshot} />;
      case "store":
        return (
          <PlaceholderModuleView
            title="FF Store"
            phaseLabel="Phase 6"
            description="Authorized game discovery and local development catalogue without mandatory registration."
            plannedCapabilities={[
              "Search, categories, and featured listings",
              "Hardware & Android ABI compatibility tags",
              "Version, size, and publisher metadata",
              "Decoupled local development catalogue service",
            ]}
          />
        );
      case "library":
        return (
          <PlaceholderModuleView
            title="My Games"
            phaseLabel="Phase 8"
            description="Unified local Android game library distinguishing downloaded APKs from installed packages."
            plannedCapabilities={[
              "Installed package discovery and runtime association",
              "Launch status and recent launch history",
              "Clean uninstallation and update checks",
              "Verified Free Fire compatibility gating",
            ]}
          />
        );
      case "downloads":
        return (
          <PlaceholderModuleView
            title="Downloads & APK Manager"
            phaseLabel="Phase 7"
            description="Managed game downloads and user-imported APK inspection with explicit confirmation."
            plannedCapabilities={[
              "User APK selection and manifest metadata inspection",
              "SHA-256 integrity checks and security warnings",
              "ABI & minimum Android version validation",
              "Pause, resume, retry, and install diagnostics",
            ]}
          />
        );
      case "performance":
        return (
          <PlaceholderModuleView
            title="Performance Engine"
            phaseLabel="Phase 9"
            description="Adaptive Windows & Android resource tuning with honest hardware telemetry."
            plannedCapabilities={[
              "Potato, Balanced, and Performance profiles",
              "CPU, RAM, GPU, and runtime process monitoring",
              "Hardware tier compatibility classification",
              "Adaptive 1–2s active / 5–10s background sampling",
            ]}
          />
        );
      case "settings":
        return (
          <PlaceholderModuleView
            title="Settings"
            phaseLabel="Phase 3"
            description="Persistent local SQLite settings, storage paths, logging controls, and runtime defaults."
            plannedCapabilities={[
              "Offline-first SQLite configuration persistence",
              "Default performance profile & graphics backend",
              "Download and VM storage directory preferences",
              "Diagnostic log level & rotation controls",
            ]}
          />
        );
      case "account":
        return (
          <PlaceholderModuleView
            title="Optional Account"
            phaseLabel="Phase 10"
            description="Guest mode remains fully functional forever. Optional account sync will layer on later."
            plannedCapabilities={[
              "Optional sign-in without blocking local play",
              "Windows Credential Manager / DPAPI token storage",
              "Settings and library metadata sync",
              "Separate from individual game logins",
            ]}
          />
        );
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#090a0f] text-zinc-100">
      <Sidebar
        activeSection={activeSection}
        onSelectSection={setActiveSection}
        appVersion={snapshot?.bootstrap.appVersion ?? "0.1.0"}
      />

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-zinc-800/80 bg-[#0b0d14]/90 px-6">
          <div className="flex items-center gap-3">
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-400">
              {activeSection}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <StatusPill label="Guest Mode" tone="emerald" />
            <StatusPill
              label={
                snapshot
                  ? `Runtime: ${snapshot.runtime.lifecycleState}`
                  : "Runtime: loading"
              }
              tone="neutral"
            />
          </div>
        </header>

        <main className="flex-1 overflow-y-auto p-6">{renderContent()}</main>
      </div>
    </div>
  );
}

export default App;
