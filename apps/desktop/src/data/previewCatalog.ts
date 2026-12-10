export interface PreviewCatalogGame {
  id: string;
  title: string;
  publisher: string;
  category: "Battle Royale" | "Open Source" | "Arcade" | "Utilities";
  version: string;
  sizeLabel: string;
  minAndroid: string;
  abis: string[];
  distribution:
    | "Authorized Publisher Target"
    | "Open Source (MIT/GPL)"
    | "Freeware Test Entry";
  compatibilityStatus: "pending_runtime_test" | "x86_64_ready";
  featured?: boolean;
  summary: string;
}

export const SAMPLE_CATALOG_ENTRIES: PreviewCatalogGame[] = [
  {
    id: "com.dts.freefireth",
    title: "Free Fire",
    publisher: "Garena International (Target Integration)",
    category: "Battle Royale",
    version: "Preview Target",
    sizeLabel: "Pending authorized source",
    minAndroid: "Android 6.0+",
    abis: ["arm64-v8a", "armeabi-v7a"],
    distribution: "Authorized Publisher Target",
    compatibilityStatus: "pending_runtime_test",
    featured: true,
    summary:
      "Primary Phase 8 compatibility target. Requires authorized distribution verification, ARM translation evaluation, and real-runtime anti-cheat validation before launch support is claimed.",
  },
  {
    id: "org.godotengine.platformer",
    title: "Godot x86_64 Sample Arena",
    publisher: "Open Source Test Package",
    category: "Open Source",
    version: "1.0.0-poc",
    sizeLabel: "42 MB",
    minAndroid: "Android 10+",
    abis: ["x86_64", "arm64-v8a"],
    distribution: "Open Source (MIT/GPL)",
    compatibilityStatus: "x86_64_ready",
    summary:
      "Native x86_64 OpenGL ES / Vulkan test APK planned for Phase 4 runtime PoC validation without proprietary ARM translation.",
  },
  {
    id: "net.f_droid.fdroid",
    title: "Open Android Benchmark Suite",
    publisher: "FF Launcher QA",
    category: "Utilities",
    version: "0.1.0-dev",
    sizeLabel: "18 MB",
    minAndroid: "Android 11+",
    abis: ["x86_64"],
    distribution: "Freeware Test Entry",
    compatibilityStatus: "x86_64_ready",
    summary:
      "Lightweight diagnostic APK for verifying input latency, audio output, and display scaling inside the FF Android Runtime.",
  },
];
