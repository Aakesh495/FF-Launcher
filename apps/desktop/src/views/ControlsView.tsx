import {
  Crosshair,
  Keyboard,
  Maximize2,
  Monitor,
  MousePointerClick,
  Plus,
  Save,
  Trash2,
  Zap,
} from "lucide-react";
import { useCallback, useEffect, useState, type MouseEvent } from "react";
import type {
  ControlBindingDto,
  ControlProfileDto,
  RuntimeSessionStatusDto,
  UpsertControlBindingInputDto,
} from "@shared/contracts/ipc";
import { Card, SectionHeader } from "../components/Panel";
import { PreviewNoticeBanner } from "../components/PreviewBanner";
import { StatusPill } from "../components/StatusPill";
import {
  applyRuntimeDisplaySettings,
  deleteControlProfile,
  dispatchControlAction,
  isTauriRuntime,
  listControlProfiles,
  setActiveControlProfile,
  upsertControlProfile,
  type ShellSnapshot,
} from "../lib/ipc";

interface ControlsViewProps {
  snapshot: ShellSnapshot;
  onSessionUpdate: (session: RuntimeSessionStatusDto) => void;
}

interface EditableBinding {
  id: string;
  actionName: string;
  inputKind: "keyboard" | "mouse_button" | "mouse_aim" | "tap_zone";
  hostKey: string;
  androidTarget: string;
  normX: number | null;
  normY: number | null;
  sensitivityMult: number;
}

const PREVIEW_PROFILES: ControlProfileDto[] = [
  {
    id: "ctrl-default",
    profileId: "guest-default",
    name: "Default Keyboard & Mouse (Preview)",
    packageName: null,
    isActive: true,
    aimSensitivity: 1.0,
    mouseDpiScale: 1.0,
    invertY: false,
    fullscreenPreferred: false,
    targetWidth: 1280,
    targetHeight: 720,
    targetDpi: 240,
    targetFps: 60,
    updatedAt: "preview",
    bindings: [
      {
        id: "b-prev-w",
        controlProfileId: "ctrl-default",
        actionName: "Move Forward",
        inputKind: "keyboard",
        hostKey: "KeyW",
        androidTarget: "qcode:w",
        normX: null,
        normY: null,
        sensitivityMult: 1.0,
        sortOrder: 0,
      },
      {
        id: "b-prev-fire",
        controlProfileId: "ctrl-default",
        actionName: "Primary Tap",
        inputKind: "tap_zone",
        hostKey: "MouseLeft",
        androidTarget: "tap:0.50,0.50",
        normX: 0.5,
        normY: 0.5,
        sensitivityMult: 1.0,
        sortOrder: 1,
      },
    ],
  },
];

const RESOLUTION_PRESETS = [
  { label: "1280 × 720 (HD • Low Resource)", w: 1280, h: 720, dpi: 240 },
  { label: "1600 × 900 (HD+ • Balanced)", w: 1600, h: 900, dpi: 280 },
  { label: "1920 × 1080 (Full HD • High)", w: 1920, h: 1080, dpi: 320 },
];

function toEditable(b: ControlBindingDto): EditableBinding {
  return {
    id: b.id,
    actionName: b.actionName,
    inputKind: b.inputKind,
    hostKey: b.hostKey,
    androidTarget: b.androidTarget,
    normX: b.normX,
    normY: b.normY,
    sensitivityMult: b.sensitivityMult,
  };
}

