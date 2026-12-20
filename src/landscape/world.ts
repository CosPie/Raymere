// Scene units match the 864 × 288 artwork. The two coatings are the approved V2.1 presets.
const finishes = [
  { material: [0.2, 90 / 61, 0.24 + 0.0102 * 60, 68 / 56], iridescence: 0.2, parallax: 1 },
  { material: [0.2, 100 / 61, 0.24 + 0.0102 * 80, 68 / 56], iridescence: 0.18, parallax: 0.8 },
]
const effects = {
  water: [65, 51],
  cloud: [58, 49],
  mist: [52, 50],
  pine: [54, 48],
  bird: [66, 49],
  leaf: [70, 45],
  dust: [59, 46],
  ray: [54, 44],
  ripple: [64, 46],
  stars: [66, 48],
  flies: [70, 47],
  lamps: [66, 39],
}
type Effect = keyof typeof effects
export const gain = (id: Effect) => effects[id][0] / 60
export const speed = (id: Effect) => 0.1 + effects[id][1] * 0.018
const events = {
  bird: ['bird', 11, 39],
  fish: ['ripple', 2.9, 34],
  leaf: ['leaf', 6, 31],
  wind: ['pine', 2.8, 43],
  shaft: ['ray', 4.8, 41],
  star: ['stars', 1.22, 53],
  meet: ['flies', 5.1, 42],
} as const
type Kind = keyof typeof events
type Occurrence = { x: number; y: number; age: number; n: number }
const clamp = (x: number) => Math.max(0, Math.min(1, x))
const ease = (from: number, to: number, dt: number, tau: number, cut: number) =>
  Math.abs(from - to) < cut ? to : from + (to - from) * (1 - Math.exp(-dt / tau))

