"""
Generates a harmless, self-created, v1-signed Android test APK (`com.fflauncher.poctest`)
with valid binary AndroidManifest.xml (AXML), minimal Dalvik classes.dex
(`MainActivity extends android.app.Activity`), resources.arsc, and OpenSSL RSA PKCS#7 signature.
"""
import base64
import hashlib
import os
import struct
import subprocess
import tempfile
import zipfile
import zlib

OPENSSL_EXE = r"C:\Program Files\Git\usr\bin\openssl.exe"


def _u16(v: int) -> bytes:
    return struct.pack("<H", v)


def _u32(v: int) -> bytes:
    return struct.pack("<I", v)


def _pad4(b: bytes) -> bytes:
    rem = len(b) % 4
    return b if rem == 0 else b + b"\x00" * (4 - rem)


def build_string_pool(strings: list[str]) -> bytes:
    pool_data = bytearray()
    offsets = []
    for s in strings:
        offsets.append(len(pool_data))
        raw = s.encode("utf-8")
        pool_data.append(len(s))
        pool_data.append(len(raw))
        pool_data.extend(raw)
        pool_data.append(0)
    while len(pool_data) % 4 != 0:
        pool_data.append(0)

    header_size = 28
    strings_start = header_size + len(strings) * 4
    chunk_size = strings_start + len(pool_data)

    chunk = bytearray()
    chunk.extend(_u16(0x0001))  # RES_STRING_POOL_TYPE
    chunk.extend(_u16(header_size))
    chunk.extend(_u32(chunk_size))
    chunk.extend(_u32(len(strings)))
    chunk.extend(_u32(0))  # styleCount
    chunk.extend(_u32(1 << 8))  # UTF8_FLAG
    chunk.extend(_u32(strings_start))
    chunk.extend(_u32(0))  # stylesStart
    for off in offsets:
        chunk.extend(_u32(off))
    chunk.extend(pool_data)
    return bytes(chunk)


