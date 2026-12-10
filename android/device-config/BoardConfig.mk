# BoardConfig for FF Launcher pure 64-bit x86_64 QEMU/WHPX VirtIO target

TARGET_ARCH := x86_64
TARGET_ARCH_VARIANT := x86_64
TARGET_CPU_ABI := x86_64

# Explicitly omit TARGET_2ND_ARCH so 32-bit userspace and zygote_secondary are never built.
TARGET_SUPPORTS_32_BIT_APPS := false
TARGET_SUPPORTS_64_BIT_APPS := true

BOARD_USE_VIRTIO_GPU := true
BOARD_KERNEL_CMDLINE := \
    console=ttyS0 \
    androidboot.hardware=ff_virtio_x86_64 \
    androidboot.selinux=permissive \
    androidboot.zygote=zygote64
