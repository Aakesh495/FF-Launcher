# FF Launcher — Accessibility Standards (WCAG 2.2 AA)

**Last Updated:** 2026-12-11  
**Target:** Tauri 2 + React 19 + Tailwind CSS 4 Desktop UI (`apps/desktop/src/`)

---

## 1. Core WCAG 2.2 AA Principles Applied to FF Launcher

1. **Full Keyboard Navigation & Logical Focus Order:**
   - Every navigation item, action button (START/STOP/RESTART, Store download, APK inspect/install, Settings save, Control mapper), tab, and modal must be reachable and operable using `Tab` / `Shift+Tab` / `Enter` / `Space` / Arrow keys without requiring a mouse.
   - Implement a keyboard-accessible **"Skip to main content"** link at the top of `App.tsx`.
   - Traps focus inside open drawers/dialogs (mobile navigation drawer, APK install confirmation modal, control editor modal) and restores focus to the triggering element on `Escape` or close.
2. **Visible Focus Indicators (`:focus-visible`):**
   - Never suppress focus outlines without an equally prominent replacement (`focus-visible:outline-2 focus-visible:outline-offset-2 focus-visible:outline-cyan-400`).
   - Add a global `:focus-visible` rule in `apps/desktop/src/index.css` as well as explicit button/input focus styles.
3. **Semantic HTML & Screen-Reader Labels:**
   - Use semantic `<aside>`, `<nav aria-label="...">`, `<header>`, `<main>`, `<section>`, `<button type="button">`, and heading hierarchy (`<h1>` -> `<h2>` -> `<h3>`).
   - Replace clickable `<div onClick>` backdrops or custom interactive elements with proper `<button>` or ARIA attributes (`aria-label`, `aria-expanded`, `aria-pressed` on filter/category/mode pills, `aria-current="page"` on active sidebar nav items).
   - Provide `role="progressbar"` with `aria-valuenow`, `aria-valuemin`, `aria-valuemax`, and `aria-valuetext` on boot and download progress bars, and `aria-live="polite"` / `role="alert"` on async status/error banners.
4. **Color Contrast & Non-Color Status Signaling:**
   - Maintain `>= 4.5:1` contrast for normal text (`<= 18px`) and `>= 3:1` for large text, icons, and UI borders against dark graphite surfaces (`#090a0f`, `#0b0d14`, `#10131d`). Note: audit existing `text-zinc-500` micro-labels (`#71717a` on `#0b0d14` is ~`4.2:1`, slightly below `4.5:1`); upgrade helper/placeholder text to `text-zinc-400` (`#a1a1aa`, `> 7.5:1`).
   - **Never rely on color alone:** Pair `StatusPill` colors with explicit text prefixes or distinct icons (e.g., checkmark, warning triangle, error cross, spinner).
5. **Scalable Text & Layout Resilience:**
   - Support browser/OS font scaling (`rem` units, flexible grids, `min-w-0`, wrapping toolbars) at `1280x800`, `1024x680` minimum window size, and up to `200%` text zoom without clipped controls.
6. **Reduced Motion Support:**
   - Honor both the user's OS setting (`@media (prefers-reduced-motion: reduce)`) and FF Launcher's in-app `"Reduce UI Animations"` (`reduceUiAnimations` in SQLite `app_settings` / `Low Resource` mode) by disabling transitions/glows/animations cleanly.
7. **Accessible Gaming Controls:**
   - Key-mapping UI in Phase 05 must allow selecting actions, binding keys via keyboard capture, adjusting sensitivity/DPI/FPS via keyboard-operable sliders/numeric inputs, and toggling runtime fullscreen (`F11` or explicit button).

---

## 2. Phase 00 Accessibility Audit Checklist (Gaps to Address in Phases 02 & 08)

| File | Audit Finding | Remediation Target |
|---|---|---|
| `apps/desktop/src/index.css` | Global `:focus-visible` outline and `@media (prefers-reduced-motion: reduce)` + `[data-reduce-motion="true"]` implemented in Phase 02. | **Fixed (Phase 02)** |
| `apps/desktop/src/App.tsx` | Skip-to-content link, `<main id="main-content" tabIndex={-1}>`, `aria-expanded`, dialog modal, and `Escape` handler implemented in Phase 02. | **Fixed (Phase 02)** |
| `apps/desktop/src/components/Sidebar.tsx` | Active nav button sets `aria-current="page"`, icons `aria-hidden="true"`, labels upgraded to `text-zinc-400`. | **Fixed (Phase 02)** |
| `apps/desktop/src/views/StoreView.tsx`, `LibraryView.tsx` | `StoreView.tsx` category/featured/selection pills now expose `aria-pressed` & contrast-upgraded `text-zinc-300`/`400` labels; `LibraryView.tsx` filters & confirmation states verified. | **Fixed (`StoreView` Phase 03 / `LibraryView` Phase 06)** |
| `apps/desktop/src/views/SettingsView.tsx` | Save confirmation upgraded with `aria-live="polite"` / `role="alert"` and decorative icons marked `aria-hidden="true"`. | **Fixed (Phase 08)** |
| `apps/desktop/src/views/DownloadsView.tsx` | Form error & queue alerts use `role="alert"`, download queue uses `role="progressbar"`, and `<dt>` labels upgraded to `text-zinc-400`. | **Fixed (Phase 03)** |

