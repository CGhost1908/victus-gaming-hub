"""Builds the Microsoft Store package: the exe, then the .msix around it.

The Store signs the package, so it is uploaded as it comes out of here. With
--test it gets another identity and can be installed unsigned, from an elevated
shell, with `Add-AppxPackage -AllowUnsigned`.
Run from the project root: python tools/make_msix.py
"""

import argparse
import os
import re
import shutil
import subprocess
from pathlib import Path

from make_assets import THEMES, hexagon

ROOT = Path(__file__).resolve().parent.parent
# The identity Partner Center gave the reserved name.
STORE = ("ErenBat.AmberGamingHub", "CN=968B9B7C-0A7B-4AF5-8634-A7B332AFDD05")
# Windows accepts an unsigned package only from a publisher carrying this OID.
TEST = ("CGhost1908.HubTest", "CN=CGhost1908, OID.2.25.311729368913984317654407730594956997722=1")
PUBLISHER_NAME = "Eren Batı"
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


def build_exe() -> Path:
    """A release build without this machine's folder names inside."""
    target = ROOT / "target" / "store"
    # RUSTFLAGS replaces the flags in .cargo/config.toml, so crt-static is repeated.
    flags = ["-C", "target-feature=+crt-static", "--remap-path-prefix", f"{Path.home()}=."]
    env = dict(os.environ, CARGO_ENCODED_RUSTFLAGS="\x1f".join(flags))
    command = ["cargo", "build", "--release", "--locked", "--features", "store", "--target-dir", target]
    subprocess.run(command, cwd=ROOT, env=env, check=True)
    exe = target / "release" / "victushub.exe"
    if str(Path.home()).encode() in exe.read_bytes():
        raise SystemExit(f"{exe} still contains the home folder path")
    return exe


def main() -> None:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--test", action="store_true", help="unsigned package for this machine")
    args = parser.parse_args()
    identity, publisher = TEST if args.test else STORE
    exe = build_exe()

    layout = ROOT / "target" / "msix" / "layout"
    shutil.rmtree(layout, ignore_errors=True)
    (layout / "Assets").mkdir(parents=True)
    shutil.copy(exe, layout / "victushub.exe")
    for logo, size in LOGOS.items():
        hexagon(size, THEMES["fire"]).save(layout / "Assets" / f"{logo}.png", optimize=True)

    manifest = (ROOT / "msix" / "AppxManifest.xml").read_text(encoding="utf-8")
    values = {
        "NAME": identity,
        "PUBLISHER": publisher,
        "DISPLAY": PUBLISHER_NAME,
        "TITLE": "Amber Gaming Hub",
        "VERSION": version(),
    }
    for key, value in values.items():
        manifest = manifest.replace(f"@{key}@", value)
    (layout / "AppxManifest.xml").write_text(manifest, encoding="utf-8")

    package = ROOT / "target" / "msix" / f"{identity}_{version()}_x64.msix"
    subprocess.run([newest_makeappx(), "pack", "/o", "/d", layout, "/p", package], check=True)
    print(package)


if __name__ == "__main__":
    main()
