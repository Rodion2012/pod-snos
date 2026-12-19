"""Бинарный AndroidManifest.xml, zip и подпись APK Signature Scheme v2."""
import datetime, hashlib, io, os, struct, sys, zipfile
from cryptography import x509
from cryptography.hazmat.primitives import hashes, serialization
from cryptography.hazmat.primitives.asymmetric import padding, rsa
from cryptography.x509.oid import NameOID

NS = "http://schemas.android.com/apk/res/android"
IDS = {"theme": 0x01010000, "label": 0x01010001, "name": 0x01010003, "hasCode": 0x0101000c,
       "exported": 0x01010010, "screenOrientation": 0x0101001e, "configChanges": 0x0101001f,
       "value": 0x01010024, "minSdkVersion": 0x0101020c, "versionCode": 0x0101021b,
       "versionName": 0x0101021c, "targetSdkVersion": 0x01010270, "isGame": 0x010103f4,
       "extractNativeLibs": 0x010104ea}

class Ref(int): pass
class Hex(int): pass

def act(name): return ("action" if name.endswith("MAIN") else "category", {}, {"name": name}, [])

MANIFEST = ("manifest", {"package": "ru.podsnos.game"}, {"versionCode": 20, "versionName": "0.20"}, [
    ("uses-sdk", {}, {"minSdkVersion": 24, "targetSdkVersion": 34}, []),
    ("uses-permission", {}, {"name": "android.permission.INTERNET"}, []),
    ("application", {}, {"label": "Под снос", "hasCode": False, "isGame": True, "extractNativeLibs": True}, [
        ("activity", {}, {"name": "android.app.NativeActivity", "exported": True,
                          "theme": Ref(0x01030007),           # Theme.NoTitleBar.Fullscreen
                          "screenOrientation": 6,             # sensorLandscape
                          "configChanges": Hex(0x1FF0)}, [
            ("meta-data", {}, {"name": "android.app.lib_name", "value": "podsnos"}, []),
            ("intent-filter", {}, {}, [act("android.intent.action.MAIN"), act("android.intent.category.LAUNCHER")]),
        ]),
    ]),
])

def chunk(kind, header_extra, body):
    header = 8 + len(header_extra)
    return struct.pack("<HHI", kind, header, header + len(body)) + header_extra + body

