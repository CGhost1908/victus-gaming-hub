"""Builds the Microsoft Store package from a release build.

The Store signs it. Without --publisher the package is an unsigned test build,
installable with `Add-AppxPackage -AllowUnsigned` from an elevated shell.
Run from the project root:
    cargo build --release --features store --target-dir target/store
    python tools/make_msix.py
"""

import argparse
import re
import shutil
import subprocess
from pathlib import Path

from make_assets import THEMES, hexagon

ROOT = Path(__file__).resolve().parent.parent
# Windows accepts an unsigned package only from a publisher carrying this OID.
TEST_PUBLISHER = "CN=CGhost1908, OID.2.25.311729368913984317654407730594956997722=1"
LOGOS = {"StoreLogo": 50, "Square44x44Logo": 44, "Square150x150Logo": 150}


def newest_makeappx() -> Path:
    kits = Path(r"C:\Program Files (x86)\Windows Kits\10\bin")
    found = sorted(kits.glob("10.*/x64/makeappx.exe"))
    if not found:
        raise SystemExit("makeappx.exe not found: install the Windows SDK")
    return found[-1]


def version() -> str:
    text = (ROOT / "Cargo.toml").read_text(encoding="utf-8")
    # The Store requires a fourth part of zero.
    return re.search(r'^version = "([^"]+)"', text, re.MULTILINE).group(1) + ".0"


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--exe", default="target/store/release/victushub.exe")
    parser.add_argument("--name", default="CGhost1908.HubTest")
    parser.add_argument("--title", default="Amber Gaming Hub")
    parser.add_argument("--publisher", default=TEST_PUBLISHER)
    args = parser.parse_args()

    layout = ROOT / "target" / "msix" / "layout"
    shutil.rmtree(layout, ignore_errors=True)
    (layout / "Assets").mkdir(parents=True)
    shutil.copy(ROOT / args.exe, layout / "victushub.exe")
    for name, size in LOGOS.items():
        hexagon(size, THEMES["fire"]).save(layout / "Assets" / f"{name}.png", optimize=True)

    manifest = (ROOT / "msix" / "AppxManifest.xml").read_text(encoding="utf-8")
    values = {"NAME": args.name, "PUBLISHER": args.publisher, "TITLE": args.title, "VERSION": version()}
    for key, value in values.items():
        manifest = manifest.replace(f"@{key}@", value)
    (layout / "AppxManifest.xml").write_text(manifest, encoding="utf-8")

    package = ROOT / "target" / "msix" / f"{args.name}_{version()}_x64.msix"
    subprocess.run([newest_makeappx(), "pack", "/o", "/d", layout, "/p", package], check=True)
    print(package)


if __name__ == "__main__":
    main()
