# FF Launcher — Runtime Design

## 1. Abstraction Layer (`ff-runtime-api`)
The desktop app interacts exclusively with `ff-runtime-api` contracts:
- `RuntimeLifecycleState`: `Uninitialized`, `Stopped`, `Starting`, `Running`, `Stopping`, `Error`
- `GraphicsBackend`: `Auto`, `Vulkan`, `Direct3D11Angle`, `SwiftShaderFallback`
- `PerformanceProfile`: `Potato`, `Balanced`, `Performance`
- `VmResourceSpec`: vCPU count, RAM (MB), display width/height/DPI, target FPS cap, storage quota (MB)
- `RuntimeDescriptor`: Runtime ID, version, Android API level, ABI list, backend kind, and health status

## 2. Planned Execution Stack (Phase 4–5)
- **Virtualization:** QEMU (`-accel whpx`) on Windows 10/11 x64
- **Guest OS:** Custom x86-64 AOSP build
- **Graphics:** `virtio-gpu` + `gfxstream` -> host ANGLE (Direct3D 11 / Vulkan)
- **Control Plane:** QMP over local named pipe / localhost socket + ADB over localhost port forwarding
- **Storage:** `qcow2` overlay images per virtual device instance for snapshot/recovery support
