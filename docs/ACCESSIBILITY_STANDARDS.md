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
| `apps/desktop/src/views/StoreView.tsx`, `LibraryView.tsx` | `StoreView.tsx` category/featured/selection pills now expose `aria-pressed` & contrast-upgraded `text-zinc-300`/`400` labels; `LibraryView.tsx` filter pills pending Phase 06. | **Fixed (`StoreView` Phase 03) / Pending (`LibraryView` Phase 06)** |
| `apps/desktop/src/views/SettingsView.tsx` | `<label>` wraps `<input>` and `<select>` well, but save confirmation lacks `aria-live="polite"`. | Phase 08 |
| `apps/desktop/src/views/DownloadsView.tsx` | Form error & queue alerts use `role="alert"`, download queue uses `role="progressbar"`, and `<dt>` labels upgraded to `text-zinc-400`. | **Fixed (Phase 03)** |