def binary_xml(root):
    attr_names = sorted(IDS, key=IDS.get)
    strings = list(attr_names)
    def s(text):
        if text not in strings: strings.append(text)
        return strings.index(text)
    line = struct.pack("<iI", 1, 0xFFFFFFFF)
    def element(node):
        tag, plain, android, children = node
        attrs = []
        for key in sorted(android, key=IDS.get):      # система ждёт порядок по ID
            v = android[key]
            raw = 0xFFFFFFFF
            if isinstance(v, str): kind, data = 0x03, s(v); raw = data
            elif isinstance(v, bool): kind, data = 0x12, 0xFFFFFFFF if v else 0
            elif isinstance(v, Ref): kind, data = 0x01, int(v)
            elif isinstance(v, Hex): kind, data = 0x11, int(v)
            else: kind, data = 0x10, v
            attrs.append(struct.pack("<IIIHBBI", s(NS), s(key), raw, 8, 0, kind, data))
        for key, v in plain.items():
            attrs.append(struct.pack("<IIIHBBI", 0xFFFFFFFF, s(key), s(v), 8, 0, 0x03, s(v)))
        head = struct.pack("<IIHHHHHH", 0xFFFFFFFF, s(tag), 20, 20, len(attrs), 0, 0, 0)
        out = chunk(0x0102, line, head + b"".join(attrs))
        out += b"".join(element(c) for c in children)
        return out + chunk(0x0103, line, struct.pack("<II", 0xFFFFFFFF, s(tag)))
    ns = struct.pack("<II", s("android"), s(NS))
    body = chunk(0x0100, line, ns) + element(root) + chunk(0x0101, line, ns)
    data, offsets = b"", []
    for text in strings:
        offsets.append(len(data))
        u = text.encode("utf-16-le")
        data += struct.pack("<H", len(u) // 2) + u + b"\0\0"
    data += b"\0" * (-len(data) % 4)
    start = 28 + 4 * len(strings)
    pool = chunk(0x0001, struct.pack("<IIIII", len(strings), 0, 0, start, 0),
                 struct.pack(f"<{len(strings)}I", *offsets) + data)
    resmap = chunk(0x0180, b"", struct.pack(f"<{len(attr_names)}I", *(IDS[n] for n in attr_names)))
    return chunk(0x0003, b"", pool + resmap + body)

def load_key(path="debug-key.pem"):
    """Ключ сохраняется, чтобы новые версии ставились поверх старых."""
    if os.path.exists(path):
        pem = open(path, "rb").read()
        return serialization.load_pem_private_key(pem, None), x509.load_pem_x509_certificate(pem)
    key = rsa.generate_private_key(65537, 2048)
    name = x509.Name([x509.NameAttribute(NameOID.COMMON_NAME, "Pod Snos Debug")])
    now = datetime.datetime(2026, 1, 1)
    cert = (x509.CertificateBuilder().subject_name(name).issuer_name(name).public_key(key.public_key())
            .serial_number(x509.random_serial_number()).not_valid_before(now)
            .not_valid_after(now + datetime.timedelta(days=365 * 30)).sign(key, hashes.SHA256()))
    with open(path, "wb") as f:
        f.write(key.private_bytes(serialization.Encoding.PEM, serialization.PrivateFormat.PKCS8, serialization.NoEncryption()))
        f.write(cert.public_bytes(serialization.Encoding.PEM))
    return key, cert

def lp(b): return struct.pack("<I", len(b)) + b

def content_digest(sections):
    chunks = []
    for sec in sections:
        for i in range(0, len(sec), 1 << 20):
            c = sec[i:i + (1 << 20)]
            chunks.append(hashlib.sha256(b"\xa5" + struct.pack("<I", len(c)) + c).digest())
    return hashlib.sha256(b"\x5a" + struct.pack("<I", len(chunks)) + b"".join(chunks)).digest()

def sign(apk):
    key, cert = load_key()
    end = apk.rfind(b"PK\5\6")
    cd = struct.unpack_from("<I", apk, end + 16)[0]
    entries, central, eocd = apk[:cd], apk[cd:end], apk[end:]
    signed = (lp(lp(struct.pack("<I", 0x0103) + lp(content_digest([entries, central, eocd])))) +
              lp(lp(cert.public_bytes(serialization.Encoding.DER))) + lp(b""))
    signature = key.sign(signed, padding.PKCS1v15(), hashes.SHA256())
    public = key.public_key().public_bytes(serialization.Encoding.DER, serialization.PublicFormat.SubjectPublicKeyInfo)
    signer = lp(signed) + lp(lp(struct.pack("<I", 0x0103) + lp(signature))) + lp(public)
    value = lp(lp(signer))
    pair = struct.pack("<QI", 4 + len(value), 0x7109871a) + value
    size = struct.pack("<Q", len(pair) + 24)
    block = size + pair + size + b"APK Sig Block 42"
    eocd = eocd[:16] + struct.pack("<I", cd + len(block)) + eocd[20:]
    return entries + block + central + eocd

if __name__ == "__main__":
    library, out = sys.argv[1], sys.argv[2]
    buf = io.BytesIO()
    with zipfile.ZipFile(buf, "w") as z:
        for name, data in (("AndroidManifest.xml", binary_xml(MANIFEST)), ("lib/arm64-v8a/libpodsnos.so", open(library, "rb").read())):
            info = zipfile.ZipInfo(name, (2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            z.writestr(info, data)
    open(out, "wb").write(sign(buf.getvalue()))
