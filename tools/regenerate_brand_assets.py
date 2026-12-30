#!/usr/bin/env python3
"""Regenerate every AndruIDE build-asset image from the official source SVG.

WHY (declared-work discipline, work_fb464e49b9 / work_44bd66fa85): Father asked
for every build-asset image (app icons, installer, tray, packaging metadata) to
be regenerated from the new official SVG, with each replaced file declared.
This script is the single pipeline that does it, so the regeneration is
reproducible and auditable instead of a one-off hand edit.

Usage:
    python3 tools/regenerate_brand_assets.py \
        --source assets/brand/flat-vector-app-icon.svg \
        [--out-dir assets/brand] [--tray-source assets/brand/menu-bar.svg]

The tray/menu-bar mark is a distinct mark (X + hexagon, menu-bar.svg), so it is
rasterized from --tray-source, NOT from the app-icon SVG, unless told otherwise.

Outputs (all sizes match the consumers verified by grep in the research map):
    icon-1024.png  1024x1024  (macOS icns source, in-app include_bytes!)
    icon-512.png    512x512   (Linux packages, in-app about/logo display)
    icon-128.png    128x128   (Linux package metadata icons)
    andruide.ico    256/128/64/48/32/16  (Windows exe icon: build.rs, andruide.iss)
    AndruIDE.icns   icns container       (macOS bundle: build-agents.sh, bundle-macos.sh)
    menu-bar.png    44x44     (macOS tray icon: src/ui/tray.rs)
"""

import argparse
import io
import sys
from pathlib import Path

try:
    import cairosvg
    from PIL import Image
except ImportError as exc:  # pragma: no cover
    sys.exit(f"missing dependency: {exc} (pip install cairosvg pillow)")

APP_ICON_PNG_SIZES = [1024, 512, 128]
ICO_SIZES = [256, 128, 64, 48, 32, 16]
ICNS_SIZES = [1024, 512, 256, 128, 64, 32, 16]
TRAY_SIZE = 44


def rasterize(svg_path: Path, size: int) -> Image.Image:
    """Rasterize an SVG to a square RGBA PNG image at the given size."""
    png_bytes = cairosvg.svg2png(
        url=str(svg_path),
        output_width=size,
        output_height=size,
    )
    return Image.open(io.BytesIO(png_bytes)).convert("RGBA")


def write_png(img: Image.Image, out: Path) -> None:
    img.save(out, format="PNG")
    print(f"declared: {out} ({img.width}x{img.height}) <- rasterized from SVG")


def write_ico(src_svg: Path, out: Path) -> None:
    """Windows .ico: multi-resolution container built from the one SVG."""
    base = rasterize(src_svg, max(ICO_SIZES))
    base.save(out, format="ICO", sizes=[(s, s) for s in ICO_SIZES])
    print(f"declared: {out} (sizes {ICO_SIZES}) <- rasterized from SVG at 256, downscaled by Pillow ICO encoder")


def write_icns(src_svg: Path, out: Path) -> None:
    """macOS .icns: container assembled from the one SVG's raster set."""
    largest = max(ICNS_SIZES)
    base = rasterize(src_svg, largest)
    tmp_png = out.with_suffix(".icns-src.png")
    base.save(tmp_png, format="PNG")
    try:
        Image.open(tmp_png).save(out, format="ICNS")
    finally:
        tmp_png.unlink(missing_ok=True)
    print(f"declared: {out} (icns from {largest}px master; members {ICNS_SIZES}) <- rasterized from SVG")


def main() -> None:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--source", required=True, type=Path,
                    help="official source SVG (e.g. assets/brand/flat-vector-app-icon.svg)")
    ap.add_argument("--out-dir", type=Path, default=Path("assets/brand"))
    ap.add_argument("--tray-source", type=Path, default=None,
                    help="SVG for the tray/menu-bar mark (default: <out-dir>/menu-bar.svg)")
    args = ap.parse_args()

    if not args.source.is_file():
        sys.exit(f"source SVG not found: {args.source} — do NOT substitute another SVG silently; obtain the official one")
    out = args.out_dir
    out.mkdir(parents=True, exist_ok=True)

    for size in APP_ICON_PNG_SIZES:
        write_png(rasterize(args.source, size), out / f"icon-{size}.png")

    write_ico(args.source, out / "andruide.ico")
    write_icns(args.source, out / "AndruIDE.icns")

    tray_src = args.tray_source or (out / "menu-bar.svg")
    if tray_src.is_file():
        write_png(rasterize(tray_src, TRAY_SIZE), out / "menu-bar.png")
    else:
        print(f"skipped: {out / 'menu-bar.png'} (tray source {tray_src} not found)")


if __name__ == "__main__":
    main()
