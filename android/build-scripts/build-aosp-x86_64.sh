#!/usr/bin/env bash
# Reproducible Linux x86_64 build script for FF Launcher pure 64-bit AOSP runtime artifacts.
# Host prerequisites: Ubuntu 22.04/24.04 x86_64, >= 64 GB RAM, >= 350 GB SSD, git, repo, python3.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
REPO_ROOT="$(cd "${SCRIPT_DIR}/../.." && pwd)"
source "${REPO_ROOT}/android/aosp-config/build.env"

AOSP_DIR="${AOSP_DIR:-$HOME/aosp-ff-x86_64}"
OUT_BUNDLE_DIR="${OUT_BUNDLE_DIR:-${REPO_ROOT}/dist-runtime/ff-aosp-x86_64}"

if [[ "$(uname -s)" != "Linux" || "$(uname -m)" != "x86_64" ]]; then
  echo "ERROR: AOSP compilation requires a Linux x86_64 host." >&2
  exit 1
fi

mkdir -p "${AOSP_DIR}" "${OUT_BUNDLE_DIR}"
cd "${AOSP_DIR}"

if [[ ! -d ".repo" ]]; then
  repo init -u "${AOSP_MANIFEST_URL}" -b "${AOSP_BRANCH}" --depth=1
fi
repo sync -c -j"$(nproc)" --no-tags --no-clone-bundle

set +u
source build/envsetup.sh
lunch "${AOSP_LUNCH_TARGET}"
set -u

m -j"$(nproc)"

# Verify pure 64-bit configuration inside built system build.prop
BUILD_PROP="${OUT}/system/build.prop"
grep -q "ro.zygote=zygote64" "${BUILD_PROP}" || {
  echo "ERROR: Built image is not pure zygote64!" >&2
  exit 1
}

cp "${OUT}/kernel" "${OUT_BUNDLE_DIR}/kernel"
cp "${OUT}/ramdisk.img" "${OUT_BUNDLE_DIR}/ramdisk.img"
cp "${OUT}/super.img" "${OUT_BUNDLE_DIR}/super.img"

IMG_SHA256="$(sha256sum "${OUT_BUNDLE_DIR}/super.img" | awk '{print $1}')"
cat > "${OUT_BUNDLE_DIR}/runtime-manifest.json" <<EOF
{
  "runtimeId": "ff-aosp-x86_64",
  "version": "0.4.0",
  "androidApiLevel": 34,
  "abi": "x86_64",
  "backendKind": "qemu-whpx",
  "imageSha256": "${IMG_SHA256}"
}
EOF

echo "Built pure 64-bit AOSP runtime bundle at ${OUT_BUNDLE_DIR}"
