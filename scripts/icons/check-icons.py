#!/usr/bin/env python3
"""Validate the branded icon inputs used by the existing desktop packagers."""
from pathlib import Path
import struct
import sys
import re
import xml.etree.ElementTree as ET

ROOT = Path(__file__).resolve().parent
SVG_NS = "{http://www.w3.org/2000/svg}"
REQUIRED = {16, 24, 32, 48, 64, 128, 256}


def check_svg(path: Path) -> None:
    root = ET.parse(path).getroot()
    if root.tag != f"{SVG_NS}svg" or root.get("viewBox") != "0 0 1024 1024":
        raise ValueError(f"{path.name}: expected scalable square SVG")
    for element in root.iter():
        if element.tag in (f"{SVG_NS}script", f"{SVG_NS}foreignObject"):
            raise ValueError(f"{path.name}: active or foreign content is forbidden")
        for name, value in element.attrib.items():
            if name.endswith("href") and not value.startswith("#"):
                raise ValueError(f"{path.name}: external reference is forbidden")


def check_ico(path: Path) -> None:
    data = path.read_bytes()
    if len(data) < 6:
        raise ValueError("ICO header is truncated")
    reserved, kind, count = struct.unpack_from("<HHH", data)
    if (reserved, kind, count) != (0, 1, len(REQUIRED)):
        raise ValueError("ICO does not contain the seven supported sizes")
    end = 6 + 16 * count
    sizes = set()
    extents = []
    if end > len(data):
        raise ValueError("ICO directory is truncated")
    for index in range(count):
        w, h, colors, flags, planes, depth, length, offset = struct.unpack_from(
            "<BBBBHHII", data, 6 + index * 16
        )
        w, h = w or 256, h or 256
        if (
            w != h or w not in REQUIRED or w in sizes
            or (colors, flags, planes, depth) != (0, 0, 1, 32)
            or offset < end or length < 33 or offset + length > len(data)
        ):
            raise ValueError(f"invalid ICO entry at index {index}")
        png = data[offset:offset + length]
        if (
            png[:8] != b"\x89PNG\r\n\x1a\n"
            or png[12:16] != b"IHDR"
            or struct.unpack_from(">II", png, 16) != (w, h)
            or png[24:26] != b"\x08\x06"
        ):
            raise ValueError(f"ICO entry {w}px is not a matching RGBA PNG")
        sizes.add(w)
        extents.append((offset, offset + length))
    extents.sort()
    if any(a[1] > b[0] for a, b in zip(extents, extents[1:])):
        raise ValueError("ICO entry byte ranges overlap")
    if sizes != REQUIRED:
        raise ValueError(f"missing required ICO sizes: {REQUIRED - sizes}")


def check_prototype_mark() -> None:
    """Keep the app tile and header mark aligned with the approved prototype."""
    prototype = (ROOT.parent.parent / "docs/prototypes/operlith-v0.5/Operlith-V0.5-Interactive.html").read_text(encoding="utf-8")
    match = re.search(r'<svg class="brand-icon"[^>]*>(.*?)</svg>', prototype, re.DOTALL)
    if not match:
        raise ValueError("prototype brand mark not found")
    mark = ET.fromstring(f"<svg>{match.group(1)}</svg>")
    expected = [node.attrib for node in mark.findall("path")]
    if len(expected) != 2:
        raise ValueError("prototype brand mark must contain two paths")
    for name in ("operlith-mark-dark.svg", "operlith.svg"):
        root = ET.parse(ROOT / name).getroot()
        paths = [node.attrib for node in root.findall(f"{SVG_NS}path")]
        if paths != expected:
            raise ValueError(f"{name}: paths or colors differ from the prototype")
    tile = ET.parse(ROOT / "operlith.svg").getroot().find(f"{SVG_NS}rect")
    if tile is None or tile.get("fill") != "#142C2E":
        raise ValueError("application tile must use the prototype header background")


def main() -> None:
    for name in ("operlith.svg", "operlith-mark-light.svg", "operlith-mark-dark.svg"):
        check_svg(ROOT / name)
    check_ico(ROOT / "operlith.ico")
    check_prototype_mark()
    print("Operlith scalable icon sources and seven ICO sizes verified.")


if __name__ == "__main__":
    try:
        main()
    except (OSError, ValueError, ET.ParseError) as error:
        sys.exit(f"icon validation failed: {error}")