---

## 3. Phase 08 Screen-by-Screen WCAG 2.2 AA Audit Matrix (2026-12-12)

> **Honesty Boundary:** Automated/static checks (TypeScript strict compile, Tailwind contrast class grep, JSX ARIA/semantic inspection) do not prove visual or assistive-technology runtime compliance. Live Windows Narrator/NVDA announcement order and `200%` DPI zoom layout reflow require manual desktop session testing in Phase 09.

| Screen / Shell | Static/Code Verification | Phase 08 Fixes Applied | Manual Verification Status |
|---|---|---|---|
| **App Shell & Sidebar** ([App.tsx](../../apps/desktop/src/App.tsx), [Sidebar.tsx](../../apps/desktop/src/components/Sidebar.tsx)) | Skip link, `<main id="main-content">`, `aria-current="page"`, `Escape` close, global `:focus-visible`, reduced motion | Added `openDrawerBtnRef` / `closeDrawerBtnRef` focus restore on mobile drawer open/close | **Manual Narrator / Tab-order pending (Phase 09)** |
| **Dashboard** ([DashboardView.tsx](../../apps/desktop/src/views/DashboardView.tsx), [RuntimeControlCenter.tsx](../../apps/desktop/src/components/RuntimeControlCenter.tsx)) | `progressbar` ARIA values, `aria-live` boot status, `role="alert"` errors, non-color `StatusPill` icons | Updated stale Phase 02 copy, marked decorative icons/blurs `aria-hidden="true"` | **Manual screen-reader / zoom pending (Phase 09)** |
| **FF Store** ([StoreView.tsx](../../apps/desktop/src/views/StoreView.tsx)) | `aria-label` search, `aria-pressed` filters, `progressbar` download, 2-step install confirm | Contrast scan passed (`0` `zinc-500/600` classes) | **Manual screen-reader pending (Phase 09)** |
| **My Games** ([LibraryView.tsx](../../apps/desktop/src/views/LibraryView.tsx)) | `aria-pressed` filter pills, named `Stop`/`Uninstall` buttons, `role="alert"` / `aria-live` | Verified clean semantic actions & contrast | **Manual screen-reader pending (Phase 09)** |
| **Downloads** ([DownloadsView.tsx](../../apps/desktop/src/views/DownloadsView.tsx)) | Named inspect input, `progressbar`, `role="alert"` warnings, 2-step confirmation | Verified clean semantic controls & contrast | **Manual screen-reader pending (Phase 09)** |
| **Controls** ([ControlsView.tsx](../../apps/desktop/src/views/ControlsView.tsx)) | Keyboard key capture (`Esc` cancel), button labels, live resolution/FPS inputs | Upgraded `placeholder:text-zinc-500` -> `zinc-400`, added Arrow-key canvas pin nudging + `onFocusCapture` selection | **Manual keyboard-only playtest pending (Phase 09)** |
| **FF Runtime** ([RuntimeView.tsx](../../apps/desktop/src/views/RuntimeView.tsx)) | Semantic `<dl>` descriptors, `StatusPill` icons, `RuntimeControlCenter` wiring | Verified `aria-hidden` icons across cards | **Manual screen-reader pending (Phase 09)** |
| **Performance Center** ([PerformanceView.tsx](../../apps/desktop/src/views/PerformanceView.tsx), [ProfileSelector.tsx](../../apps/desktop/src/components/ProfileSelector.tsx)) | `aria-pressed` profile & cadence groups, labeled custom inputs, honest `"Unavailable"` badges | Added `aria-live="polite"` / `role="alert"` save banner + `aria-hidden="true"` on icons | **Manual screen-reader & zoom pending (Phase 09)** |
| **Settings & Account** ([SettingsView.tsx](../../apps/desktop/src/views/SettingsView.tsx), [AccountView.tsx](../../apps/desktop/src/views/AccountView.tsx)) | Wrapped `<label>` controls in Settings | Added `<label htmlFor>` to Account input, `aria-live` status banners, `text-zinc-400` disabled contrast, `aria-hidden` icons | **Manual screen-reader pending (Phase 09)** |
