# SPDX-License-Identifier: MIT
"""Optional tile palette optimizer for the three 320x96 backdrops."""

import numpy as np
from PIL import Image

im = Image.open("artwork/horizons.png").convert("RGB")
out = Image.new("P", (320, 288))
allcolors = []


def palette(pixels):
    # K-means training using centre seeds from median-cut.
    sample = Image.fromarray(pixels.astype(np.uint8).reshape(1, -1, 3))
    pal = np.array(sample.quantize(15).getpalette()[:45]).reshape(15, 3).astype(float)
    for _ in range(6):
        diff = pixels[:, None, :] - pal[None, :, :]
        idx = (diff**2 @ [1, 1.4, 0.9]).argmin(axis=1)
        for j in range(15):
            if np.any(idx == j):
                pal[j] = np.mean(pixels[idx == j], axis=0)
    return pal


for i in range(3):
    src = (
        np.array(im, dtype=float)[i * 96 : i * 96 + 96]
        .reshape(12, 8, 40, 8, 3)
        .transpose(0, 2, 1, 3, 4)
        .reshape(480, 64, 3)
    )
    # Seed with four clusters of tiles, then reassign by reconstruction error.
    features = np.hstack([src.mean(axis=1), src.std(axis=1)])
    centers = features[[55, 313, 191, 460]]
    for _ in range(12):
        assigned = ((features[:, None, :] - centers) ** 2).sum(axis=-1).argmin(axis=-1)
        centers = np.array([features[assigned == j].mean(axis=0) for j in range(4)])
    for _ in range(9):
        pals = [palette(src[assigned == j].reshape(-1, 3)) for j in range(4)]
        diff = src[:, :, None, None, :] - np.array(pals)
        err = diff**2 @ [1, 1.4, 0.9]
        assigned = err.min(axis=3).sum(axis=1).argmin(axis=1)
    # Encode each 8x8 tile in one group of 16 colours.
    indices = err[np.arange(480), :, assigned, :].argmin(axis=2)
    indices += assigned[:, None] * 16 + 1 + i * 64
    a = indices.reshape(12, 40, 8, 8).transpose(0, 2, 1, 3).reshape(96, 320)
    out.paste(Image.fromarray(a.astype(np.uint8)), (0, 96 * i))
    for pal in pals:
        allcolors.extend([0] * 3 + pal.round().astype(int).flatten().tolist())
out.putpalette(allcolors)
out.save("artwork/routes.png", optimize=True)
