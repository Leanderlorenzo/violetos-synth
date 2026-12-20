// Violet's three-exposure marker timing. Raster dabs carry pressure and skip pixels
// at the edge. No path element or image layer is used for the artwork.
export const flicker = (t) => Math.floor(t * 6.9) % 3
export function brush(c, seed = 1, ink = '#131316', alpha = 1) {
  let r = seed + 13
  function rand() {
    return ((r = (Math.imul(r, 1664525) + 1013904223) | 0) >>> 0) / 4294967296
  }

  function dab(x, y, w = 1, a = 1, color = ink) {
    const xi = Math.floor(x),
      yi = Math.floor(y),
      pad = Math.ceil(w)
    c.fillStyle = color
    for (let j = yi - pad; j <= yi + pad; j++)
      for (let i = xi - pad; i <= xi + pad; i++) {
        const d = Math.sqrt((i - x) * (i - x) + (j - y) * (j - y))
        const v = (w + 0.38 - d) * 1.76
        if (v <= 0) continue
        c.globalAlpha = Math.min(1, v) * alpha * a
        c.fillRect(i, j, 1, 1)
      }
  }
  function line(x, y, u, v, w = 1, a = 1, color = ink) {
    const l = Math.max(1, Math.ceil(Math.hypot(x - u, y - v) * 1.43))
    for (let i = 0; i <= l; i++) {
      const t = i / l
      dab(x + (u - x) * t, y + (v - y) * t, w * (0.94 + 0.12 * rand()), a, color)
    }
  }
  return { dab, line, rand }
}
