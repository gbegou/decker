"""Makes the icons of decker Write, Stage and Talk from the drawings of branding/.

Run it from anywhere, after decker_logo.py has written the drawings:

    python3 branding/decker_logo.py branding
    python3 branding/install_icons.py

It needs `npm ci` done in kit/apps, and the Chromium of Playwright (`npx playwright install
chromium` there, or the path of one in DECKER_CHROMIUM). It draws the SVG files with Chromium,
has `tauri icon` make the other formats, and writes in kit/crates/decker/icons/{write,stage,talk}/,
the same files three times: the program (its windows) and the installers (the menus, the
taskbar, the disk image) take them there.

decker Library has icons of its own, which this script leaves alone: only the pictures are kept.
"""
import base64
import json
import os
import pathlib
import shutil
import struct
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
BRAND = ROOT / "branding"
# Where npm's packages are: Playwright and Tauri's command line.
FRONT_END = ROOT / "kit" / "apps"
ICONS = ROOT / "kit" / "crates" / "decker" / "icons"
APPS = ["write", "stage", "talk"]

DETAILED = BRAND / "decker_icon.svg"
SIMPLIFIED = BRAND / "decker_icon_small.svg"
# The sizes drawn from the simplified icon (taskbar, title bar, small views), and those from the
# detailed one, too busy when small. All of them are in the .ico file.
SMALL_SIZES = [16, 20, 24, 32, 40, 48, 64]
LARGE_SIZES = [128, 256]


def rasterize(svg: pathlib.Path, png: pathlib.Path, size: int) -> None:
    """Draws an SVG at size x size on a transparent background."""
    data = base64.b64encode(svg.read_bytes()).decode()
    page = (
        '<html><body style="margin:0;background:transparent">'
        f'<img src="data:image/svg+xml;base64,{data}" width="{size}" height="{size}"></body></html>'
    )
    script = f"""
const {{ chromium }} = require("playwright");
(async () => {{
  const browser = await chromium.launch({{ executablePath: process.env.DECKER_CHROMIUM || undefined }});
  const page = await browser.newPage({{ viewport: {{ width: {size}, height: {size} }}, deviceScaleFactor: 1 }});
  await page.setContent({json.dumps(page)});
  await page.waitForTimeout(200);
  const clip = {{ x: 0, y: 0, width: {size}, height: {size} }};
  await page.screenshot({{ path: {json.dumps(str(png))}, omitBackground: true, clip }});
  await browser.close();
}})();
"""
    subprocess.run(["node", "-e", script], check=True, cwd=FRONT_END)


def write_ico(pngs: list[pathlib.Path], ico: pathlib.Path) -> None:
    """Writes an .ico file that holds PNG pictures, one for each size, as Windows reads it."""
    pictures = [path.read_bytes() for path in pngs]
    header = struct.pack("<HHH", 0, 1, len(pictures))
    entries = b""
    offset = len(header) + 16 * len(pictures)
    for picture in pictures:
        # A PNG says its width and height at bytes 16 to 24. 256 is written 0 in an .ico.
        width, height = struct.unpack(">II", picture[16:24])
        entries += struct.pack("<BBBBHHII", width % 256, height % 256, 0, 0, 1, 32, len(picture), offset)
        offset += len(picture)
    ico.write_bytes(header + entries + b"".join(pictures))


def make(folder: pathlib.Path) -> dict[str, pathlib.Path]:
    """Makes the files of an app's icon in a folder. Gives each by the name it is installed under."""
    big = folder / "detailed.png"
    rasterize(DETAILED, big, 1024)
    # Tauri draws every size from the detailed icon: its large ones are kept.
    made = folder / "tauri"
    tauri = FRONT_END / "node_modules" / "@tauri-apps" / "cli" / "tauri.js"
    command = ["node", str(tauri), "icon", str(big), "-o", str(made)]
    ended = subprocess.run(command, cwd=FRONT_END, capture_output=True, text=True)
    if ended.returncode != 0:
        raise SystemExit(ended.stderr)
    sized = {}
    for size in SMALL_SIZES + LARGE_SIZES:
        sized[size] = folder / f"{size}.png"
        rasterize(SIMPLIFIED if size in SMALL_SIZES else DETAILED, sized[size], size)
    write_ico(list(sized.values()), folder / "icon.ico")
    return {
        "32x32.png": sized[32],
        "64x64.png": sized[64],
        "taskbar.png": sized[64],
        "icon.ico": folder / "icon.ico",
        **{name: made / name for name in ["128x128.png", "128x128@2x.png", "icon.icns", "icon.png"]},
    }


def main() -> int:
    missing = [drawing.name for drawing in (DETAILED, SIMPLIFIED) if not drawing.is_file()]
    if missing:
        print("missing in branding/: " + ", ".join(missing) + " (run decker_logo.py first)", file=sys.stderr)
        return 1
    with tempfile.TemporaryDirectory() as folder:
        files = make(pathlib.Path(folder))
        for app in APPS:
            for name, made in files.items():
                shutil.copy(made, ICONS / app / name)
            print(f"icons written to {os.path.relpath(ICONS / app)}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
