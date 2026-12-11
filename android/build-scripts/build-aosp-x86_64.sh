#!/usr/bin/env bash
# Reproducible Linux x86_64 build script for FF Launcher pure 64-bit AOSP 14 runtime artifacts.
# Host prerequisites: Ubuntu 22.04/24.04 x86_64, >= 64 GB RAM, >= 350 GB SSD, git, repo, python3.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
source "${REPO_ROOT}/android/aosp-config/build.env"

AOSP_DIR="${AOSP_DIR:-$HOME/aosp-ff-x86_64}"
OUT_BUNDLE_DIR="${OUT_BUNDLE_DIR:-${REPO_ROOT}/dist-runtime/ff-aosp-x86_64}"
RUNTIME_VERSION="${RUNTIME_VERSION:-0.4.0}"

if [[ "$(uname -s)" != "Linux" || "$(uname -m)" != "x86_64" ]]; then
  echo "ERROR: AOSP compilation requires a Linux x86_64 host." >&2
  exit 1
fi

RAM_GB="$(awk '/MemTotal/ {printf "%d", $2 / 1024 / 1024}' /proc/meminfo)"
AVAIL_GB="$(df -BG --output=avail "${PWD}" | tail -n1 | tr -dc '0-9')"
if [[ "${RAM_GB}" -lt "${AOSP_MIN_RAM_GB}" && "${ALLOW_LOW_RAM:-0}" != "1" ]]; then
  echo "ERROR: Host has ${RAM_GB} GB RAM; AOSP 14 build requires >= ${AOSP_MIN_RAM_GB} GB (set ALLOW_LOW_RAM=1 to override)." >&2
  exit 1
fi
if [[ "${AVAIL_GB}" -lt "${AOSP_MIN_DISK_GB}" && "${ALLOW_LOW_DISK:-0}" != "1" ]]; then
  echo "ERROR: Host has ${AVAIL_GB} GB free disk; AOSP 14 build requires >= ${AOSP_MIN_DISK_GB} GB." >&2
  exit 1
fi

mkdir -p "${AOSP_DIR}" "${OUT_BUNDLE_DIR}"
cd "${AOSP_DIR}"

if [[ ! -d ".repo" ]]; then
  repo init -u "${AOSP_MANIFEST_URL}" -b "${AOSP_BRANCH}" --depth=1
fi
repo sync -c -j"$(nproc)" --no-tags --no-clone-bundle

# Provision FF Launcher's pure 64-bit VirtIO device tree into the synced AOSP tree
mkdir -p "${AOSP_DIR}/device/fflauncher/ff_virtio_x86_64"
cp -f "${REPO_ROOT}/android/device-config/AndroidProducts.mk" \
      "${REPO_ROOT}/android/device-config/BoardConfig.mk" \
      "${REPO_ROOT}/android/device-config/ff_x86_64_only.mk" \
      "${AOSP_DIR}/device/fflauncher/ff_virtio_x86_64/"

set +u
source build/envsetup.sh
if ! lunch "${AOSP_LUNCH_TARGET}"; then
  echo "WARN: ${AOSP_LUNCH_TARGET} unavailable, falling back to ${AOSP_FALLBACK_LUNCH_TARGET}" >&2
  lunch "${AOSP_FALLBACK_LUNCH_TARGET}"
fi
set -u

m -j"$(nproc)"

# Locate build.prop (system-as-root or legacy path) and strictly enforce 64-bit-only output
BUILD_PROP=""
for candidate in "${OUT}/system/system/build.prop" "${OUT}/system/build.prop"; do
  if [[ -f "${candidate}" ]]; then
    BUILD_PROP="${candidate}"
    break
  fi
done
if [[ -z "${BUILD_PROP}" ]]; then
  echo "ERROR: Could not locate system build.prop under ${OUT}" >&2
  exit 1
fi

grep -q "ro.zygote=${EXPECTED_ZYGOTE}" "${BUILD_PROP}" || {
  echo "ERROR: Built image is not pure ${EXPECTED_ZYGOTE}!" >&2
  exit 1
}
for bin32 in "${OUT}/system/bin/app_process32" "${OUT}/system/system/bin/app_process32"; do
  if [[ -e "${bin32}" ]]; then
    echo "ERROR: 32-bit binary found at ${bin32}; image is not pure 64-bit!" >&2
    exit 1
  fi
done

for art in kernel ramdisk.img system.img vendor.img super.img; do
  if [[ -f "${OUT}/${art}" ]]; then
    cp -f "${OUT}/${art}" "${OUT_BUNDLE_DIR}/${art}"
  fi
done

PRIMARY_IMG=""
for candidate_img in "${OUT_BUNDLE_DIR}/super.img" "${OUT_BUNDLE_DIR}/system.img"; do
  if [[ -f "${candidate_img}" ]]; then
    PRIMARY_IMG="${candidate_img}"
    break
  fi
done
if [[ -z "${PRIMARY_IMG}" ]]; then
  echo "ERROR: No primary disk image (super.img or system.img) produced." >&2
  exit 1
fi

(cd "${OUT_BUNDLE_DIR}" && sha256sum * > SHA256SUMS.txt)
IMG_SHA256="$(sha256sum "${PRIMARY_IMG}" | awk '{print $1}')"
cat > "${OUT_BUNDLE_DIR}/runtime-manifest.json" <<EOF
{
  "runtimeId": "ff-aosp-x86_64",
  "version": "${RUNTIME_VERSION}",
  "androidApiLevel": ${ANDROID_API_LEVEL},
  "abi": "${TARGET_ABI}",
  "backendKind": "qemu-whpx",
  "imageSha256": "${IMG_SHA256}"
}
EOF

echo "Built pure 64-bit AOSP runtime bundle at ${OUT_BUNDLE_DIR}"
