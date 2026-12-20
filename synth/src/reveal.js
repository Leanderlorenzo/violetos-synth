import { prepare, outline, inflate } from './bloom.js'
import { synth } from './studio/synth.js'
import { robot } from './robot.js'
import { app, $, read, write, clamp, ease, reduced, tone, friction, buzz, hit, sheet } from './common.js'
import { brush } from './ink.js'
const selectors = [
  '[data-new]',
  '[data-save]',
  '.sy-voicing',
  '.sy-voicing [aria-pressed=true]',
  '.sy-glass',
  '.sy-dials [data-n]',
  '.sy-bank button',
  '.sy-keys button',
]
function perimeter(x, y, w, h, r, seed) {
  let pts = []
  // Corners are timed by distance. The wrist runs a little past the start
  // and eases up on the second pass at the join.
  let s = 0,
    angle = seed * 117
  const push = (a, b) => {
    let u = 0.84 * Math.sin(s * 0.062 + angle) + 0.36 * Math.sin(s * 0.206) + 0.15 * Math.sin(2 * s + angle)
    let v = 0.69 * Math.sin(s * 0.095 + angle) + 0.33 * Math.sin(s * 0.191 + 1.5) + 0.138 * Math.cos(1.7 * s)
    pts.push([a + u, b + v])
    s++
  }
  function arc(a, b, theta) {
    const count = Math.ceil((Math.PI * r) / 2)
    for (let i = 0; i < count; i++)
      push(
        a + r * Math.cos(theta + (i * Math.PI * 0.5) / count),
        b + r * Math.sin(theta + (i * Math.PI * 0.5) / count),
      )
  }
  r = Math.min(r, w / 2, h / 2)
  for (let i = r; i < w - r; i++) push(x + i, y)
  arc(x + w - r, y + r, -Math.PI * 0.5)
  for (let i = r; i < h - r; i++) push(x + w, y + i)
  arc(x + w - r, y + h - r, 0)
  for (let i = w - r; i > r; i--) push(x + i, y + h)
  arc(x + r, y + h - r, Math.PI * 0.5)
  for (let i = h - r; i > r; i--) push(x, y + i)
  arc(x + r, y + r, Math.PI)
  const start = Math.floor(pts.length * 0.016)
  return [...pts.slice(start), ...pts.slice(0, start + 16).map(([a, b]) => [a - 0.18, b - 0.78])]
}
function trace(el, root, scale, seed) {
  const dial = el.hasAttribute('data-n'),
    dim = dial ? el.querySelector('i') : el
  const rect = dim.getBoundingClientRect()
  const x = (rect.left - root.left) / scale,
    y = (rect.top - root.top) / scale,
    w = rect.width / scale,
    h = rect.height / scale
  const border = parseFloat(getComputedStyle(dim).borderTopLeftRadius)
  let points = perimeter(x + 1, y + 1, w - 2, h - 2, dial ? 35 : border, seed)
  const tile = document.createElement('canvas')
  const l = Math.floor(x) - 5,
    top = Math.floor(y) - 5
  tile.width = (Math.ceil(w) + 11) * 2
  tile.height = (Math.ceil(h) + 11) * 2
  const c = tile.getContext('2d'),
    { line, rand } = brush(c, seed + 8)
  let prev = 1
  function pencil(end) {
    const stop = Math.min(points.length, Math.floor(end * points.length))
    for (; prev < stop; prev++) {
      const [a, b] = points[prev - 1],
        [u, v] = points[prev]
      const k = prev * 0.073 + seed
      const p = (a - l) * 2,
        q = (b - top) * 2,
        r = (u - l) * 2,
        s = (v - top) * 2
      const off = 2.36 * Math.sin(k * 0.54) + 0.83 * rand()
      line(p, q, r, s, 1.86 + 0.28 * Math.sin(k) + rand() * 0.25, 0.93)
      line(p + off, q + off * 0.7, r + off, s + off * 0.78, 1.01 + rand() * 0.18, 0.54)
      if (rand() < 0.08) line(p + 2, q - 1.8, r + 3, s - 1.8, 0.55, 0.51)
    }
    return points[clamp(stop - 1, 0, points.length - 1)]
  }
  return { w, h, border, tile, el, pencil, points, l, top, dial, mid: [x + w * 0.5, y + h * 0.5] }
}
const mix = (a, b, t) => a + (b - a) * t
function storyboard(items) {
  let start = 1120,
    prev = [127, 194],
    scenes = []
  for (let i = 0; i < items.length; i++) {
    let it = items[i],
      first = it.points[0],
      last = it.points.at(-1)
    const distance = Math.hypot(prev[0] - first[0], prev[1] - first[1])
    const jump = clamp(41 + distance * 0.43, 64, 225)
    let duration = 84 + it.points.length * 0.542
    scenes.push({
      from: prev,
      to: first,
      begin: start,
      contact: start + jump,
      end: start + jump + duration,
      it,
    })
    start += jump + duration
    prev = last
  }
  const order = [...items]
  for (let i = order.length - 1; i; i--) {
    let j = Math.floor(Math.random() * (i + 1))
    ;[order[i], order[j]] = [order[j], order[i]]
  }
  let pop = start + 615
  for (let item of order) {
    item.pop = pop
    pop += 81 + Math.random() * 49 + (item.w > 130 ? 55 : 0)
  }
  const outside = items.find((it) => it.el.matches('.sy-voicing'))
  const inside = items.find((it) => it.el.hasAttribute('data-voicing'))
  if (outside.pop > inside.pop) [inside.pop, outside.pop] = [outside.pop, inside.pop]
  prepare(items)
  return { scenes, prev, start, end: pop + 712 }
}
export function instrument(open) {
  app.innerHTML =
    '<div class=os-screen><div class=host></div><div class=drawing><canvas class=rough width=720></canvas><canvas class=hand></canvas></div><button aria-label="Apps" class=homeLine></button></div>'
  const root = $('.os-screen'),
    host = $('.host'),
    film = $('.drawing'),
    sketch = $('.rough'),
    hand = $('.hand'),
    pen = sketch.getContext('2d')
  const settings = { instrument: read('instrument', {}), synthTracks: read('synthTracks', []) }
  const engine = synth(host, {
    settings,
    set(k, v) {
      settings[k] = v
      write(k, v)
    },
  })
  const panel = $('.vsyn'),
    head = $('.vsyn header span'),
    folder = $('[data-tracks]')
  let height,
    zoom,
    frame,
    items = [],
    arm,
    play = false,
    stage,
    from,
    before,
    dead = false,
    scratch = 0,
    ready = false,
    finished = false
  const home = $('.homeLine')
  home.onclick = open
  const title = head
  title.setAttribute('role', 'button')
  title.tabIndex = 0
  title.title = 'Replay drawing'
  title.setAttribute('aria-label', 'Replay drawing')
  function fit() {
    const w = app.clientWidth,
      h = app.clientHeight
    height = w / h > 0.62 ? 800 : Math.round(clamp((360 * h) / w, 682, 816))
    zoom = Math.min(w / 360, h / height)
    root.style.height = height + 'px'
    root.style.transform = 'translate(-50%,-50%) scale(' + zoom + ')'
    const lib = $('.sy-library')
    lib.style.setProperty('--os-scale', zoom)
    lib.style.setProperty('--os-bottom', (h - height * zoom) * 0.5 + 'px')
    sketch.height = height * 2
    pen.imageSmoothingEnabled = false
  }
  function end() {
    if (finished) return
    finished = true
    play = false
    cancelAnimationFrame(frame)
    film.hidden = true
    if (arm) {
      arm.destroy()
      arm = null
    }
    for (const it of items) {
      it.el.style.transform = it.el.style.clipPath = it.el.style.borderRadius = ''
      it.el.style.opacity = ''
    }
    panel.style.visibility = ''
    panel.inert = false
    $('.sy-voicing').style.removeProperty('--pill')
    $('.sy-voicing').style.removeProperty('--pop')
    head.style.opacity = folder.style.opacity = ''
    if (!ready) {
      engine.onOpen()
      ready = true
    }
    if ($('[data-hear]')) $('[data-hear]').hidden = true
    home.hidden = false
  }
  function begin() {
    if (play || dead || panel.occupied()) return
    fit()
    home.hidden = true
    finished = false
    scratch = 0
    if (reduced.matches) {
      end()
      return
    }
    film.hidden = false
    play = true
    panel.inert = true
    head.style.opacity = folder.style.opacity = '0'
    const box = root.getBoundingClientRect()
    items = [...panel.querySelectorAll(selectors.join(','))].map((el, i) => trace(el, box, zoom, i))
    for (const it of items) it.el.style.opacity = '0'
    $('.sy-voicing').style.setProperty('--pill', 0)
    panel.style.visibility = 'visible'
    try {
      arm = robot(hand, height)
    } catch (e) {
      console.warn(e)
      end()
      return
    }
    stage = storyboard(items)
    from = before = 0
    frame = requestAnimationFrame(tick)
  }
  function tick(now) {
    if (dead || !play) return
    if (!from) from = now
    const ms = now - from
    if (ms > stage.end) return end()
    pen.clearRect(0, 0, 720, sketch.height)
    let x = 127,
      y = 194,
      lift = 1,
      amount = ease((ms - 340) / 760)
    if (ms < 1120) {
      const t = ease((ms - 98) / 504)
      x = -76 + 219 * t - 16 * ease((ms - 630) / 396)
      y = 280 - 93 * t - 19 * Math.sin(Math.PI * t) + 7 * ease((ms - 690) / 407)
      lift = 1 - 0.64 * t
      if (before < 420 && ms >= 420) {
        hit('k1', 0.34, 0.85)
        friction(1050, 0.1, 0.22)
      }
      if (before < 827 && ms >= 827) {
        hit('k1', 0.49, 1.22)
        friction(1370, 0.084, 0.18)
      }
    }
    for (const s of stage.scenes) {
      const { it, begin, contact, end } = s
      if (ms < begin) break
      if (ms < contact) {
        const u = (ms - begin) / (contact - begin),
          f = ease(u)
        x = mix(s.from[0], s.to[0], f)
        y = mix(s.from[1], s.to[1], f) - Math.sin(Math.PI * u) * 9
        lift = 0.62 * Math.sin(Math.PI * u) + (s === stage.scenes[0] ? 0.35 * (1 - f) : 0)
        break
      }
      if (ms < end) {
        const u = clamp((ms - contact) / (end - contact)),
          f = 0.63 * u + 0.37 * ease(u)
        ;[x, y] = it.pencil(f)
        lift = 0
        if (ms > scratch) {
          friction(2450 + Math.sin(ms * 0.03) * 650, 0.065 + Math.random() * 0.04, 0.071)
          scratch = ms + 29
        }
      } else it.pencil(1)
      if (ms < it.pop + 140) outline(pen, it, ms)
    }
    if (ms >= stage.start) {
      const t = ms - stage.start
      amount = 1 - ease(t / 480)
      x = mix(stage.prev[0], -114, ease((t - 46) / 541))
      y = stage.prev[1] + ease(t / 402) * 81
      lift = ease(t / 133)
      if (before < stage.start + 295 && t >= 295) hit('k1', 0.4, 0.76)
    }
    if (ms < stage.start + 640) arm.draw(x, y, amount, lift, ms >= stage.start)
    else if (arm) {
      arm.destroy()
      arm = null
      hand.hidden = true
    }
    for (let i = 0; i < items.length; i++) {
      const a = items[i],
        u = (ms - a.pop) * 0.001
      if (u < 0) continue
      if (before < a.pop) {
        const f = 302 - Math.min(125, a.w * a.h * 0.0048) + i * 5.7
        tone(f * 0.8, 0.042, 0.077, f * 1.64)
        tone(f * 1.69, 0.09, 0.132, f * 0.48, 0.053)
        tone(f * 0.55, 0.032, 0.104, f * 0.76, 0.132)
        friction(2360, 0.042, 0.053, 0.063)
        buzz(5)
      }
      inflate(pen, a, ms)
    }
    const opacity = String(ease((ms - stage.start - 492) / 219))
    head.style.opacity = folder.style.opacity = opacity
    before = ms
    frame = requestAnimationFrame(tick)
  }
  let lastW = app.clientWidth,
    lastH = app.clientHeight
  function resize() {
    if (lastW === app.clientWidth && lastH === app.clientHeight) return
    lastW = app.clientWidth
    lastH = app.clientHeight
    if (play) end()
    fit()
  }
  function replay() {
    if (play || panel.occupied()) return
    hand.hidden = false
    begin()
  }
  function key(e) {
    if (sheet.open || $('.sy-library').open) return
    if (e.key === 'Escape') {
      e.preventDefault()
      if (play) end()
      else open()
    }
    if (play && ['Enter', ' '].includes(e.key)) {
      e.preventDefault()
      end()
    } else if (e.target === title && ['Enter', ' '].includes(e.key)) {
      e.preventDefault()
      replay()
    }
  }
  title.onclick = replay
  film.onclick = end
  addEventListener('resize', resize)
  addEventListener('keydown', key)
  fit()
  home.hidden = true
  panel.style.visibility = 'hidden'
  document.fonts.ready.then(() => {
    if (!dead) begin()
  })
  return () => {
    dead = true
    cancelAnimationFrame(frame)
    if (ready) engine.onClose()
    arm?.destroy()
    removeEventListener('resize', resize)
    removeEventListener('keydown', key)
  }
}