export class World {
  readonly coating
  readonly sky: number
  readonly events: Partial<Record<Kind, Occurrence>> = {}
  readonly drops = new Float32Array(18).fill(-1)
  private readonly kinds: Kind[]
  private readonly timers = new Map<Kind, number>()
  private next = 0
  private lastMove = -Infinity
  private lastDrop = -Infinity
  private lastFlock = -Infinity
  private tx = 0.5
  private ty = 0.5
  time = 0
  x = 0.5
  y = 0.5
  px = 0
  py = 0
  amount = 0
  hovering = false
  moving = false
  gust = 0
  windX = 0
  windY = 0
  attract = 0
  echoX = 0.5
  echoY = 0.5
  wake = 0
  constructor(dark: boolean) {
    this.sky = +dark
    this.coating = finishes[this.sky]
    this.kinds = dark
      ? ['bird', 'fish', 'leaf', 'wind', 'star', 'meet']
      : ['bird', 'fish', 'leaf', 'wind', 'shaft']
    for (const id of this.kinds) this.schedule(id)
    this.events.bird = { x: 694 - this.sky * 10, y: 68, age: 1.15, n: 2 }
  }
  private schedule(id: Kind) {
    this.timers.set(
      id,
      this.time + (events[id][2] * (0.68 + Math.random() * 0.76)) / speed(events[id][0]),
    )
  }
  progress(id: Kind) {
    return (this.events[id]?.age ?? 0) / events[id][1]
  }
  private drop(x: number, y: number) {
    this.drops[this.next] = x
    this.drops[this.next + 1] = y
    this.drops[this.next + 2] = 0
    this.next = (this.next + 3) % this.drops.length
  }
  private fire(id: Kind) {
    const p = {
      age: 0,
      x: 720 + Math.random() * 22,
      y: 52 + Math.random() * 37,
      n: Math.random() > 0.68 ? 3 : 2,
    }
    if (id === 'fish') {
      p.x = 430 + Math.random() * 193
      p.y = 235 + Math.random() * 20
      this.drop(p.x, p.y)
    }
    if (id === 'leaf') {
      p.x = 764 + Math.random() * 44
      p.y = 118
    }
    if (id === 'star') p.x = 514 + Math.random() * 189
    this.events[id] = p
    this.schedule(id)
  }
  point(x: number, y: number, width: number, height: number, pressed: boolean, now: number) {
    const vx = (x - this.tx) * width,
      vy = (y - this.ty) * height,
      elapsed = now - this.lastMove
    this.tx = clamp(x)
    this.ty = clamp(y)
    this.hovering = true
    this.moving = true
    const travelling = elapsed < 135 && elapsed > 0
    if (travelling) {
      this.windX = clamp(0.5 + (vx / (elapsed + 3)) * 0.38) * 2 - 1
      this.windY = clamp(0.5 + (vy / (elapsed + 3)) * 0.38) * 2 - 1
      if (Math.abs(vx) + Math.abs(vy) > 1) {
        this.echoX = this.x
        this.echoY = this.y
        this.wake = 0.83
      }
      if (
        Math.abs(vx) / (elapsed + 3) > 1.28 &&
        y > 0.33 &&
        y < 0.72 &&
        now - this.lastFlock > 12500 &&
        !this.events.bird
      ) {
        this.fire('bird')
        this.lastFlock = now
      }
    }
    if (pressed || (travelling && now - this.lastDrop > 210 && Math.hypot(vx, vy) > 1.5)) {
      const u = (0.5 + (x - 0.5) * Math.min(1, width / (3 * height))) * 864
      const v = (0.57 + (y - 0.57) * Math.min(1, (3 * height) / width)) * 288
      if (v >= 224 && u > 228 && u < 683 - Math.max(0, v - 243) * 2.1) {
        this.drop(u, v)
        this.lastDrop = now
      }
    }
    this.lastMove = now
  }
  leave() {
    this.hovering = false
    this.lastMove = -Infinity
    this.moving = this.amount > 0
  }
  tick(dt: number, now: number) {
    this.time += dt
    for (const id of this.kinds) {
      const a = this.events[id]
      if (a) {
        const since = a.age
        a.age += dt * (id === 'bird' || id === 'leaf' ? 0.58 + 0.42 * speed(id) : 1)
        if (id === 'fish' && since < 0.37 && a.age >= 0.37) this.drop(a.x + 3, a.y)
        if (a.age >= events[id][1]) delete this.events[id]
      } else if (this.time >= this.timers.get(id)!) {
        if (Object.keys(this.events).length < 2) this.fire(id)
        else this.timers.set(id, this.time + 3)
      }
    }
    for (let i = 2; i < this.drops.length; i += 3)
      if (this.drops[i] >= 0) this.drops[i] = this.drops[i] > 2.45 ? -1 : this.drops[i] + dt
    this.gust =
      (Math.sin(this.progress('wind') * Math.PI) * 1.15 + Math.abs(this.windX) * 0.3) * gain('pine')
    this.windX *= Math.exp(-dt * 3.1)
    this.windY *= Math.exp(-dt * 3.1)
    this.wake *= Math.exp(-dt * 7.6)
    const near = this.hovering && this.x > 0.77 && this.y > 0.27 && now - this.lastMove > 270
    this.attract = ease(this.attract, +near, dt, 1 / 1.7, 0.001)
    if (!this.amount) {
      this.x = this.tx
      this.y = this.ty
    }
    if (this.hovering) {
      this.x = ease(this.x, this.tx, dt, 0.035, 0.00035)
      this.y = ease(this.y, this.ty, dt, 0.035, 0.0006)
    }
    this.amount = ease(this.amount, +this.hovering, dt, this.hovering ? 0.062 : 0.095, 0.004)
    const depth = this.coating.parallax * this.amount,
      ax = (this.x - 0.5) * 2 * depth,
      ay = (this.y - 0.5) * 1.18 * depth
    this.px = ease(this.px, ax, dt, 0.093, 0.0015)
    this.py = ease(this.py, ay, dt, 0.098, 0.0015)
    this.moving =
      this.amount !== +this.hovering ||
      this.px !== ax ||
      this.py !== ay ||
      (this.hovering && (now - this.lastMove < 120 || this.x !== this.tx || this.y !== this.ty))
  }
}
