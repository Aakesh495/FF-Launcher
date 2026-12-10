# FF Launcher — Product Specification (Summary)

## 1. Vision
FF Launcher is a lightweight Windows 11 x64 Android gaming platform built from scratch using Tauri 2, React, TypeScript, Tailwind CSS, Rust, SQLite, and our own AOSP-based Android runtime abstraction.

## 2. Core Pillars
1. **Own Android Runtime (`FF Runtime`):** Versioned, hardware-accelerated x86-64 Android runtime designed around WHPX + QEMU + `gfxstream`/ANGLE, abstracted behind `ff-runtime-api`.
2. **Integrated `FF Store`:** Authorized, legally distributable free/open-source/publisher-approved game catalogue decoupled from the desktop app binary.
3. **User-Imported APK Manager:** Safe, user-confirmed APK inspection (package ID, version, ABI check, minSdk, SHA-256 checksum, security warnings) and package installation.
4. **Unified `My Games` Library:** Clear distinction between downloaded artifacts, installed Android packages, ready-to-launch games, and running instances.
5. **Guest-First Experience:** Zero mandatory registration for store browsing, APK import, runtime usage, library management, or performance tuning. Optional account sync comes in Phase 10.
6. **Low-Resource PC Optimization:** Three transparent performance profiles (`Potato`, `Balanced`, `Performance`) plus honest hardware compatibility classification and adaptive monitoring.

## 3. Explicit Non-Goals & Guardrails
- No scraping or unauthorized redistribution of Google Play catalogues.
- No bypassing paid-game DRM, anti-cheat, or game authentication.
- No silent APK installation or permanent administrator elevation.
- No fabricated FPS predictions, hardware metrics, or unverified compatibility promises.
