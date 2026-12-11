# FF Launcher Pure 64-bit x86_64 Device Makefile
# Requires AOSP build tree on Linux x86_64 host (see docs/AOSP_IMAGE_SPEC.md).

$(call inherit-product, $(SRC_TARGET_DIR)/product/core_64_bit_only.mk)
$(call inherit-product, $(SRC_TARGET_DIR)/product/aosp_base.mk)

PRODUCT_NAME := ff_x86_64_only
PRODUCT_DEVICE := ff_virtio_x86_64
PRODUCT_BRAND := FFLauncher
PRODUCT_MODEL := FF Android Runtime x86_64
PRODUCT_MANUFACTURER := FFLauncher
PRODUCT_USE_DYNAMIC_PARTITIONS := true

# Enforce pure 64-bit zygote64 runtime (no 32-bit app_process32 / zygote_secondary)
PRODUCT_PROPERTY_OVERRIDES += \
    ro.zygote=zygote64 \
    ro.product.cpu.abilist=x86_64 \
    ro.product.cpu.abilist64=x86_64 \
    ro.product.cpu.abilist32= \
    ro.system.product.cpu.abilist=x86_64 \
    ro.system.product.cpu.abilist64=x86_64 \
    ro.system.product.cpu.abilist32= \
    service.adb.tcp.port=5555 \
    ro.adb.secure=0