def build_manifest_axml(split_name: str | None = None) -> bytes:
    ns_android = "http://schemas.android.com/apk/res/android"
    # Strings mapped to Android resource IDs MUST come first in exact order of resource_ids
    attr_res_ids = [
        0x0101021B,  # versionCode
        0x0101021C,  # versionName
        0x0101020C,  # minSdkVersion
        0x01010270,  # targetSdkVersion
        0x01010001,  # label
        0x01010003,  # name
    ]
    strings = [
        "versionCode",       # 0
        "versionName",       # 1
        "minSdkVersion",     # 2
        "targetSdkVersion",  # 3
        "label",             # 4
        "name",              # 5
        "android",           # 6
        ns_android,          # 7
        "manifest",          # 8
        "package",           # 9
        "com.fflauncher.poctest",  # 10
        "1.0.0",             # 11
        "uses-sdk",          # 12
        "application",       # 13
        "FF PoC Test",       # 14
        "activity",          # 15
        "com.fflauncher.poctest.MainActivity",  # 16
        "intent-filter",     # 17
        "action",            # 18
        "android.intent.action.MAIN",  # 19
        "category",          # 20
        "android.intent.category.LAUNCHER",  # 21
        "split",             # 22
    ]
    if split_name is not None:
        strings.append(split_name)
    idx = {s: i for i, s in enumerate(strings)}

    pool_chunk = build_string_pool(strings)

    # RES_XML_RESOURCE_MAP_TYPE (0x0180)
    res_map = bytearray()
    res_map.extend(_u16(0x0180))
    res_map.extend(_u16(8))
    res_map.extend(_u32(8 + len(attr_res_ids) * 4))
    for rid in attr_res_ids:
        res_map.extend(_u32(rid))

    def start_ns() -> bytes:
        b = bytearray()
        b.extend(_u16(0x0100))  # RES_XML_START_NAMESPACE_TYPE
        b.extend(_u16(16))
        b.extend(_u32(24))
        b.extend(_u32(1))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(idx["android"]))
        b.extend(_u32(idx[ns_android]))
        return bytes(b)

    def end_ns() -> bytes:
        b = bytearray()
        b.extend(_u16(0x0101))  # RES_XML_END_NAMESPACE_TYPE
        b.extend(_u16(16))
        b.extend(_u32(24))
        b.extend(_u32(1))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(idx["android"]))
        b.extend(_u32(idx[ns_android]))
        return bytes(b)

    def start_elem(tag: str, attrs: list[tuple[int, str, int, int, int]]) -> bytes:
        # attrs: (ns_idx, name_str, raw_str_idx, val_type, val_data)
        chunk_size = 36 + len(attrs) * 20
        b = bytearray()
        b.extend(_u16(0x0102))  # RES_XML_START_ELEMENT_TYPE
        b.extend(_u16(16))
        b.extend(_u32(chunk_size))
        b.extend(_u32(1))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(idx[tag]))
        b.extend(_u16(0x0014))
        b.extend(_u16(20))
        b.extend(_u16(len(attrs)))
        b.extend(_u16(0))
        b.extend(_u16(0))
        b.extend(_u16(0))
        for ns_i, aname, raw_i, vtype, vdata in attrs:
            b.extend(_u32(ns_i))
            b.extend(_u32(idx[aname]))
            b.extend(_u32(raw_i))
            b.extend(_u16(8))
            b.append(0)
            b.append(vtype)
            b.extend(_u32(vdata))
        return bytes(b)

    def end_elem(tag: str) -> bytes:
        b = bytearray()
        b.extend(_u16(0x0103))  # RES_XML_END_ELEMENT_TYPE
        b.extend(_u16(16))
        b.extend(_u32(24))
        b.extend(_u32(1))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(0xFFFFFFFF))
        b.extend(_u32(idx[tag]))
        return bytes(b)

    ns = idx[ns_android]
    NONE = 0xFFFFFFFF
    TYPE_STR = 0x03
    TYPE_INT = 0x10

    manifest_attrs = [
        (NONE, "package", idx["com.fflauncher.poctest"], TYPE_STR, idx["com.fflauncher.poctest"]),
        (ns, "versionCode", NONE, TYPE_INT, 1),
        (ns, "versionName", idx["1.0.0"], TYPE_STR, idx["1.0.0"]),
    ]
    if split_name is not None:
        manifest_attrs.append((NONE, "split", idx[split_name], TYPE_STR, idx[split_name]))

    body = bytearray()
    body.extend(start_ns())
    body.extend(start_elem("manifest", manifest_attrs))
    body.extend(
        start_elem(
            "uses-sdk",
            [
                (ns, "minSdkVersion", NONE, TYPE_INT, 24),
                (ns, "targetSdkVersion", NONE, TYPE_INT, 28),
            ],
        )
    )
    body.extend(end_elem("uses-sdk"))
    if split_name is None:
        body.extend(
            start_elem(
                "application",
                [(ns, "label", idx["FF PoC Test"], TYPE_STR, idx["FF PoC Test"])],
            )
        )
        body.extend(
            start_elem(
                "activity",
                [
                    (ns, "name", idx["com.fflauncher.poctest.MainActivity"], TYPE_STR, idx["com.fflauncher.poctest.MainActivity"]),
                    (ns, "label", idx["FF PoC Test"], TYPE_STR, idx["FF PoC Test"]),
                ],
            )
        )
        body.extend(start_elem("intent-filter", []))
        body.extend(
            start_elem(
                "action",
                [(ns, "name", idx["android.intent.action.MAIN"], TYPE_STR, idx["android.intent.action.MAIN"])],
            )
        )
        body.extend(end_elem("action"))
        body.extend(
            start_elem(
                "category",
                [(ns, "name", idx["android.intent.category.LAUNCHER"], TYPE_STR, idx["android.intent.category.LAUNCHER"])],
            )
        )
        body.extend(end_elem("category"))
        body.extend(end_elem("intent-filter"))
        body.extend(end_elem("activity"))
        body.extend(end_elem("application"))
    body.extend(end_elem("manifest"))
    body.extend(end_ns())

    total_size = 8 + len(pool_chunk) + len(res_map) + len(body)
    return _u16(0x0003) + _u16(8) + _u32(total_size) + pool_chunk + res_map + bytes(body)


