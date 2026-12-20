import { gain as power, speed, type World } from './world'
import type { Program } from './renderer'
// One dynamic buffer and draw call for all near and distant objects.
type Color = readonly number[]
const lamps = [
  [323, 211, 0.44],
  [330, 208.5, 0.91],
  [332.4, 208.5, 0.6],
  [519, 204, 0.5],
  [531, 201, 0.76],
  [667, 192.7, 0.83],
  [671, 193.3, 0.45],
]
export function createSprites(gl: WebGL2RenderingContext, life: Program, world: World) {
  const sky = world.sky,
    events = world.events
  const clock = (id: Parameters<typeof speed>[0]) => world.time * speed(id)
  const progress = world.progress.bind(world)
  let at = 0
  const batch = new Float32Array(24000)
  const mesh = gl.createVertexArray(),
    buffer = gl.createBuffer()
  gl.bindVertexArray(mesh)
  gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
  gl.bufferData(gl.ARRAY_BUFFER, batch.byteLength, gl.DYNAMIC_DRAW)
  for (let i = 0; i < 3; i++) {
    gl.enableVertexAttribArray(i)
    gl.vertexAttribPointer(i, [2, 4, 2][i], gl.FLOAT, false, 32, [0, 8, 24][i])
  }
  gl.bindVertexArray(null)
  function vertexAt(ax: number, ay: number, c: Color, a: number, u = 0, v = 0) {
    batch[at++] = ax
    batch[at++] = ay
    batch[at++] = c[0]
    batch[at++] = c[1]
    batch[at++] = c[2]
    batch[at++] = a
    batch[at++] = u
    batch[at++] = v
  }
  function glow(x: number, y: number, r: number, c: Color, a: number, ry = r) {
    if (a <= 0.002) return
    vertexAt(x - r, y - ry, c, a, -1, -1)
    vertexAt(x + r, y - ry, c, a, 1, -1)
    vertexAt(x - r, y + ry, c, a, -1, 1)
    vertexAt(x + r, y - ry, c, a, 1, -1)
    vertexAt(x + r, y + ry, c, a, 1, 1)
    vertexAt(x - r, y + ry, c, a, -1, 1)
  }
  function stroke(
    x1: number,
    y1: number,
    x2: number,
    y2: number,
    width: number,
    c: Color,
    a: number,
    b = a,
    w2 = width,
  ) {
    const dx = x2 - x1,
      dy = y2 - y1,
      len = Math.hypot(dx, dy) || 1,
      nx = -dy / len,
      ny = dx / len
    vertexAt(x1 - nx * width, y1 - ny * width, c, a)
    vertexAt(x1 + nx * width, y1 + ny * width, c, a)
    vertexAt(x2 + nx * w2, y2 + ny * w2, c, b)
    vertexAt(x1 - nx * width, y1 - ny * width, c, a)
    vertexAt(x2 + nx * w2, y2 + ny * w2, c, b)
    vertexAt(x2 - nx * w2, y2 - ny * w2, c, b)
  }
  const ivory = [1, 0.976, 0.854],
    gold = [1, 0.759, 0.325],
    ice = [0.773, 0.904, 1],
    green = [0.88, 1, 0.44]
  const rand = (i: number) => {
    let n = Math.sin(i * 349.79 + 9.85) * 18742.77
    return n - Math.floor(n)
  }
  const clamp = (n: number) => Math.min(1, Math.max(0, n))
  const blend = (a: number, b: number, k: number) => a + (b - a) * k
  const stars = sky
    ? Array.from({ length: 110 }, (_, i) => ({
        a: rand(i + 29) * 0.67 + 0.21,
        x: 190 + 665 * rand(i + 202),
        y: 18 + 115 * rand(i + 301),
        hz: 1.08 + 2 * rand(i),
      }))
    : []
  const motes = Array.from({ length: 70 }, (_, i) => ({
    x: rand(i) * 864,
    y: rand(i + 73) * 265,
    dx: 0,
    dy: 0,
  }))
  function swallow(x: number, y: number, k: number, phase: number, a: number) {
    const ink = sky ? [0.018, 0.059, 0.122] : [0.11, 0.158, 0.164],
      flap = Math.sin(phase * 13.5)
    const active = clamp(0.52 + Math.sin(phase * 2.89) * 1.41)
    const height = blend(0.47, 0.2 + 0.81 * flap, active)
    const bank = Math.cos(phase * 2.2) * 0.18
    const segment = (u: number, v: number, r: number, s: number, w: number, z: number) =>
      stroke(x + u * k, y + v * k, x + r * k, y + s * k, k * w, ink, a, a, k * z)
    // Shoulder, elbow, wrist and swept primary feathers, seen obliquely.
    for (const side of [-1, 1]) {
      const angle = height + bank * side
      const elbow = side * 3.6 - 1,
        ey = -angle * 3.05 - 0.65
      const tip = side * (7.9 - 1.7 * Math.abs(angle)) + 0.8,
        ty = -6.62 * angle + 0.25 + Math.cos(phase * 13.5) * active
      segment(0, 0, elbow, ey, 0.87, 1.03)
      segment(elbow, ey, tip, ty, 1.03, 0.073)
      segment(elbow + 0.1, ey + 0.21, tip - 0.59 * side, ty + 0.81, 0.63, 0.05)
    }
    segment(-4.1, 0.18, -0.4, -0.11, 0.12, 0.98)
    segment(-0.4, -0.11, 3, 0.74, 0.97, 0.18)
    segment(1.6, 0.41, 4.4, 1.36, 0.36, 0.04)
  }
  function renderLife(cw: number, ch: number, dt: number) {
    at = 0
    const { x, y, amount, gust, windX, windY, attract, px: dx, py: dy } = world
    const cursor = [(x * cw + (1 - cw) * 0.5) * 864, (y * ch + (1 - ch) * 0.57) * 288]
    if (sky) {
      for (let i = 0; i < 110; i++) {
        const s = stars[i],
          a = s.a,
          px = s.x - dx * 0.51,
          py = s.y - dy * 0.51
        if ((px > 776 && py > 81) || Math.hypot(px - 611, py - 112) < 34) continue
        let f = a * (0.62 + 0.37 * Math.sin(clock('stars') * s.hz + i * 41)) * power('stars')
        glow(px, py, 0.8 + a * 0.88, ice, f)
        if (i % 8 === 0) {
          glow(px, py, 4.5, ice, f * 0.25)
          glow(px, py, 0.85, ivory, f, 3.1)
        }
      }
    }
    if (sky) {
      let i = 0
      for (const [px, py, intensity] of lamps) {
        const k = power('lamps') * intensity * (0.9 + 0.11 * Math.sin(clock('lamps') * 1.7 + i++ * 11))
        const X = px - 2 * dx,
          Y = py - 2 * dy
        glow(X, Y, 4.5, gold, k * 0.22)
        glow(X, Y, 1.63, gold, k)
        glow(X, Y, 1.12, ivory, k)
      }
    }
    if (events.star && sky) {
      const f = progress('star'),
        a = clamp(f * 5) * clamp((1 - f) * 3.3) * power('stars')
      const X = events.star.x - 183 * f,
        Y = 32 + 88 * f
      stroke(X + 86, Y - 41, X, Y, 0.04, ice, 0, 0.84 * a, 0.87)
      glow(X, Y, 5, ice, 0.36 * a)
      glow(X, Y, 2, ivory, a)
    }
    if (events.bird) {
      const f = progress('bird'),
        base = events.bird
      for (let i = 0; i < base.n; i++) {
        const phase = base.age + i * 0.7,
          xx = base.x - 364 * f + i * 22 - dx
        const yy = base.y + Math.sin(f * 6.2) * 13 + 17 * f + i * 7 + Math.sin(phase * 2.2) * 1.54 - dy
        const alpha = clamp(f * 11) * clamp((1 - f) * 7) * power('bird')
        swallow(xx, yy, (1.05 - 0.44 * f) * (1 - i * 0.12), phase, alpha)
      }
    }
    {
      const t = clock('dust')
      for (let i = 0; i < motes.length; i++) {
        const q = motes[i],
          z = 0.36 + rand(i + 403) * 0.76
        let px = q.x - dx * 8 * z,
          py = q.y - dy * 8 * z
        const k = clamp(1 - Math.hypot(px - cursor[0], py - cursor[1]) / 113) * amount
        if (dt > 0) {
          const drag = Math.exp(-dt * 2.7)
          q.dx = q.dx * drag + k * windX * dt * 92
          q.dy = q.dy * drag + k * windY * dt * 92
          const step = dt * speed('dust')
          q.x = (q.x + (Math.sin(t + i) * 3 - 4 + gust * 45 + q.dx) * step * z + 864) % 864
          q.y = (q.y + (Math.cos(t * 0.79 + i * 4) * 4 - 2.8 + q.dy) * step * z + 267) % 267
        }
        const a =
          power('dust') *
          (0.54 + 0.45 * Math.sin(t * 1.71 + i * 19)) *
          (0.42 + 1.06 * k) *
          z *
          clamp((px - 162) / 155)
        glow(px, py, 3.4 * z, gold, a * 0.24)
        glow(px, py, 1.58 * z, ivory, a)
      }
    }
    if (events.leaf) {
      const f = progress('leaf'),
        t = events.leaf.age
      let X = events.leaf.x - 93 * f + Math.sin(t * 2.75) * 12 + gust * 12 - dx * 6,
        Y = events.leaf.y + 165 * f + 6 * Math.sin(t * 4.18) - dy * 6
      const a = clamp(f * 6) * clamp((1 - f) * 6) * power('leaf'),
        c = sky ? [0.77, 0.51, 0.22] : [0.72, 0.29, 0.074]
      const step = Math.sin(t * 2.65) * 3.3,
        tilt = 2.8 * Math.cos(t * 3.82)
      stroke(X - step, Y - tilt, X, Y, 0, c, a, a, 1.33)
      stroke(X, Y, X + step, Y + tilt, 1.33, c, a, a, 0.05)
      stroke(X - step, Y - tilt, X, Y, 0.2, gold, a)
    }
    if (sky) {
      const t = clock('flies')
      const meet = Math.max(events.meet ? Math.sin(progress('meet') * Math.PI) : 0, attract)
      for (let i = 0; i < 10; i++) {
        const tx = attract > 0.05 ? cursor[0] : 749,
          ty = attract > 0.05 ? cursor[1] : 185
        const px =
          blend(
            664 + rand(i + 7) * 175 + 10 * Math.cos(t * 0.68 + i * 3),
            tx + 17 * Math.sin(i * 6.69 + t),
            meet * 0.91,
          ) -
          dx * 7
        const py =
          blend(
            142 + rand(i) * 110 + 12 * Math.sin(t * 0.84 + i * 2),
            ty + 13 * Math.cos(i * 1.8 + t),
            meet * 0.91,
          ) -
          dy * 7
        const a = clamp(0.31 + 0.63 * Math.sin(t * 1.77 + i * 46) + 0.36 * meet) * power('flies')
        glow(px, py, 8.8, gold, 0.24 * a)
        glow(px, py, 3.6, green, 0.52 * a)
        glow(px, py, 1.83, ivory, 1.25 * a)
      }
    }
    if (!at) return
    gl.useProgram(life.p)
    gl.uniform2f(life.loc.crop, cw, ch)
    gl.bindVertexArray(mesh)
    gl.bindBuffer(gl.ARRAY_BUFFER, buffer)
    gl.bufferSubData(gl.ARRAY_BUFFER, 0, batch, 0, at)
    gl.enable(gl.BLEND)
    gl.blendFunc(gl.SRC_ALPHA, gl.ONE_MINUS_SRC_ALPHA)
    gl.drawArrays(gl.TRIANGLES, 0, at / 8)
    gl.disable(gl.BLEND)
    gl.bindVertexArray(null)
  }
  return renderLife
}
