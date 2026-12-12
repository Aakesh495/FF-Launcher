import { lazy, Suspense, useEffect, useRef, useState } from "react";
import { Menu } from "lucide-react";
import type {
  NavSectionId,
  UpdateAppSettingsInputDto,
} from "@shared/contracts/ipc";
import { Sidebar } from "./components/Sidebar";
import { StatusPill } from "./components/StatusPill";
import { toneForLifecycle } from "./components/RuntimeControlCenter";
import {
  fetchShellSnapshot,
  saveAppSettings,
  saveGuestDisplayName,
  subscribeRuntimeStatus,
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
const ControlsView = lazy(() =>
  import("./views/ControlsView").then((m) => ({ default: m.ControlsView }))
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
  const openDrawerBtnRef = useRef<HTMLButtonElement | null>(null);
  const closeDrawerBtnRef = useRef<HTMLButtonElement | null>(null);
  const wasMobileOpenRef = useRef(false);

  useEffect(() => {
    let cancelled = false;
    let unlisten: (() => void) | undefined;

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

    subscribeRuntimeStatus((nextSession) => {
      if (!cancelled) {
        setSnapshot((prev) =>
          prev
            ? {
                ...prev,
                runtimeSession: nextSession,
                runtime: {
                  ...prev.runtime,
                  lifecycleState: nextSession.lifecycleState,
                },
                bootstrap: {
                  ...prev.bootstrap,
                  runtimeState: nextSession.lifecycleState,
                },
              }
            : prev
        );
      }
    }).then((fn) => {
      if (cancelled) {
        fn();
      } else {
        unlisten = fn;
      }
    });

    return () => {
      cancelled = true;
      unlisten?.();
    };
  }, []);

  useEffect(() => {
    if (snapshot) {
      document.documentElement.dataset.reduceMotion = String(
        snapshot.settings.reduceUiAnimations
      );
    }
  }, [snapshot?.settings.reduceUiAnimations]);

  useEffect(() => {
    if (!mobileMenuOpen) {
      if (wasMobileOpenRef.current) {
        openDrawerBtnRef.current?.focus();
      }
      wasMobileOpenRef.current = false;
      return;
    }
    wasMobileOpenRef.current = true;
    closeDrawerBtnRef.current?.focus();
    const onKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setMobileMenuOpen(false);
      }
    };
    window.addEventListener("keydown", onKeyDown);
    return () => window.removeEventListener("keydown", onKeyDown);
  }, [mobileMenuOpen]);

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

  const handleSessionUpdate = (
    nextSession: ShellSnapshot["runtimeSession"]
  ) => {
    setSnapshot((prev) =>
      prev
        ? {
            ...prev,
            runtimeSession: nextSession,
            runtime: {
              ...prev.runtime,
              lifecycleState: nextSession.lifecycleState,
            },
            bootstrap: {
              ...prev.bootstrap,
              runtimeState: nextSession.lifecycleState,
            },
          }
        : prev
    );
  };

  const renderContent = () => {
    if (error) {
      return (
        <div
          role="alert"
          className="rounded-xl border border-red-500/40 bg-red-950/20 p-5 text-sm text-red-200"
        >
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
            onSessionUpdate={handleSessionUpdate}
          />
        );
      case "store":
        return <StoreView />;
      case "library":
        return <LibraryView onNavigate={handleSelectSection} />;
      case "downloads":
        return <DownloadsView />;
      case "controls":
        return (
          <ControlsView
            snapshot={snapshot}
            onSessionUpdate={handleSessionUpdate}
          />
        );
      case "runtime":
        return (
          <RuntimeView
            snapshot={snapshot}
            onSessionUpdate={handleSessionUpdate}
            onSaveSettings={handleSaveSettings}
          />
        );
      case "performance":
        return (
          <PerformanceView
            snapshot={snapshot}
            onSaveSettings={handleSaveSettings}
          />
        );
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
      <a
        href="#main-content"
        className="sr-only focus:not-sr-only focus:fixed focus:left-4 focus:top-4 focus:z-50 focus:rounded-lg focus:border focus:border-cyan-400 focus:bg-[#0b0d14] focus:px-3 focus:py-2 focus:text-xs focus:font-semibold focus:text-white"
      >
        Skip to main content
      </a>
      <div className="hidden md:block">
        <Sidebar
          activeSection={activeSection}
          onSelectSection={handleSelectSection}
          appVersion={snapshot?.bootstrap.appVersion ?? "0.1.0"}
        />
      </div>

      {mobileMenuOpen && (
        <div className="fixed inset-0 z-40 flex md:hidden" role="dialog" aria-modal="true" aria-label="Navigation menu">
          <button
            ref={closeDrawerBtnRef}
            type="button"
            aria-label="Close navigation menu"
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
        <header className="flex min-h-14 shrink-0 flex-wrap items-center justify-between gap-2 border-b border-zinc-800/80 bg-[#0b0d14]/90 px-4 py-2 sm:px-6">
          <div className="flex items-center gap-3">
            <button
              ref={openDrawerBtnRef}
              type="button"
              onClick={() => setMobileMenuOpen(true)}
              className="rounded-lg border border-zinc-800 bg-zinc-900 p-1.5 text-zinc-300 md:hidden"
              aria-label="Open navigation"
              aria-expanded={mobileMenuOpen}
            >
              <Menu className="h-4 w-4" aria-hidden="true" />
            </button>
            <span className="text-xs font-semibold uppercase tracking-wider text-zinc-300">
              {activeSection}
            </span>
          </div>
          <div className="flex items-center gap-2">
            <StatusPill label="Guest Mode" tone="emerald" />
            <StatusPill
              label={
                snapshot
                  ? `Runtime: ${snapshot.runtimeSession.lifecycleState}`
                  : "Runtime: loading"
              }
              tone={
                snapshot
                  ? toneForLifecycle(snapshot.runtimeSession.lifecycleState)
                  : "neutral"
              }
            />
          </div>
        </header>

        <main
          id="main-content"
          tabIndex={-1}
          className="flex-1 overflow-y-auto p-4 outline-none sm:p-6"
        >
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