def _uleb128(val: int) -> bytes:
    out = bytearray()
    while True:
        byte = val & 0x7F
        val >>= 7
        if val != 0:
            out.append(byte | 0x80)
        else:
            out.append(byte)
            break
    return bytes(out)


def _mutf8_string(s: str) -> bytes:
    raw = s.encode("utf-8")
    return _uleb128(len(s)) + raw + b"\x00"


def build_minimal_dex() -> bytes:
    """
    Constructs a valid DEX 035 file defining:
      public class com.fflauncher.poctest.MainActivity extends android.app.Activity {
          public MainActivity() { super(); }
          protected void onCreate(android.os.Bundle savedInstanceState) {
              super.onCreate(savedInstanceState);
          }
      }
    """
    # Sorted UTF-8 strings (DEX requires lexicographical order)
    strings = sorted([
        "<init>",
        "Landroid/app/Activity;",
        "Landroid/os/Bundle;",
        "Lcom/fflauncher/poctest/MainActivity;",
        "V",
        "VL",
        "onCreate",
    ])
    s_idx = {s: i for i, s in enumerate(strings)}

    # Types sorted by string index
    types = [
        "Landroid/app/Activity;",
        "Landroid/os/Bundle;",
        "Lcom/fflauncher/poctest/MainActivity;",
        "V",
    ]
    types.sort(key=lambda t: s_idx[t])
    t_idx = {t: i for i, t in enumerate(types)}

    # Protos: ()V and (Landroid/os/Bundle;)V
    # Sorted by (return_type_idx, parameter_type_idx_list)
    proto_void = (t_idx["V"], [])
    proto_bundle = (t_idx["V"], [t_idx["Landroid/os/Bundle;"]])
    protos = [proto_void, proto_bundle]

    # Methods sorted by (class_idx, name_idx, proto_idx):
    # 0: Activity.<init>()V
    # 1: Activity.onCreate(Bundle)V
    # 2: MainActivity.<init>()V
    # 3: MainActivity.onCreate(Bundle)V
    methods = [
        (t_idx["Landroid/app/Activity;"], 0, s_idx["<init>"]),
        (t_idx["Landroid/app/Activity;"], 1, s_idx["onCreate"]),
        (t_idx["Lcom/fflauncher/poctest/MainActivity;"], 0, s_idx["<init>"]),
        (t_idx["Lcom/fflauncher/poctest/MainActivity;"], 1, s_idx["onCreate"]),
    ]

    # Bytecode for MainActivity.<init>(): invoke-direct {p0}, Activity.<init>; return-void
    code_init_insns = [
        0x1070, 0x0000, 0x0000,  # invoke-direct {v0}, method@0
        0x000E,                  # return-void
    ]
    # Bytecode for MainActivity.onCreate(Bundle): invoke-super {p0, p1}, Activity.onCreate; return-void
    code_oncreate_insns = [
        0x206F, 0x0001, 0x0010,  # invoke-super {v0, v1}, method@1
        0x000E,                  # return-void
    ]

    def make_code_item(regs: int, ins: int, outs: int, insns: list[int]) -> bytes:
        b = bytearray()
        b.extend(_u16(regs))
        b.extend(_u16(ins))
        b.extend(_u16(outs))
        b.extend(_u16(0))  # tries_size
        b.extend(_u32(0))  # debug_info_off
        b.extend(_u32(len(insns)))
        for op in insns:
            b.extend(_u16(op))
        return _pad4(bytes(b))

    # Layout starts after 112-byte header
    header_size = 0x70
    pos = header_size

    string_ids_off = pos
    pos += len(strings) * 4

    type_ids_off = pos
    pos += len(types) * 4

    proto_ids_off = pos
    pos += len(protos) * 12

    method_ids_off = pos
    pos += len(methods) * 8

    class_defs_off = pos
    pos += 32  # 1 class_def

    # Data section
    data_off = pos

    # 1. type_list for proto_bundle: size(1) + u16(Bundle) + pad4
    type_list_off = pos
    type_list_bytes = _pad4(_u32(1) + _u16(t_idx["Landroid/os/Bundle;"]))
    pos += len(type_list_bytes)

    # 2. string_data_items
    string_data_offs = []
    string_data_blob = bytearray()
    for s in strings:
        string_data_offs.append(pos)
        enc = _mutf8_string(s)
        string_data_blob.extend(enc)
        pos += len(enc)
    while pos % 4 != 0:
        string_data_blob.append(0)
        pos += 1

    # 3. code_items
    code_init_off = pos
    code_init_bytes = make_code_item(1, 1, 1, code_init_insns)
    pos += len(code_init_bytes)

    code_oncreate_off = pos
    code_oncreate_bytes = make_code_item(2, 2, 2, code_oncreate_insns)
    pos += len(code_oncreate_bytes)

    # 4. class_data_item for MainActivity: 0 static fields, 0 instance fields, 1 direct method (<init>), 1 virtual method (onCreate)
    class_data_off = pos
    cd = bytearray()
    cd.extend(_uleb128(0))  # static_fields_size
    cd.extend(_uleb128(0))  # instance_fields_size
    cd.extend(_uleb128(1))  # direct_methods_size
    cd.extend(_uleb128(1))  # virtual_methods_size
    # direct method: method_idx=2, access_flags=ACC_PUBLIC|ACC_CONSTRUCTOR (0x10001), code_off
    cd.extend(_uleb128(2))
    cd.extend(_uleb128(0x10001))
    cd.extend(_uleb128(code_init_off))
    # virtual method: method_idx=3, access_flags=ACC_PROTECTED (0x4), code_off
    cd.extend(_uleb128(3))
    cd.extend(_uleb128(0x4))
    cd.extend(_uleb128(code_oncreate_off))
    class_data_bytes = _pad4(bytes(cd))
    pos += len(class_data_bytes)

    # 5. map_list
    map_off = pos
    map_entries = [
        (0x0000, 1, 0),                   # TYPE_HEADER_ITEM
        (0x0001, len(strings), string_ids_off),
        (0x0002, len(types), type_ids_off),
        (0x0003, len(protos), proto_ids_off),
        (0x0005, len(methods), method_ids_off),
        (0x0006, 1, class_defs_off),
        (0x1001, 1, type_list_off),
        (0x2002, len(strings), string_data_offs[0]),
        (0x2001, 2, code_init_off),
        (0x2000, 1, class_data_off),
        (0x1000, 1, map_off),
    ]
    map_bytes = bytearray(_u32(len(map_entries)))
    for mtype, msize, moff in map_entries:
        map_bytes.extend(_u16(mtype) + _u16(0) + _u32(msize) + _u32(moff))
    pos += len(map_bytes)

    file_size = pos
    data_size = file_size - data_off

    # Assemble DEX
    dex = bytearray()
    # Header (112 bytes; checksum and sha1 patched at end)
    dex.extend(b"dex\n035\x00")
    dex.extend(_u32(0))  # checksum placeholder
    dex.extend(b"\x00" * 20)  # signature placeholder
    dex.extend(_u32(file_size))
    dex.extend(_u32(header_size))
    dex.extend(_u32(0x12345678))  # endian_tag
    dex.extend(_u32(0) + _u32(0))  # link_size, link_off
    dex.extend(_u32(map_off))
    dex.extend(_u32(len(strings)) + _u32(string_ids_off))
    dex.extend(_u32(len(types)) + _u32(type_ids_off))
    dex.extend(_u32(len(protos)) + _u32(proto_ids_off))
    dex.extend(_u32(0) + _u32(0))  # field_ids
    dex.extend(_u32(len(methods)) + _u32(method_ids_off))
    dex.extend(_u32(1) + _u32(class_defs_off))
    dex.extend(_u32(data_size) + _u32(data_off))

    for sdoff in string_data_offs:
        dex.extend(_u32(sdoff))
    for t in types:
        dex.extend(_u32(s_idx[t]))
    for ret_t, params in protos:
        shorty = "V" if not params else "VL"
        p_off = 0 if not params else type_list_off
        dex.extend(_u32(s_idx[shorty]) + _u32(ret_t) + _u32(p_off))
    for c_i, p_i, n_i in methods:
        dex.extend(_u16(c_i) + _u16(p_i) + _u32(n_i))

    # class_def_item
    dex.extend(_u32(t_idx["Lcom/fflauncher/poctest/MainActivity;"]))
    dex.extend(_u32(0x0001))  # ACC_PUBLIC
    dex.extend(_u32(t_idx["Landroid/app/Activity;"]))
    dex.extend(_u32(0))  # interfaces_off
    dex.extend(_u32(0xFFFFFFFF))  # source_file_idx
    dex.extend(_u32(0))  # annotations_off
    dex.extend(_u32(class_data_off))
    dex.extend(_u32(0))  # static_values_off

    dex.extend(type_list_bytes)
    dex.extend(string_data_blob)
    dex.extend(code_init_bytes)
    dex.extend(code_oncreate_bytes)
    dex.extend(class_data_bytes)
    dex.extend(map_bytes)

    assert len(dex) == file_size
    sig = hashlib.sha1(dex[32:]).digest()
    dex[12:32] = sig
    csum = zlib.adler32(dex[12:]) & 0xFFFFFFFF
    dex[8:12] = _u32(csum)
    return bytes(dex)


