import optics from './optics.frag?raw'
import surface from './surface.frag?raw'
import spriteVertex from './sprites.vert?raw'
import spriteFragment from './sprites.frag?raw'
import { World, gain, speed } from './world'
import { createPacer } from './pacing'
import { createSprites } from './sprites'

export type Program = { p: WebGLProgram; loc: Record<string, WebGLUniformLocation> }

function isPhysical(s: string) {
  if (
    !s ||
    /swiftshader|software|llvmpipe|lavapipe|softpipe|swrast|warp\b|microsoft basic|remote display|virtual|vmware|parallels|virgl|mesa offscreen|gdi generic|emulat|reference raster|cpu raster/i.test(
      s,
    )
  )
    return false
  return /geforce|quadro|rtx [a-z]?\d|gtx \d|nvidia (?:tegra|titan|tesla|[a-z]\d)|radeon|amd (?:graphics|gfx)|intel.*(?:iris|arc|uhd|hd graphics|xe|graphics)|apple (?:m\d|a\d|gpu)|adreno|mali[- ]|immortalis|powervr|xclipse|videocore/i.test(
    s,
  )
}
const vertex = `#version 300 es
out vec2 uv;
void main(){
  uv=vec2(float((gl_VertexID<<1)&2),float(gl_VertexID&2));
  gl_Position=vec4(uv*2.-1.,0.,1.);
}`

function link(gl: WebGL2RenderingContext, fragment: string, vs = vertex): Program {
  const p = gl.createProgram()!
  function attach(type: number, code: string) {
    const s = gl.createShader(type)!
    gl.shaderSource(s, code)
    gl.compileShader(s)
    gl.attachShader(p, s)
    gl.deleteShader(s)
  }
  attach(gl.VERTEX_SHADER, vs)
  attach(gl.FRAGMENT_SHADER, fragment)
  gl.linkProgram(p)
  if (!gl.getProgramParameter(p, gl.LINK_STATUS))
    throw Error(gl.getProgramInfoLog(p) || 'Shader link failed')
  const loc: Program['loc'] = {}
  const n = gl.getProgramParameter(p, gl.ACTIVE_UNIFORMS)
  for (let i = 0; i < n; i++) {
    const key = gl.getActiveUniform(p, i)!.name
    loc[key] = gl.getUniformLocation(p, key)!
  }
  return { p, loc }
}
function prepare(gl: WebGL2RenderingContext, image: HTMLImageElement, sky: number, width: number) {
  function texture(unit: number) {
    const t = gl.createTexture()!
    gl.activeTexture(gl.TEXTURE0 + unit)
    gl.bindTexture(gl.TEXTURE_2D, t)
    for (const axis of [gl.TEXTURE_WRAP_S, gl.TEXTURE_WRAP_T])
      gl.texParameteri(gl.TEXTURE_2D, axis, gl.CLAMP_TO_EDGE)
    for (const f of [gl.TEXTURE_MIN_FILTER, gl.TEXTURE_MAG_FILTER])
      gl.texParameteri(gl.TEXTURE_2D, f, gl.LINEAR)
    return t
  }
  texture(0)
  gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA, gl.RGBA, gl.UNSIGNED_BYTE, image)
  // Bake the relief and reconstructed sky together once. Keep only the sampled textures.
  const w = Math.min(image.naturalWidth, Math.max(1086, Math.ceil(width * 1.15))),
    h = Math.round(w / 3)
  const bake = link(gl, surface)
  const fbo = gl.createFramebuffer()
  gl.bindFramebuffer(gl.FRAMEBUFFER, fbo)
  for (const unit of [1, 2]) {
    const t = texture(unit)
    gl.texImage2D(gl.TEXTURE_2D, 0, gl.RGBA8, w, h, 0, gl.RGBA, gl.UNSIGNED_BYTE, null)
    gl.framebufferTexture2D(gl.FRAMEBUFFER, gl.COLOR_ATTACHMENT0 + unit - 1, gl.TEXTURE_2D, t, 0)
  }
  gl.drawBuffers([gl.COLOR_ATTACHMENT0, gl.COLOR_ATTACHMENT1])
  if (gl.checkFramebufferStatus(gl.FRAMEBUFFER) !== gl.FRAMEBUFFER_COMPLETE)
    throw Error('Incomplete landscape surface')
  gl.viewport(0, 0, w, h)
  gl.useProgram(bake.p)
  gl.uniform1i(bake.loc.photo, 0)
  gl.uniform1f(bake.loc.night, sky)
  gl.drawArrays(gl.TRIANGLES, 0, 3)
  gl.bindFramebuffer(gl.FRAMEBUFFER, null)
  gl.deleteFramebuffer(fbo)
  gl.deleteProgram(bake.p)
  if (gl.getError() !== gl.NO_ERROR) throw Error('Landscape upload failed')
}

