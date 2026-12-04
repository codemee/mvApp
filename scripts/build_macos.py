# /// script
# requires-python = ">=3.10"
# dependencies = ["pillow"]
# ///
"""在 macOS 上建置 mvApp.app 與 DMG。

用法：uv run scripts/build_macos.py

- 以 `cargo build --release` 編出目前架構（Apple Silicon 或 Intel）的執行檔；
- 由 assets/icon-macos.png 產生 .icns，放進 bundle 的 Resources；Dock 與 Finder 的圖示
  完全由 bundle 內的 .icns 決定，程式執行時不會改寫（也不會因為有沒有在執行而變更）；
- 以 ad-hoc 簽章並驗證，最後包成 dist/macos/mvApp-<版本>-<架構>.dmg。
"""
import platform
import plistlib
import shutil
import subprocess
import sys
import tomllib
from pathlib import Path

from PIL import Image

ROOT = Path(__file__).resolve().parents[1]
OUT = ROOT / "dist" / "macos"
BUNDLE_ID = "io.github.codemee.mvapp"
# 需與 src/i18n.rs 的 APP_NAME 一致
DISPLAY_NAME = "mvApp-應用程式歸位器"


def run(*args, **kw):
    print("+", " ".join(map(str, args)), flush=True)
    subprocess.run([str(a) for a in args], check=True, cwd=ROOT, **kw)


def main():
    if sys.platform != "darwin":
        raise SystemExit("請在 macOS 上執行。")
    version = tomllib.loads((ROOT / "Cargo.toml").read_text(encoding="utf-8"))["package"]["version"]
    arch = {"arm64": "arm64", "x86_64": "x86_64"}.get(platform.machine(), platform.machine())

    run("cargo", "build", "--release")

    app = OUT / "mvApp.app"
    if app.exists():
        shutil.rmtree(app)
    (app / "Contents" / "MacOS").mkdir(parents=True)
    (app / "Contents" / "Resources").mkdir(parents=True)
    shutil.copy2(ROOT / "target" / "release" / "mvapp", app / "Contents" / "MacOS" / "mvapp")

    with Image.open(ROOT / "assets" / "icon-macos.png") as icon:
        icon.save(app / "Contents" / "Resources" / "mvapp.icns")

    info = {
        "CFBundleExecutable": "mvapp",
        "CFBundleIdentifier": BUNDLE_ID,
        "CFBundleName": "mvApp",
        "CFBundleDisplayName": DISPLAY_NAME,
        "CFBundleIconFile": "mvapp",
        "CFBundlePackageType": "APPL",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "CFBundleDevelopmentRegion": "zh_TW",
        "CFBundleLocalizations": ["zh_TW", "en"],
        "LSMinimumSystemVersion": "11.0",
        "NSHighResolutionCapable": True,
        # 啟動時只有選單列圖示；顯示視窗時才由程式切成一般 App 並出現在 Dock（見 src/mac/window.rs）
        "LSUIElement": True,
        "NSPrincipalClass": "NSApplication",
        "LSApplicationCategoryType": "public.app-category.utilities",
    }
    with open(app / "Contents" / "Info.plist", "wb") as f:
        plistlib.dump(info, f)

    run("codesign", "--force", "--deep", "--sign", "-", app)
    run("codesign", "--verify", "--deep", "--strict", app)

    staging = OUT / "dmg"
    if staging.exists():
        shutil.rmtree(staging)
    staging.mkdir()
    run("ditto", app, staging / "mvApp.app")
    shutil.copy2(ROOT / "LICENSE", staging / "LICENSE.txt")
    (staging / "Applications").symlink_to("/Applications", target_is_directory=True)
    dmg = OUT / f"mvApp-{version}-macos-{arch}.dmg"
    dmg.unlink(missing_ok=True)
    run("hdiutil", "create", "-ov", "-format", "UDZO", "-volname", "mvApp", "-srcfolder", staging, dmg)
    run("hdiutil", "verify", dmg)
    print("完成：", dmg)


if __name__ == "__main__":
    main()
