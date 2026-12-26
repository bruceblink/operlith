#!/usr/bin/env python3
"""Render the application SVG into a Windows ICO using macOS sips."""

from pathlib import Path
import struct
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parent
SIZES = (16, 24, 32, 48, 64, 128, 256)


def main() -> None:
    images = []
    with tempfile.TemporaryDirectory(prefix="operlith-icon-") as directory:
        for size in SIZES:
            output = Path(directory) / f"{size}.png"
            subprocess.run(
                ["/usr/bin/sips", "-s", "format", "png", "-Z", str(size),
                 str(ROOT / "operlith.svg"), "--out", str(output)],
                check=True, stdout=subprocess.DEVNULL,
            )
            image = output.read_bytes()
            if (image[:8] != b"\x89PNG\r\n\x1a\n" or image[12:16] != b"IHDR"
                    or struct.unpack_from(">II", image, 16) != (size, size)
                    or image[24:26] != b"\x08\x06"):
                raise ValueError(f"sips did not produce an RGBA PNG at {size}px")
            images.append(image)

    offset = 6 + 16 * len(images)
    directory = bytearray(struct.pack("<HHH", 0, 1, len(images)))
    for size, image in zip(SIZES, images):
        dimension = size if size < 256 else 0
        directory.extend(struct.pack("<BBBBHHII", dimension, dimension, 0, 0, 1, 32,
                                     len(image), offset))
        offset += len(image)
    (ROOT / "operlith.ico").write_bytes(directory + b"".join(images))


if __name__ == "__main__":
    main()
