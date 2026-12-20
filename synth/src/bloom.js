import { clamp, ease } from './common.js'
import { brush } from './ink.js'

// Each outline compresses into the incoming control, punches past its rest
// size, then oscillates around constant area. Propagate impacts to neighbours.
export function prepare(items) {
  for (const a of items) {
    a.sign = Math.random() < 0.5 ? -1 : 1
    a.speed = 0.94 + 0.13 * Math.random()
    a.near = []
    for (const b of items) {
      if (a === b || a.el.contains(b.el) || b.el.contains(a.el)) continue
      const dx = a.mid[0] - b.mid[0],
        dy = a.mid[1] - b.mid[1],
        d = Math.hypot(dx, dy)
      if (d > 192) continue
      a.near.push({ x: dx / d, y: dy / d, push: 7 * Math.exp(-d / 129), start: b.pop + 42 + d * 0.21 })
    }
    // Vary the launch points along the actual perimeter, even on long keys.
    a.sparks = Array.from({ length: a.w > 120 ? 16 : 11 }, (_, i) => {
      const p =
        a.points[Math.floor(((i + Math.random() * 0.69) / (a.w > 120 ? 16 : 11)) * (a.points.length - 16))]
      const x = p[0] - a.mid[0],
        y = p[1] - a.mid[1]
      const theta = Math.atan2(y / a.h, x / a.w) + Math.random() * 0.29 - 0.145
      return {
        x,
        y,
        dx: Math.cos(theta),
        dy: Math.sin(theta),
        l: 10 + Math.random() * 14,
        delay: Math.random() * 0.052,
        r: 1.4 + Math.random() * 1.1,
      }
    })
  }
}
export function shape(it, ms) {
  const u = (ms - it.pop) * 0.001 * it.speed
  let x = 0,
    y = 0
  for (const n of it.near) {
    const v = (ms - n.start) * 0.001
    if (v < 0 || v > 0.48) continue
    const d = n.push * Math.sin(27 * v) * Math.exp(-8 * v)
    x += d * n.x
    y += d * n.y
  }
  const preload = ease((u + 0.13) / 0.13)
  const t = Math.max(0, u)
  const press = preload * (1 - ease(t / 0.089))
  const kick = Math.sin(29 * t) * Math.exp(-6.9 * t)
  const air = Math.sin(20 * t) * Math.exp(-6.8 * t)
  const bounce = 1 - 0.19 * press + 0.192 * air
  const squish = 1 + 0.161 * press - 0.263 * kick
  const sx = bounce * squish,
    sy = bounce / squish
  const r = it.sign * (0.033 * press - 0.076 * kick)
  y += Math.min(11, it.h * 0.15) * press - 14 * air
  return { u, x, y, sx, sy, r }
}
export function outline(pen, it, ms) {
  let { x, y, sx, sy, r, u } = shape(it, ms)
  pen.save()
  pen.translate((it.mid[0] + x) * 2, (it.mid[1] + y) * 2)
  pen.rotate(r)
  pen.scale(sx, sy)
  pen.globalAlpha = 1 - ease((u - 0.044) / 0.081)
  pen.drawImage(it.tile, (it.l - it.mid[0]) * 2, (it.top - it.mid[1]) * 2)
  pen.restore()
}
export function inflate(pen, it, ms) {
  const { x, y, sx, sy, r, u } = shape(it, ms)
  const el = it.el
  const inside = el.hasAttribute('data-voicing')
  const fill = ease(u / 0.116)
  if (inside) {
    el.parentNode.style.setProperty('--pill', ease(u / 0.046))
    el.parentNode.style.setProperty('--pop', 0.23 + 0.77 * fill * sy)
  }
  el.style.opacity = String(ease(u / 0.036))
  el.style.transform = 'translate(' + x + 'px,' + y + 'px) rotate(' + r + 'rad) scale(' + sx + ',' + sy + ')'
  el.style.clipPath =
    fill === 1
      ? ''
      : 'ellipse(' +
        (11 + 64 * fill) +
        '% ' +
        (18 + 59 * fill) +
        '% at ' +
        (50 + it.sign * 11 * (1 - fill)) +
        '% 54%)'
  if (!inside && !it.dial) {
    const tension = Math.sin(u * 23) * Math.exp(-6.5 * u)
    el.style.borderRadius =
      u > 0.63
        ? ''
        : it.border + Math.max(0, tension) * 18 + 'px / ' + (it.border + Math.max(0, tension) * 33) + 'px'
  }
  if (u < 0.055 || u > 0.446) return
  const { line, dab } = brush(pen, 14)
  for (const p of it.sparks) {
    const t = (u - 0.055 - p.delay) / 0.32
    if (t < 0 || t > 1) continue
    const fade = 1 - ease((t - 0.37) / 0.63),
      d = (1 - (1 - t) ** 3) * p.l
    const head = 3 + d + Math.sin(t * Math.PI) * 4
    const l = Math.sin(Math.PI * t ** 0.56) * p.l * 0.52
    const px = (it.mid[0] + x + p.x + p.dx * head) * 2
    const py = (it.mid[1] + y + p.y + p.dy * head + 15 * t * t) * 2
    if (p.r < 1.83) dab(px, py, 2.35, fade)
    else line(px, py, px - p.dx * l * 2, py - p.dy * l * 2, p.r, fade)
  }
  pen.globalAlpha = 1
}
