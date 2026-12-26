import re
import sys
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

import numpy as np
from PIL import Image
from scipy.ndimage import binary_erosion

STEP = 2
SPAN = 1080 // STEP
COLOR_LITERAL = re.compile(r"(?:\.base|paint)\(0x([0-9a-fA-F]{6})")
PURE = 0.75
CORE = 2
FEWEST = 300
BRIGHTNESS = (0.6, 1.6)
TINT = (0.75, 1.35)
FLOOR = 0.006
TRUST = 0.8
LUMINANCE = np.array([0.2126, 0.7152, 0.0722])


def decode(channel):
    return np.where(channel <= 0.04045, channel / 12.92, ((channel + 0.055) / 1.055) ** 2.4)


def encode(channel):
    channel = np.clip(channel, 0, 1)
    return np.where(channel <= 0.0031308, channel * 12.92, 1.055 * channel ** (1 / 2.4) - 0.055)


def load_linear(path):
    pixels = decode(np.asarray(Image.open(path).convert("RGB")) / 255.0)
    return pixels.reshape(SPAN, STEP, SPAN, STEP, 3).mean((1, 3)).reshape(-1, 3)


def find_function(source, name):
    start = source.index(f"pub fn {name.replace('-', '_')}()")
    end = source.find("\npub fn ", start)
    return start, len(source) if end < 0 else end


def fit(name, source, folders):
    references, renders, raw = folders
    start, end = find_function(source, name)
    literals = list(COLOR_LITERAL.finditer(source, start, end))
    weights = np.fromfile(raw / f"{name}.f32", "<f4").reshape(SPAN * SPAN, -1)
    assert weights.shape[1] == len(literals), f"{name}: {weights.shape[1]} layers, {len(literals)} literals"
    colors = decode(np.array([[int(m[1][i : i + 2], 16) for i in (0, 2, 4)] for m in literals]) / 255.0)
    reference, render = load_linear(references / f"{name}.png"), load_linear(renders / f"{name}.png")
    lit = reference.max(1) > 0.0008
    for index in range(len(literals)):
        patch = (weights[:, index] > PURE).reshape(SPAN, SPAN)
        pure = binary_erosion(patch, iterations=CORE).ravel() & lit
        if pure.sum() < FEWEST:
            continue
        wanted, seen = np.median(reference[pure], 0), np.median(render[pure], 0)
        brightness = (wanted @ LUMINANCE + FLOOR) / (seen @ LUMINANCE + FLOOR)
        tint = (wanted + FLOOR) / (seen + FLOOR) / brightness
        colors[index] *= (np.clip(brightness, *BRIGHTNESS) * np.clip(tint, *TINT)) ** TRUST
    inside = (weights.sum(1) > 0.98) & lit
    gap = (encode(render[inside]).mean(0) - encode(reference[inside]).mean(0)) * 255
    spread = encode(render[inside] @ LUMINANCE).std() / encode(reference[inside] @ LUMINANCE).std()
    codes = ["".join(f"{round(v * 255):02x}" for v in encode(color)) for color in colors]
    return name, [(m.start(1), m.end(1), code) for m, code in zip(literals, codes)], (gap, spread)


def main():
    folders = [Path(argument) for argument in sys.argv[1:4]]
    root = Path(__file__).resolve().parent.parent / "src" / "species"
    names = {path.stem for path in folders[2].glob("*.f32")}
    for path in sorted(root.glob("*.rs")):
        source = path.read_text()
        owned = sorted(n for n in names if f"pub fn {n.replace('-', '_')}()" in source)
        with ThreadPoolExecutor(6) as pool:
            results = list(pool.map(lambda n: fit(n, source, folders), owned))
        for start, end, code in sorted((edit for _, edits, _ in results for edit in edits), reverse=True):
            source = source[:start] + code + source[end:]
        path.write_text(source)
        for name, _, (gap, spread) in results:
            print(f"{name:26s} before this pass: colour {np.round(gap).astype(int)}, contrast x{spread:.2f}")


if __name__ == "__main__":
    main()
