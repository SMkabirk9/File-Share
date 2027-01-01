"""Fetch the PDF engine that Filezy prints with. The file is checked against a fixed fingerprint."""
import hashlib, io, pathlib, urllib.request, zipfile
URL = "https://files.pythonhosted.org/packages/27/50/73023b28115d518e2e6a5b8f55e597bc6f64302bedc0fb80abb90fbe2e1c/pypdfium2-5.16.1-py3-none-win_amd64.whl"
SHA = "90e3484ee3eec10daddf2d1509e7d7bd06e845437b76941e870720633df13391"
data = urllib.request.urlopen(URL).read()
assert hashlib.sha256(data).hexdigest() == SHA, "the download is not the expected file"
z = zipfile.ZipFile(io.BytesIO(data))
out = pathlib.Path(__file__).parent / "pdfium"
out.mkdir(exist_ok=True)
(out / "pdfium.dll").write_bytes(z.read("pypdfium2_raw/pdfium.dll"))
(out / "LICENSE").write_bytes(b"\n\n".join(z.read(n) for n in z.namelist() if "/licenses/" in n and not n.endswith("/")))
print("pdfium ready")