def _sign_and_pack_apk(
    entries: list[tuple[str, bytes]],
    key_path: str,
    crt_path: str,
    tmp_dir: str,
) -> bytes:
    import io

    def sha256_b64(data: bytes) -> str:
        return base64.b64encode(hashlib.sha256(data).digest()).decode("ascii")

    mf_lines = ["Manifest-Version: 1.0", "Created-By: FF Launcher PoC Builder", ""]
    for name, content in entries:
        mf_lines.append(f"Name: {name}")
        mf_lines.append(f"SHA-256-Digest: {sha256_b64(content)}")
        mf_lines.append("")
    manifest_mf = ("\r\n".join(mf_lines)).encode("utf-8")

    sf_lines = [
        "Signature-Version: 1.0",
        f"SHA-256-Digest-Manifest: {sha256_b64(manifest_mf)}",
        "Created-By: FF Launcher PoC Builder",
        "",
    ]
    for name, content in entries:
        sec = f"Name: {name}\r\nSHA-256-Digest: {sha256_b64(content)}\r\n\r\n".encode("utf-8")
        sf_lines.append(f"Name: {name}")
        sf_lines.append(f"SHA-256-Digest: {sha256_b64(sec)}")
        sf_lines.append("")
    cert_sf = ("\r\n".join(sf_lines)).encode("utf-8")

    sf_path = os.path.join(tmp_dir, "CERT.SF")
    rsa_path = os.path.join(tmp_dir, "CERT.RSA")
    with open(sf_path, "wb") as f:
        f.write(cert_sf)
    subprocess.run(
        [
            OPENSSL_EXE, "cms", "-sign",
            "-in", sf_path, "-signer", crt_path, "-inkey", key_path,
            "-outform", "DER", "-out", rsa_path, "-binary", "-noattr", "-md", "sha256",
        ],
        check=True,
        capture_output=True,
    )
    with open(rsa_path, "rb") as f:
        cert_rsa = f.read()

    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w", compression=zipfile.ZIP_DEFLATED) as zf:
        for name, content in entries:
            zf.writestr(name, content)
        zf.writestr("META-INF/MANIFEST.MF", manifest_mf)
        zf.writestr("META-INF/CERT.SF", cert_sf)
        zf.writestr("META-INF/CERT.RSA", cert_rsa)
    return buf.getvalue()