export function ControlsView({ snapshot, onSessionUpdate }: ControlsViewProps) {
  const [profiles, setProfiles] = useState<ControlProfileDto[]>([]);
  const [selectedId, setSelectedId] = useState<string>("ctrl-default");
  const [name, setName] = useState("Default Keyboard & Mouse");
  const [packageName, setPackageName] = useState("");
  const [aimSensitivity, setAimSensitivity] = useState(1.0);
  const [mouseDpiScale, setMouseDpiScale] = useState(1.0);
  const [invertY, setInvertY] = useState(false);
  const [fullscreenPreferred, setFullscreenPreferred] = useState(false);
  const [targetWidth, setTargetWidth] = useState(1280);
  const [targetHeight, setTargetHeight] = useState(720);
  const [targetDpi, setTargetDpi] = useState(240);
  const [targetFps, setTargetFps] = useState(60);
  const [bindings, setBindings] = useState<EditableBinding[]>([]);
  const [selectedBindingId, setSelectedBindingId] = useState<string | null>(
    null
  );
  const [capturingBindingId, setCapturingBindingId] = useState<string | null>(
    null
  );

  const [busy, setBusy] = useState(false);
  const [notice, setNotice] = useState<string | null>(null);
  const [error, setError] = useState<string | null>(null);
  const [lastLatencyUs, setLastLatencyUs] = useState<number | null>(null);

  const loadEditorFromProfile = useCallback((p: ControlProfileDto) => {
    setSelectedId(p.id);
    setName(p.name);
    setPackageName(p.packageName ?? "");
    setAimSensitivity(p.aimSensitivity);
    setMouseDpiScale(p.mouseDpiScale);
    setInvertY(p.invertY);
    setFullscreenPreferred(p.fullscreenPreferred);
    setTargetWidth(p.targetWidth);
    setTargetHeight(p.targetHeight);
    setTargetDpi(p.targetDpi);
    setTargetFps(p.targetFps);
    const editable = p.bindings.map(toEditable);
    setBindings(editable);
    setSelectedBindingId(editable[0]?.id ?? null);
  }, []);

  const reloadProfiles = useCallback(
    async (preferId?: string) => {
      if (!isTauriRuntime()) {
        setProfiles(PREVIEW_PROFILES);
        loadEditorFromProfile(PREVIEW_PROFILES[0]);
        return;
      }
      const list = await listControlProfiles();
      setProfiles(list);
      const target =
        (preferId ? list.find((p) => p.id === preferId) : undefined) ??
        list.find((p) => p.isActive) ??
        list[0];
      if (target) {
        loadEditorFromProfile(target);
      }
    },
    [loadEditorFromProfile]
  );

  useEffect(() => {
    void reloadProfiles().catch((err) =>
      setError(err instanceof Error ? err.message : String(err))
    );
  }, [reloadProfiles]);

  // Accessible keyboard capture listener only active during key rebind
  useEffect(() => {
    if (!capturingBindingId) {
      return;
    }
    const onKeyDown = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setCapturingBindingId(null);
        return;
      }
      const code = e.code || e.key;
      const qcodeGuess = mapDomCodeToQcode(code);
      setBindings((prev) =>
        prev.map((b) =>
          b.id === capturingBindingId
            ? {
                ...b,
                hostKey: code,
                androidTarget:
                  b.inputKind === "keyboard" && qcodeGuess
                    ? `qcode:${qcodeGuess}`
                    : b.androidTarget,
              }
            : b
        )
      );
      setCapturingBindingId(null);
    };
    window.addEventListener("keydown", onKeyDown, true);
    return () => window.removeEventListener("keydown", onKeyDown, true);
  }, [capturingBindingId]);

  const currentProfile = profiles.find((p) => p.id === selectedId) ?? null;
  const runtimeRunning =
    snapshot.runtimeSession.lifecycleState === "running";

  const handleSaveProfile = async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const payload: UpsertControlBindingInputDto[] = bindings.map((b) => ({
        id: b.id,
        actionName: b.actionName,
        inputKind: b.inputKind,
        hostKey: b.hostKey,
        androidTarget: b.androidTarget,
        normX: b.normX,
        normY: b.normY,
        sensitivityMult: b.sensitivityMult,
      }));
      const saved = await upsertControlProfile({
        id: selectedId,
        name,
        packageName: packageName.trim() ? packageName.trim() : null,
        aimSensitivity,
        mouseDpiScale,
        invertY,
        fullscreenPreferred,
        targetWidth,
        targetHeight,
        targetDpi,
        targetFps,
        bindings: payload,
      });
      await reloadProfiles(saved.id);
      setNotice(`Saved control profile '${saved.name}' to SQLite.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCreateCustom = async () => {
    const newId = `ctrl-custom-${Date.now()}`;
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const created = await upsertControlProfile({
        id: newId,
        name: "Custom Game Profile",
        packageName: packageName.trim() ? packageName.trim() : null,
        aimSensitivity: 1.25,
        mouseDpiScale: 1.0,
        invertY: false,
        fullscreenPreferred: false,
        targetWidth: 1600,
        targetHeight: 900,
        targetDpi: 280,
        targetFps: 60,
        bindings: bindings.map((b, i) => ({
          ...b,
          id: `${newId}-b${i}`,
        })),
      });
      await reloadProfiles(created.id);
      setNotice(`Created custom profile '${created.name}'.`);
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleActivateProfile = async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const active = await setActiveControlProfile(selectedId);
      await reloadProfiles(active.id);
      setNotice(
        `Activated '${active.name}' (${active.targetWidth}×${active.targetHeight} @ ${active.targetFps} FPS).`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleDeleteProfile = async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      await deleteControlProfile(selectedId);
      await reloadProfiles("ctrl-default");
      setNotice("Deleted custom control profile.");
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleApplyDisplayLive = async () => {
    setBusy(true);
    setError(null);
    setNotice(null);
    try {
      const nextSession = await applyRuntimeDisplaySettings({
        width: targetWidth,
        height: targetHeight,
        dpi: targetDpi,
        fpsCap: targetFps,
        fullscreen: fullscreenPreferred,
      });
      onSessionUpdate(nextSession);
      setNotice(
        `Applied ${targetWidth}×${targetHeight}, ${targetDpi} DPI, ${targetFps} Hz target live to Android runtime.`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    } finally {
      setBusy(false);
    }
  };

  const handleCanvasClick = (e: MouseEvent<HTMLDivElement>) => {
    if (!selectedBindingId) {
      return;
    }
    const rect = e.currentTarget.getBoundingClientRect();
    const nx = Math.min(1, Math.max(0, (e.clientX - rect.left) / rect.width));
    const ny = Math.min(1, Math.max(0, (e.clientY - rect.top) / rect.height));
    const rx = Number(nx.toFixed(3));
    const ry = Number(ny.toFixed(3));
    setBindings((prev) =>
      prev.map((b) =>
        b.id === selectedBindingId
          ? {
              ...b,
              inputKind: b.inputKind === "keyboard" ? "tap_zone" : b.inputKind,
              androidTarget:
                b.inputKind === "keyboard" || b.inputKind === "tap_zone"
                  ? `tap:${rx.toFixed(2)},${ry.toFixed(2)}`
                  : b.androidTarget,
              normX: rx,
              normY: ry,
            }
          : b
      )
    );
  };

  const handleTestDispatch = async (b: EditableBinding) => {
    setError(null);
    try {
      const downRes = await dispatchControlAction({
        profileId: selectedId,
        hostKey: b.hostKey,
        down: true,
        normX: b.normX ?? undefined,
        normY: b.normY ?? undefined,
      });
      await dispatchControlAction({
        profileId: selectedId,
        hostKey: b.hostKey,
        down: false,
        normX: b.normX ?? undefined,
        normY: b.normY ?? undefined,
      });
      setLastLatencyUs(downRes.latencyMicros);
      setNotice(
        `Dispatched '${b.hostKey}' -> '${downRes.resolvedTarget}' over QMP (${downRes.latencyMicros} µs).`
      );
    } catch (err) {
      setError(err instanceof Error ? err.message : String(err));
    }
  };

  const handleAddBinding = () => {
    const id = `b-${Date.now()}`;
    const newB: EditableBinding = {
      id,
      actionName: "Custom Action",
      inputKind: "tap_zone",
      hostKey: "KeyF",
      androidTarget: "tap:0.50,0.50",
      normX: 0.5,
      normY: 0.5,
      sensitivityMult: 1.0,
    };
    setBindings((prev) => [...prev, newB]);
    setSelectedBindingId(id);
  };

  return (
    <div className="space-y-6">
      <SectionHeader
        title="Gaming Controls & Keymap Editor"
        subtitle="Configure keyboard/mouse bindings, normalized touch zones, game-specific profiles, resolution, DPI, FPS targets, and fullscreen via persistent QMP."
        actions={
          <div className="flex flex-wrap items-center gap-2">
            {lastLatencyUs !== null && (
              <StatusPill label={`QMP ${lastLatencyUs} µs`} tone="emerald" />
            )}
            <StatusPill
              label={runtimeRunning ? "Runtime Live Ready" : "Runtime Stopped"}
              tone={runtimeRunning ? "cyan" : "neutral"}
            />
          </div>
        }
      />

      <PreviewNoticeBanner
        title="Zero-Polling Input Dispatch & Honest Display Scaling"
        detail="Key/tap events transmit directly over a persistent TCP_NODELAY QEMU QMP channel (< 1 ms local roundtrip) without polling loops or per-key adb spawns. Android peak_refresh_rate sets framework frame pacing within host monitor vSync limits."
      />

      {error && (
        <div
          role="alert"
          className="rounded-lg border border-red-500/40 bg-red-950/30 px-4 py-3 text-xs text-red-200"
        >
          {error}
        </div>
      )}
      {notice && (
        <div
          aria-live="polite"
          className="rounded-lg border border-emerald-500/40 bg-emerald-950/30 px-4 py-3 text-xs text-emerald-200"
        >
          {notice}
        </div>
      )}

      {/* Profile Bar */}
      <Card>
        <div className="flex flex-wrap items-end gap-3">
          <div className="min-w-[210px] flex-1">
            <label
              htmlFor="ctrl-profile-select"
              className="block text-[11px] font-medium uppercase tracking-wider text-zinc-400"
            >
              Control Profile
            </label>
            <select
              id="ctrl-profile-select"
              value={selectedId}
              onChange={(e) => {
                const found = profiles.find((p) => p.id === e.target.value);
                if (found) loadEditorFromProfile(found);
              }}
              className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
            >
              {profiles.map((p) => (
                <option key={p.id} value={p.id}>
                  {p.name}
                  {p.isActive ? " (Active)" : ""}
                  {p.packageName ? ` [${p.packageName}]` : ""}
                </option>
              ))}
            </select>
          </div>

          <div className="min-w-[180px] flex-1">
            <label
              htmlFor="ctrl-profile-name"
              className="block text-[11px] font-medium uppercase tracking-wider text-zinc-400"
            >
              Profile Name
            </label>
            <input
              id="ctrl-profile-name"
              type="text"
              value={name}
              onChange={(e) => setName(e.target.value)}
              className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 text-xs text-zinc-100 focus:border-cyan-500/50 focus:outline-none"
            />
          </div>

          <div className="min-w-[190px] flex-1">
            <label
              htmlFor="ctrl-profile-pkg"
              className="block text-[11px] font-medium uppercase tracking-wider text-zinc-400"
            >
              Assigned Android Package (Optional)
            </label>
            <input
              id="ctrl-profile-pkg"
              type="text"
              value={packageName}
              onChange={(e) => setPackageName(e.target.value)}
              placeholder="e.g. com.fflauncher.poctest"
              className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-3 py-2 font-mono text-xs text-zinc-100 placeholder:text-zinc-400 focus:border-cyan-500/50 focus:outline-none"
            />
          </div>

          <div className="flex flex-wrap gap-2">
            <button
              type="button"
              disabled={busy || !isTauriRuntime()}
              onClick={handleSaveProfile}
              className="inline-flex items-center gap-1.5 rounded-lg border border-cyan-500/40 bg-cyan-500/20 px-3 py-2 text-xs font-semibold text-cyan-100 hover:bg-cyan-500/30 disabled:opacity-50"
            >
              <Save className="h-3.5 w-3.5" aria-hidden="true" />
              Save
            </button>
            <button
              type="button"
              disabled={busy || !isTauriRuntime() || Boolean(currentProfile?.isActive)}
              onClick={handleActivateProfile}
              className="inline-flex items-center gap-1.5 rounded-lg border border-emerald-500/40 bg-emerald-500/20 px-3 py-2 text-xs font-semibold text-emerald-100 hover:bg-emerald-500/30 disabled:opacity-50"
            >
              <Zap className="h-3.5 w-3.5" aria-hidden="true" />
              {currentProfile?.isActive ? "Active" : "Set Active"}
            </button>
            <button
              type="button"
              disabled={busy || !isTauriRuntime()}
              onClick={handleCreateCustom}
              className="inline-flex items-center gap-1.5 rounded-lg border border-violet-500/40 bg-violet-500/20 px-3 py-2 text-xs font-medium text-violet-100 hover:bg-violet-500/30 disabled:opacity-50"
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              Duplicate New
            </button>
            <button
              type="button"
              disabled={busy || !isTauriRuntime() || selectedId === "ctrl-default"}
              onClick={handleDeleteProfile}
              aria-label="Delete selected custom profile"
              className="inline-flex items-center gap-1 rounded-lg border border-red-500/40 bg-red-500/15 px-2.5 py-2 text-xs font-medium text-red-200 hover:bg-red-500/25 disabled:opacity-40"
            >
              <Trash2 className="h-3.5 w-3.5" aria-hidden="true" />
            </button>
          </div>
        </div>
      </Card>

      {/* Display, FPS, Sensitivity */}
      <div className="grid grid-cols-1 gap-4 lg:grid-cols-2">
        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Monitor className="h-4 w-4 text-cyan-400" aria-hidden="true" />
              Resolution, DPI, FPS &amp; Fullscreen
            </h2>
            <StatusPill
              label={`${targetWidth}×${targetHeight} • ${targetFps} FPS`}
              tone="violet"
            />
          </div>

          <div className="mt-4 flex flex-wrap gap-1.5">
            {RESOLUTION_PRESETS.map((preset) => (
              <button
                key={preset.label}
                type="button"
                aria-pressed={targetWidth === preset.w && targetHeight === preset.h}
                onClick={() => {
                  setTargetWidth(preset.w);
                  setTargetHeight(preset.h);
                  setTargetDpi(preset.dpi);
                }}
                className={`rounded-lg border px-2.5 py-1.5 text-[11px] font-medium transition-colors ${
                  targetWidth === preset.w && targetHeight === preset.h
                    ? "border-cyan-500/50 bg-cyan-500/20 text-cyan-100"
                    : "border-zinc-800 bg-[#0b0d14] text-zinc-300 hover:text-white"
                }`}
              >
                {preset.label}
              </button>
            ))}
          </div>

          <div className="mt-4 grid grid-cols-2 gap-3 sm:grid-cols-4">
            <div>
              <label htmlFor="ctrl-width" className="text-[11px] text-zinc-400">
                Width
              </label>
              <input
                id="ctrl-width"
                type="number"
                min={640}
                max={3840}
                value={targetWidth}
                onChange={(e) => setTargetWidth(Number(e.target.value) || 1280)}
                className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-2.5 py-1.5 font-mono text-xs text-zinc-100"
              />
            </div>
            <div>
              <label htmlFor="ctrl-height" className="text-[11px] text-zinc-400">
                Height
              </label>
              <input
                id="ctrl-height"
                type="number"
                min={480}
                max={2160}
                value={targetHeight}
                onChange={(e) => setTargetHeight(Number(e.target.value) || 720)}
                className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-2.5 py-1.5 font-mono text-xs text-zinc-100"
              />
            </div>
            <div>
              <label htmlFor="ctrl-dpi" className="text-[11px] text-zinc-400">
                DPI
              </label>
              <input
                id="ctrl-dpi"
                type="number"
                min={120}
                max={640}
                value={targetDpi}
                onChange={(e) => setTargetDpi(Number(e.target.value) || 240)}
                className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-2.5 py-1.5 font-mono text-xs text-zinc-100"
              />
            </div>
            <div>
              <label htmlFor="ctrl-fps" className="text-[11px] text-zinc-400">
                FPS Cap
              </label>
              <input
                id="ctrl-fps"
                type="number"
                min={15}
                max={144}
                value={targetFps}
                onChange={(e) => setTargetFps(Number(e.target.value) || 60)}
                className="mt-1 w-full rounded-lg border border-zinc-800 bg-[#0b0d14] px-2.5 py-1.5 font-mono text-xs text-zinc-100"
              />
            </div>
          </div>

          <div className="mt-4 flex flex-wrap items-center justify-between gap-3 border-t border-zinc-800 pt-3">
            <label className="flex cursor-pointer items-center gap-2 text-xs text-zinc-200">
              <input
                type="checkbox"
                checked={fullscreenPreferred}
                onChange={(e) => setFullscreenPreferred(e.target.checked)}
                className="h-4 w-4 rounded border-zinc-700 bg-[#0b0d14]"
              />
              <Maximize2 className="h-3.5 w-3.5 text-violet-400" aria-hidden="true" />
              Enter Borderless Fullscreen on Boot / Activation
            </label>
            <button
              type="button"
              disabled={busy || !runtimeRunning}
              onClick={handleApplyDisplayLive}
              className="rounded-lg border border-cyan-500/40 bg-cyan-500/15 px-3 py-1.5 text-xs font-semibold text-cyan-100 hover:bg-cyan-500/25 disabled:cursor-not-allowed disabled:opacity-50"
            >
              Apply Live to Runtime
            </button>
          </div>
        </Card>

        <Card>
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Crosshair className="h-4 w-4 text-violet-400" aria-hidden="true" />
              Input Sensitivity &amp; Aim Tuning
            </h2>
            <StatusPill label={`Aim ${aimSensitivity.toFixed(2)}×`} tone="cyan" />
          </div>

          <div className="mt-4 space-y-4 text-xs">
            <div>
              <div className="flex justify-between">
                <label htmlFor="ctrl-aim-sens" className="text-zinc-300">
                  Aim Look Sensitivity
                </label>
                <span className="font-mono text-cyan-300">
                  {aimSensitivity.toFixed(2)}×
                </span>
              </div>
              <input
                id="ctrl-aim-sens"
                type="range"
                min={0.1}
                max={5.0}
                step={0.05}
                value={aimSensitivity}
                onChange={(e) => setAimSensitivity(Number(e.target.value))}
                className="mt-1.5 w-full accent-cyan-400"
              />
            </div>

            <div>
              <div className="flex justify-between">
                <label htmlFor="ctrl-dpi-scale" className="text-zinc-300">
                  Mouse DPI Scaling Factor
                </label>
                <span className="font-mono text-violet-300">
                  {mouseDpiScale.toFixed(2)}×
                </span>
              </div>
              <input
                id="ctrl-dpi-scale"
                type="range"
                min={0.25}
                max={4.0}
                step={0.05}
                value={mouseDpiScale}
                onChange={(e) => setMouseDpiScale(Number(e.target.value))}
                className="mt-1.5 w-full accent-violet-400"
              />
            </div>

            <label className="flex cursor-pointer items-center gap-2 pt-1 text-zinc-200">
              <input
                type="checkbox"
                checked={invertY}
                onChange={(e) => setInvertY(e.target.checked)}
                className="h-4 w-4 rounded border-zinc-700 bg-[#0b0d14]"
              />
              Invert Vertical Mouse Axis (Y)
            </label>
          </div>
        </Card>
      </div>

      {/* Control Editor + Visual Viewport Canvas */}
      <div className="grid grid-cols-1 gap-4 xl:grid-cols-5">
        <Card className="xl:col-span-2">
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <MousePointerClick className="h-4 w-4 text-cyan-400" aria-hidden="true" />
              Viewport Overlay Map ({targetWidth}×{targetHeight})
            </h2>
            <span className="text-[11px] text-zinc-400">
              Click canvas or use Arrow keys on pins
            </span>
          </div>

          <div
            onClick={handleCanvasClick}
            role="application"
            aria-label="Normalized 16:9 Android control coordinate editor canvas"
            className="relative mt-3 aspect-video w-full cursor-crosshair overflow-hidden rounded-xl border border-zinc-700 bg-gradient-to-br from-[#0b0d14] via-[#101524] to-[#0b0d14]"
          >
            <div className="pointer-events-none absolute inset-0 bg-[radial-gradient(#27272a_1px,transparent_1px)] [background-size:20px_20px] opacity-40" />
            {bindings
              .filter((b) => b.normX !== null && b.normY !== null)
              .map((b) => {
                const activePin = b.id === selectedBindingId;
                return (
                  <button
                    key={b.id}
                    type="button"
                    onFocus={() => setSelectedBindingId(b.id)}
                    onClick={(ev) => {
                      ev.stopPropagation();
                      setSelectedBindingId(b.id);
                    }}
                    onKeyDown={(ev) => {
                      const step = ev.shiftKey ? 0.05 : 0.01;
                      let dx = 0;
                      let dy = 0;
                      if (ev.key === "ArrowLeft") dx = -step;
                      else if (ev.key === "ArrowRight") dx = step;
                      else if (ev.key === "ArrowUp") dy = -step;
                      else if (ev.key === "ArrowDown") dy = step;
                      else return;
                      ev.preventDefault();
                      ev.stopPropagation();
                      const nx = Math.max(0, Math.min(1, Number(((b.normX ?? 0.5) + dx).toFixed(3))));
                      const ny = Math.max(0, Math.min(1, Number(((b.normY ?? 0.5) + dy).toFixed(3))));
                      setBindings((prev) =>
                        prev.map((x) =>
                          x.id === b.id
                            ? {
                                ...x,
                                normX: nx,
                                normY: ny,
                                androidTarget:
                                  x.androidTarget.startsWith("tap:")
                                    ? `tap:${nx.toFixed(2)},${ny.toFixed(2)}`
                                    : x.androidTarget,
                              }
                            : x
                        )
                      );
                    }}
                    aria-label={`${b.actionName} (${b.hostKey}) pin at ${Math.round((b.normX ?? 0.5) * 100)}%, ${Math.round((b.normY ?? 0.5) * 100)}%. Use arrow keys to nudge`}
                    style={{
                      left: `${(b.normX ?? 0.5) * 100}%`,
                      top: `${(b.normY ?? 0.5) * 100}%`,
                    }}
                    title={`${b.actionName} (${b.hostKey})`}
                    className={`absolute -translate-x-1/2 -translate-y-1/2 rounded-full border px-2 py-0.5 font-mono text-[10px] font-semibold shadow-sm ${
                      activePin
                        ? "border-cyan-300 bg-cyan-500/40 text-white"
                        : "border-violet-400/60 bg-violet-600/30 text-zinc-100"
                    }`}
                  >
                    {b.hostKey.replace("Key", "").replace("Mouse", "M.")}
                  </button>
                );
              })}
          </div>
        </Card>

        <Card className="xl:col-span-3">
          <div className="flex items-center justify-between">
            <h2 className="flex items-center gap-2 text-sm font-semibold text-zinc-100">
              <Keyboard className="h-4 w-4 text-violet-400" aria-hidden="true" />
              Key &amp; Mouse Bindings ({bindings.length})
            </h2>
            <button
              type="button"
              onClick={handleAddBinding}
              className="inline-flex items-center gap-1 rounded-lg border border-zinc-700 bg-zinc-900 px-2.5 py-1 text-xs font-medium text-zinc-200 hover:border-cyan-500/40 hover:text-white"
            >
              <Plus className="h-3.5 w-3.5" aria-hidden="true" />
              Add Binding
            </button>
          </div>

          <div className="mt-3 max-h-[340px] space-y-2 overflow-y-auto pr-1">
            {bindings.map((b) => {
              const isSelected = b.id === selectedBindingId;
              const isCapturing = b.id === capturingBindingId;
              return (
                <div
                  key={b.id}
                  onClick={() => setSelectedBindingId(b.id)}
                  onFocusCapture={() => setSelectedBindingId(b.id)}
                  className={`grid grid-cols-1 gap-2 rounded-lg border p-2.5 text-xs sm:grid-cols-12 sm:items-center ${
                    isSelected
                      ? "border-cyan-500/50 bg-cyan-950/15"
                      : "border-zinc-800 bg-[#0b0d14]"
                  }`}
                >
                  <input
                    type="text"
                    aria-label="Action name"
                    value={b.actionName}
                    onChange={(e) =>
                      setBindings((prev) =>
                        prev.map((x) =>
                          x.id === b.id ? { ...x, actionName: e.target.value } : x
                        )
                      )
                    }
                    className="rounded border border-zinc-800 bg-[#10131d] px-2 py-1 text-zinc-100 sm:col-span-3"
                  />

                  <select
                    aria-label="Binding input kind"
                    value={b.inputKind}
                    onChange={(e) =>
                      setBindings((prev) =>
                        prev.map((x) =>
                          x.id === b.id
                            ? {
                                ...x,
                                inputKind: e.target
                                  .value as EditableBinding["inputKind"],
                              }
                            : x
                        )
                      )
                    }
                    className="rounded border border-zinc-800 bg-[#10131d] px-2 py-1 text-zinc-200 sm:col-span-2"
                  >
                    <option value="keyboard">Keyboard</option>
                    <option value="tap_zone">Tap Zone</option>
                    <option value="mouse_button">Mouse Btn</option>
                    <option value="mouse_aim">Mouse Aim</option>
                  </select>

                  <button
                    type="button"
                    onClick={(ev) => {
                      ev.stopPropagation();
                      setCapturingBindingId(isCapturing ? null : b.id);
                    }}
                    className={`rounded border px-2 py-1 font-mono text-[11px] sm:col-span-2 ${
                      isCapturing
                        ? "border-amber-400 bg-amber-500/20 text-amber-100"
                        : "border-zinc-700 bg-zinc-900 text-cyan-200 hover:border-cyan-400"
                    }`}
                  >
                    {isCapturing ? "Press key..." : b.hostKey}
                  </button>

                  <input
                    type="text"
                    aria-label="Android QMP target"
                    value={b.androidTarget}
                    onChange={(e) =>
                      setBindings((prev) =>
                        prev.map((x) =>
                          x.id === b.id ? { ...x, androidTarget: e.target.value } : x
                        )
                      )
                    }
                    className="rounded border border-zinc-800 bg-[#10131d] px-2 py-1 font-mono text-[11px] text-zinc-300 sm:col-span-3"
                  />

                  <div className="flex justify-end gap-1 sm:col-span-2">
                    <button
                      type="button"
                      disabled={!runtimeRunning}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        void handleTestDispatch(b);
                      }}
                      className="rounded border border-emerald-500/40 bg-emerald-500/15 px-2 py-1 text-[11px] font-medium text-emerald-100 disabled:opacity-40"
                    >
                      Test
                    </button>
                    <button
                      type="button"
                      aria-label={`Remove ${b.actionName}`}
                      onClick={(ev) => {
                        ev.stopPropagation();
                        setBindings((prev) => prev.filter((x) => x.id !== b.id));
                      }}
                      className="rounded border border-red-500/30 bg-red-500/10 px-2 py-1 text-[11px] text-red-200 hover:bg-red-500/25"
                    >
                      ×
                    </button>
                  </div>
                </div>
              );
            })}
          </div>
        </Card>
      </div>
    </div>
  );
}

function mapDomCodeToQcode(code: string): string | null {
  if (code.startsWith("Key") && code.length === 4) {
    return code.slice(3).toLowerCase();
  }
  if (code.startsWith("Digit") && code.length === 6) {
    return code.slice(5);
  }
  const table: Record<string, string> = {
    Space: "spc",
    Enter: "ret",
    Escape: "esc",
    Tab: "tab",
    ShiftLeft: "shift",
    ShiftRight: "shift_r",
    ControlLeft: "ctrl",
    ControlRight: "ctrl_r",
    AltLeft: "alt",
    AltRight: "alt_r",
    ArrowUp: "up",
    ArrowDown: "down",
    ArrowLeft: "left",
    ArrowRight: "right",
    Backspace: "backspace",
    Delete: "delete",
    F1: "f1",
    F2: "f2",
    F3: "f3",
    F4: "f4",
    F5: "f5",
    F6: "f6",
    F7: "f7",
    F8: "f8",
    F9: "f9",
    F10: "f10",
    F11: "f11",
    F12: "f12",
  };
  return table[code] ?? null;
}