function render(
  gl: WebGL2RenderingContext,
  canvas: HTMLCanvasElement,
  image: HTMLImageElement,
  world: World,
) {
  const pacing = createPacer()
  const timer = gl.getExtension('EXT_disjoint_timer_query_webgl2') as {
    TIME_ELAPSED_EXT: number
    GPU_DISJOINT_EXT: number
  } | null
  let query: WebGLQuery | null = null,
    queryAt = -Infinity
  let previous = 0,
    cw = 1,
    ch = 1
  const program = link(gl, optics),
    u = program.loc
  const sprites = createSprites(gl, link(gl, spriteFragment, spriteVertex), world)
  const rect = canvas.parentElement!.getBoundingClientRect()
  let width = rect.width,
    height = rect.height,
    dpr = devicePixelRatio || 1
  let cropDirty = true,
    settleAt = 0
  // ResizeObserver fires after rAF. Changing either backing dimension there
  // would present an empty opaque buffer until the next eligible GPU frame.
  function resize(w: number, h: number) {
    if (w <= 0 || h <= 0 || (width === w && height === h && dpr === devicePixelRatio)) return
    width = w
    height = h
    dpr = devicePixelRatio || 1
    cropDirty = true
    settleAt = performance.now() + 100
  }
  function allocate() {
    const ratio = Math.min(dpr, 2, Math.sqrt(1200000 / Math.max(1, width * height)), 2172 / width)
    const w = Math.max(1, Math.round(width * ratio)),
      h = Math.max(1, Math.round(height * ratio))
    if (canvas.width !== w) canvas.width = w
    if (canvas.height !== h) canvas.height = h
    gl.viewport(0, 0, w, h)
    gl.useProgram(program.p)
    gl.uniform2f(u.canvasSize, w, h)
    settleAt = 0
  }
  allocate()
  gl.disable(gl.DITHER)
  prepare(gl, image, world.sky, canvas.width)
  gl.useProgram(program.p)
  gl.viewport(0, 0, canvas.width, canvas.height)
  gl.uniform1i(u.photo, 0)
  gl.uniform1i(u.relief, 1)
  gl.uniform1i(u.ground, 2)
  gl.uniform1f(u.night, world.sky)
  gl.uniform1f(u.lettering, 1)
  gl.uniform4fv(u.material, world.coating.material)
  gl.uniform2f(u.finish, world.coating.iridescence, world.coating.parallax / 0.55)
  gl.uniform1f(u.waveStrength, gain('ripple'))
  const layers = (['cloud', 'water', 'mist', 'pine', 'ray'] as const).map((id) => ({
    loc: u[id + 'Fx'],
    gain: gain(id),
    speed: speed(id),
  }))
  function draw(now: number) {
    if (!pacing.due(now, world.moving)) return
    if (dpr !== devicePixelRatio) resize(width, height)
    // CSS scales the previous frame during a live drag. Reframe the scene on
    // each drawn frame, then allocate once and redraw in the same callback.
    if (settleAt && now >= settleAt) allocate()
    if (cropDirty) {
      cw = Math.min(1, width / (height * 3))
      ch = Math.min(1, (3 * height) / width)
      gl.useProgram(program.p)
      gl.uniform2f(u.crop, cw, ch)
      cropDirty = false
    }
    const dt = previous ? Math.min(0.12, (now - previous) * 0.001) : 0.016
    previous = now
    world.tick(dt, now)
    gl.useProgram(program.p)
    for (const layer of layers) gl.uniform2f(layer.loc, layer.gain, layer.speed * world.time)
    gl.uniform2f(u.pointer, world.x, world.y)
    gl.uniform1f(u.amount, world.amount)
    gl.uniform2f(u.angleOffset, world.px, world.py)
    gl.uniform3f(u.wind, world.windX, world.windY, world.gust)
    gl.uniform4f(u.echo, world.echoX, world.echoY, world.wake * (world.sky ? 1 : 0.9), 0)
    gl.uniform1f(u.flash, Math.sin(world.progress('shaft') * Math.PI))
    gl.uniform3fv(u['drops[0]'], world.drops)
    // Sample without blocking on the GPU. A missing timer never substitutes CPU time.
    if (timer && query && gl.getQueryParameter(query, gl.QUERY_RESULT_AVAILABLE)) {
      if (!gl.getParameter(timer.GPU_DISJOINT_EXT))
        pacing.gpu(gl.getQueryParameter(query, gl.QUERY_RESULT) / 1e6, now)
      gl.deleteQuery(query)
      query = null
    }
    const sample = timer && !query && now - queryAt >= 48
    if (sample) {
      query = gl.createQuery()
      queryAt = now
      if (query) gl.beginQuery(timer.TIME_ELAPSED_EXT, query)
    }
    gl.drawArrays(gl.TRIANGLES, 0, 3)
    sprites(cw, ch, dt)
    if (sample && query) gl.endQuery(timer.TIME_ELAPSED_EXT)
    if (canvas.hidden) canvas.hidden = false
  }
  return { draw, resize }
}

// Each renderer owns one disposable context. Nothing is registered globally.
export function open(canvas: HTMLCanvasElement, image: HTMLImageElement, dark: boolean) {
  const gl = canvas.getContext('webgl2', {
    antialias: devicePixelRatio < 1.4,
    depth: false,
    stencil: false,
    alpha: false,
    failIfMajorPerformanceCaveat: true,
    powerPreference: 'low-power',
    preserveDrawingBuffer: false,
  })
  if (!gl) return
  const dispose = () => {
    if (!gl.isContextLost()) gl.getExtension('WEBGL_lose_context')?.loseContext()
    canvas.remove()
  }
  try {
    const ext = gl.getExtension('WEBGL_debug_renderer_info')
    if (
      !ext ||
      !isPhysical(gl.getParameter(ext.UNMASKED_RENDERER_WEBGL)) ||
      gl.getParameter(gl.MAX_TEXTURE_SIZE) < image.naturalWidth
    ) {
      dispose()
      return
    }
    const world = new World(dark)
    return { ...render(gl, canvas, image, world), world, dispose }
  } catch (error) {
    dispose()
    throw error
  }
}