def build_signed_apk(out_apk_path: str) -> None:
    import json

    base_manifest = build_manifest_axml(None)
    classes_dex = build_minimal_dex()
    split_x86_manifest = build_manifest_axml("config.en")
    split_arm_manifest = build_manifest_axml("config.arm64_v8a")

    with tempfile.TemporaryDirectory() as tmp:
        key_path = os.path.join(tmp, "test.key")
        crt_path = os.path.join(tmp, "test.crt")
        subprocess.run(
            [
                OPENSSL_EXE, "req", "-x509", "-newkey", "rsa:2048",
                "-keyout", key_path, "-out", crt_path,
                "-days", "365", "-nodes", "-subj", "/CN=FFLauncherTest",
            ],
            check=True,
            capture_output=True,
        )

        base_bytes = _sign_and_pack_apk(
            [("AndroidManifest.xml", base_manifest), ("classes.dex", classes_dex)],
            key_path,
            crt_path,
            tmp,
        )
        split_en_bytes = _sign_and_pack_apk(
            [("AndroidManifest.xml", split_x86_manifest), ("assets/lang_en.txt", b"en-US\n")],
            key_path,
            crt_path,
            tmp,
        )
        split_arm_bytes = _sign_and_pack_apk(
            [("AndroidManifest.xml", split_arm_manifest), ("lib/arm64-v8a/libarmonly.so", b"\x7fELF")],
            key_path,
            crt_path,
            tmp,
        )

    out_dir = os.path.dirname(os.path.abspath(out_apk_path))
    os.makedirs(out_dir, exist_ok=True)
    with open(out_apk_path, "wb") as f:
        f.write(base_bytes)

    obb_rel = "Android/obb/com.fflauncher.poctest/main.1.com.fflauncher.poctest.obb"
    split_xapk_path = os.path.join(out_dir, "ff-poc-split.xapk")
    xapk_manifest = {
        "xapk_version": 2,
        "package_name": "com.fflauncher.poctest",
        "name": "FF PoC Split Test",
        "version_code": 1,
        "version_name": "1.0.0",
        "min_sdk_version": "24",
        "split_apks": [
            {"file": "com.fflauncher.poctest.apk", "id": "base"},
            {"file": "config.en.apk", "id": "config.en"},
        ],
        "expansions": [
            {
                "file": obb_rel,
                "install_location": "EXTERNAL_STORAGE",
                "install_path": obb_rel,
            }
        ],
    }
    with zipfile.ZipFile(split_xapk_path, "w", compression=zipfile.ZIP_STORED) as zf:
        zf.writestr("manifest.json", json.dumps(xapk_manifest, indent=2).encode("utf-8"))
        zf.writestr("com.fflauncher.poctest.apk", base_bytes)
        zf.writestr("config.en.apk", split_en_bytes)
        zf.writestr(obb_rel, b"FF_LAUNCHER_OBB_TEST_PAYLOAD_001\n" * 32)

    arm_xapk_path = os.path.join(out_dir, "ff-poc-arm-blocked.xapk")
    arm_manifest = {
        "xapk_version": 2,
        "package_name": "com.fflauncher.poctest",
        "name": "FF PoC ARM Blocked Test",
        "version_code": 1,
        "version_name": "1.0.0",
        "min_sdk_version": "24",
        "split_apks": [
            {"file": "com.fflauncher.poctest.apk", "id": "base"},
            {"file": "config.arm64_v8a.apk", "id": "config.arm64_v8a"},
        ],
    }
    with zipfile.ZipFile(arm_xapk_path, "w", compression=zipfile.ZIP_STORED) as zf:
        zf.writestr("manifest.json", json.dumps(arm_manifest, indent=2).encode("utf-8"))
        zf.writestr("com.fflauncher.poctest.apk", base_bytes)
        zf.writestr("config.arm64_v8a.apk", split_arm_bytes)

    print(f"Built signed test APK: {out_apk_path} ({os.path.getsize(out_apk_path)} bytes)")
    print(f"Built signed XAPK split: {split_xapk_path} ({os.path.getsize(split_xapk_path)} bytes)")
    print(f"Built ARM-blocked XAPK: {arm_xapk_path} ({os.path.getsize(arm_xapk_path)} bytes)")


if __name__ == "__main__":
    build_signed_apk(os.path.join("tests", "fixtures", "ff-poc-test.apk"))
