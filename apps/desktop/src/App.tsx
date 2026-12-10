import { lazy, Suspense, useEffect, useState } from "react";
import { Menu } from "lucide-react";
import type {
  NavSectionId,
  UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";
import { Sidebar } from "./components/Sidebar";
import { StatusPill } from "./components/StatusPill";
import {
  fetchShellSnapshot,
  saveAppSettings,
  saveGuestDisplayName,
  type ShellSnapshot,
} from "./lib/ipc";

const DashboardView = lazy(() =>
  import("./views/DashboardView").then((m) => ({ default: m.DashboardView }))
);
const StoreView = lazy(() =>
  import("./views/StoreView").then((m) => ({ default: m.StoreView }))
);
const LibraryView = lazy(() =>
  import("./views/LibraryView").then((m) => ({ default: m.LibraryView }))
);
const DownloadsView = lazy(() =>
  import("./views/DownloadsView").then((m) => ({ default: m.DownloadsView }))
);
const RuntimeView = lazy(() =>
  import("./views/RuntimeView").then((m) => ({ default: m.RuntimeView }))
);
const PerformanceView = lazy(() =>
  import("./views/PerformanceView").then((m) => ({ default: m.PerformanceView }))
);
const SettingsView = lazy(() =>
  import("./views/SettingsView").then((m) => ({ default: m.SettingsView }))
);
const AccountView = lazy(() =>
  import("./views/AccountView").then((m) => ({ default: m.AccountView }))
);

export function App() {
  const [activeSection, setActiveSection] = useState<NavSectionId>("dashboard");
  const [mobileMenuOpen, setMobileMenuOpen] = useState(false);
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

  const handleSelectSection = (section: NavSectionId) => {
    setActiveSection(section);
    setMobileMenuOpen(false);
  };

  const handleSaveSettings = async (input: UpdateAppSettingsInputDto) => {
    const updated = await saveAppSettings(input);
    setSnapshot((prev) =>
      prev
        ? {
            ...prev,
            settings: updated,
            bootstrap: {
              ...prev.bootstrap,
              performanceProfile: updated.activePerformanceProfile,
            },
            runtime: {
              ...prev.runtime,
              graphicsBackend: updated.preferredGraphicsBackend,
            },
          }
        : prev
    );
    return updated;
  };

  const handleSaveDisplayName = async (displayName: string) => {
    const updated = await saveGuestDisplayName(displayName);
    setSnapshot((prev) => (prev ? { ...prev, profile: updated } : prev));
    return updated;
  };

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
            onNavigate={handleSelectSection}
          />
        );
      case "store":
        return <StoreView />;
      case "library":
        return <LibraryView onNavigate={handleSelectSection} />;
      case "downloads":
        return <DownloadsView />;
      case "runtime":
        return <RuntimeView snapshot={snapshot} />;
      case "performance":
        return <PerformanceView snapshot={snapshot} />;
      case "settings":
        return (
          <SettingsView
            snapshot={snapshot}
            onSaveSettings={handleSaveSettings}
          />
        );
      case "account":
        return (
          <AccountView
            snapshot={snapshot}
            onSaveDisplayName={handleSaveDisplayName}
          />
        );
    }
  };

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-[#090a0f] text-zinc-100">
      <div className="hidden md:block">
        <Sidebar
          activeSection={activeSection}
          onSelectSection={handleSelectSection}
          appVersion={snapshot?.bootstrap.appVersion ?? "0.1.0"}
        />
      </div>

      {mobileMenuOpen && (
        <div className="fixed inset-0 z-40 flex md:hidden">
          <div
            className="fixed inset-0 bg-black/60 backdrop-blur-xs"
            onClick={() => setMobileMenuOpen(false)}
          />
          <div className="relative z-50 h-full">
            <Sidebar
              activeSection={activeSection}
              onSelectSection={handleSelectSection}
              appVersion={snapshot?.bootstrap.appVersion ?? "0.1.0"}
            />
          </div>
        </div>
      )}

      <div className="flex min-w-0 flex-1 flex-col">
        <header className="flex h-14 shrink-0 items-center justify-between border-b border-zinc-800/80 bg-[#0b0d14]/90 px-4 sm:px-6">
          <div className="flex items-center gap-3">
            <button
              type="button"
              onClick={() => setMobileMenuOpen(true)}
              className="rounded-lg border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-300 md:hidden"
              aria-label="Open navigation"
            >
              <Menu className="h-4 w-4" />
            </button>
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

        <main className="flex-1 overflow-y-auto p-4 sm:p-6">
          <Suspense
            fallback={
              <div className="flex h-48 items-center justify-center text-xs text-zinc-400">
                Loading view...
              </div>
            }
          >
            {renderContent()}
          </Suspense>
        </main>
      </div>
    </div>
  );
}

export default App;
