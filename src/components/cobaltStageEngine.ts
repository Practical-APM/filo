import * as THREE from 'three'
import { OrbitControls } from 'three/examples/jsm/controls/OrbitControls.js'
import {
  STAGE_CONCEPTS,
  type CobaltStageController,
  type LeaderScreenProjection,
  type StageMetricDatum,
} from './cobaltStageTypes'

interface MountCallbacks {
  onHoverMetric: (idx: number) => void
  onToggleLockMetric: (idx: number) => void
  onLeaderFrame: (proj: LeaderScreenProjection) => void
  onContextUnavailable: () => void
}

const C_COBALT_DEEP = new THREE.Color('#1E3A8A')
const C_COBALT = new THREE.Color('#2563EB')
const C_COBALT_LIGHT = new THREE.Color('#60A5FA')
const C_COBALT_TIP = new THREE.Color('#BFDBFE')
const C_SLATE_DEEP = new THREE.Color('#475569')
const C_SLATE = new THREE.Color('#64748B')
const C_SLATE_LIGHT = new THREE.Color('#94A3B8')
const C_ALABASTER = new THREE.Color('#E5E1D6')
const C_EMPTY_CELL = new THREE.Color('#D5D0C4')

const clamp = (v: number, lo: number, hi: number) => Math.max(lo, Math.min(hi, v))
const lerp = (a: number, b: number, t: number) => a + (b - a) * t
const easeOutCubic = (t: number) => 1 - Math.pow(1 - t, 3)
const easeInCubic = (t: number) => t * t * t

function evalGradColor(out: THREE.Color, isWin: boolean, isEven: boolean, t: number): THREE.Color {
  const k = clamp(t, 0, 1)
  if (isEven) {
    out.copy(C_SLATE).lerp(C_SLATE_LIGHT, k * 0.6)
  } else if (isWin) {
    if (k < 0.5) out.copy(C_COBALT_DEEP).lerp(C_COBALT, k * 2.0)
    else out.copy(C_COBALT).lerp(C_COBALT_LIGHT, (k - 0.5) * 2.0)
  } else if (k < 0.5) {
    out.copy(C_SLATE_DEEP).lerp(C_SLATE, k * 2.0)
  } else {
    out.copy(C_SLATE).lerp(C_SLATE_LIGHT, (k - 0.5) * 2.0)
  }
  return out
}

function buildStudioEnv(renderer: THREE.WebGLRenderer): THREE.Texture {
  const pmrem = new THREE.PMREMGenerator(renderer)
  const s = new THREE.Scene()
  s.background = new THREE.Color('#ECE8DD')

  const top = new THREE.Mesh(
    new THREE.PlaneGeometry(22, 16),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(2.6, 2.58, 2.52), side: THREE.DoubleSide }),
  )
  top.position.set(0, 11, 0)
  top.rotation.x = Math.PI / 2
  s.add(top)

  const leftRef = new THREE.Mesh(
    new THREE.PlaneGeometry(10, 16),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(1.45, 1.75, 2.45), side: THREE.DoubleSide }),
  )
  leftRef.position.set(-12, 6, 4)
  leftRef.lookAt(0, 0, 0)
  s.add(leftRef)

  const strip1 = new THREE.Mesh(
    new THREE.PlaneGeometry(1.4, 18),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(3.0, 3.0, 3.0), side: THREE.DoubleSide }),
  )
  strip1.position.set(11, 4, 8)
  strip1.lookAt(0, 0, 0)
  s.add(strip1)

  const strip2 = new THREE.Mesh(
    new THREE.PlaneGeometry(1.8, 16),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(1.2, 1.7, 2.9), side: THREE.DoubleSide }),
  )
  strip2.position.set(-6, 5, -12)
  strip2.lookAt(0, 0, 0)
  s.add(strip2)

  const bot = new THREE.Mesh(
    new THREE.PlaneGeometry(30, 30),
    new THREE.MeshBasicMaterial({ color: new THREE.Color(0.92, 0.9, 0.85), side: THREE.DoubleSide }),
  )
  bot.position.set(0, -8, 0)
  bot.rotation.x = -Math.PI / 2
  s.add(bot)

  const rt = pmrem.fromScene(s, 0.032)
  pmrem.dispose()
  return rt.texture
}

function buildScanlineBumpTexture(): THREE.CanvasTexture | null {
  const c = document.createElement('canvas')
  c.width = 64
  c.height = 64
  const ctx = c.getContext('2d')
  if (!ctx) return null
  ctx.fillStyle = '#808080'
  ctx.fillRect(0, 0, 64, 64)
  ctx.fillStyle = '#C8C8C8'
  for (let y = 0; y < 64; y += 4) {
    ctx.fillRect(0, y, 64, 1)
  }
  const tex = new THREE.CanvasTexture(c)
  tex.wrapS = THREE.RepeatWrapping
  tex.wrapT = THREE.RepeatWrapping
  tex.repeat.set(4, 12)
  return tex
}

function createSilentWebGLContext(canvas: HTMLCanvasElement): {
  renderer: THREE.WebGLRenderer
  isSoftware: boolean
} | null {
  // Probe context silently before constructing Three.WebGLRenderer so fallback renders cleanly without console errors.
  const opts: WebGLContextAttributes = {
    alpha: false,
    antialias: true,
    powerPreference: 'high-performance',
  }
  const probe = canvas.getContext('webgl2', opts) || canvas.getContext('webgl', opts)
  if (!probe) return null
  let isSoftware = false
  try {
    const rendererStr = String(probe.getParameter(probe.RENDERER) ?? '').toLowerCase()
    const dbg = probe.getExtension('WEBGL_debug_renderer_info')
    const unmasked = dbg ? String(probe.getParameter(dbg.UNMASKED_RENDERER_WEBGL) ?? '').toLowerCase() : ''
    isSoftware =
      rendererStr.includes('swiftshader') ||
      rendererStr.includes('llvmpipe') ||
      unmasked.includes('swiftshader') ||
      unmasked.includes('llvmpipe') ||
      unmasked.includes('software')
  } catch {
    isSoftware = false
  }
  return {
    renderer: new THREE.WebGLRenderer({ canvas, context: probe, antialias: !isSoftware, powerPreference: 'high-performance' }),
    isSoftware,
  }
}

export function mountCobaltStage(
  stageWrap: HTMLElement,
  canvas: HTMLCanvasElement,
  initialRows: StageMetricDatum[],
  callbacks: MountCallbacks,
): CobaltStageController | null {
  let initRes: { renderer: THREE.WebGLRenderer; isSoftware: boolean } | null = null
  try {
    initRes = createSilentWebGLContext(canvas)
  } catch {
    initRes = null
  }
  if (!initRes) {
    callbacks.onContextUnavailable()
    return null
  }
  const renderer = initRes.renderer
  const isSoftware = initRes.isSoftware

  const reducedMotion =
    typeof window !== 'undefined' &&
    typeof window.matchMedia === 'function' &&
    window.matchMedia('(prefers-reduced-motion: reduce)').matches

  renderer.setPixelRatio(isSoftware ? 1 : Math.min(window.devicePixelRatio || 1, 2))
  renderer.setClearColor(0xf4f2ec, 1)
  renderer.outputColorSpace = THREE.SRGBColorSpace
  renderer.toneMapping = THREE.ACESFilmicToneMapping
  renderer.toneMappingExposure = 1.08
  renderer.shadowMap.enabled = !isSoftware
  renderer.shadowMap.type = THREE.PCFSoftShadowMap

  const scene = new THREE.Scene()
  scene.background = new THREE.Color(0xf4f2ec)
  scene.fog = new THREE.Fog('#F4F2EC', 20, 44)
  const envTex = buildStudioEnv(renderer)
  scene.environment = envTex

  const camera = new THREE.PerspectiveCamera(34, 16 / 9, 0.1, 120)
  camera.position.set(...STAGE_CONCEPTS[0].cam.pos)

  const controls = new OrbitControls(camera, canvas)
  controls.enableDamping = true
  controls.dampingFactor = 0.06
  controls.enablePan = false
  controls.enableZoom = false
  controls.minDistance = 5.2
  controls.maxDistance = 16
  controls.minPolarAngle = 0.22
  controls.maxPolarAngle = Math.PI * 0.485
  controls.autoRotate = !reducedMotion
  controls.autoRotateSpeed = 0.34
  controls.target.set(...STAGE_CONCEPTS[0].cam.target)

  const camGoal = {
    active: false,
    pos: new THREE.Vector3(...STAGE_CONCEPTS[0].cam.pos),
    target: new THREE.Vector3(...STAGE_CONCEPTS[0].cam.target),
  }
  controls.addEventListener('start', () => {
    camGoal.active = false
  })

  // Studio Lighting
  const hemi = new THREE.HemisphereLight(0xffffff, 0xe2ddd2, 0.95)
  scene.add(hemi)

  const keyLight = new THREE.DirectionalLight(0xfffdf9, 1.9)
  keyLight.position.set(8, 13, 9)
  keyLight.castShadow = !isSoftware
  keyLight.shadow.mapSize.set(1024, 1024)
  keyLight.shadow.camera.left = -6.8
  keyLight.shadow.camera.right = 6.8
  keyLight.shadow.camera.top = 6.8
  keyLight.shadow.camera.bottom = -6.8
  keyLight.shadow.camera.near = 2
  keyLight.shadow.camera.far = 34
  keyLight.shadow.bias = -0.0004
  keyLight.shadow.normalBias = 0.025
  keyLight.shadow.radius = 2.6
  scene.add(keyLight)

  const fillLight = new THREE.DirectionalLight(0xd6e6ff, 0.75)
  fillLight.position.set(-9, 6, -5)
  scene.add(fillLight)

  const rimLight = new THREE.DirectionalLight(0xffffff, 0.95)
  rimLight.position.set(-3, 9, -10)
  scene.add(rimLight)

  const shadowFloor = new THREE.Mesh(
    new THREE.PlaneGeometry(80, 80),
    new THREE.ShadowMaterial({ color: 0x1e293b, opacity: 0.14 }),
  )
  shadowFloor.rotation.x = -Math.PI / 2
  shadowFloor.position.y = 0
  shadowFloor.receiveShadow = true
  scene.add(shadowFloor)

  const gridPts: THREE.Vector3[] = []
  const G_EXT = 5.4
  const G_STEP = 1.2
  for (let x = -G_EXT; x <= G_EXT + 0.01; x += G_STEP) {
    gridPts.push(new THREE.Vector3(x, 0.002, -G_EXT), new THREE.Vector3(x, 0.002, G_EXT))
  }
  for (let z = -G_EXT; z <= G_EXT + 0.01; z += G_STEP) {
    gridPts.push(new THREE.Vector3(-G_EXT, 0.002, z), new THREE.Vector3(G_EXT, 0.002, z))
  }
  scene.add(
    new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(gridPts),
      new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.055 }),
    ),
  )

  const crossPts: THREE.Vector3[] = []
  for (let x = -G_EXT; x <= G_EXT + 0.01; x += G_STEP * 2) {
    for (let z = -G_EXT; z <= G_EXT + 0.01; z += G_STEP * 2) {
      crossPts.push(new THREE.Vector3(x - 0.12, 0.003, z), new THREE.Vector3(x + 0.12, 0.003, z))
      crossPts.push(new THREE.Vector3(x, 0.003, z - 0.12), new THREE.Vector3(x, 0.003, z + 0.12))
    }
  }
  scene.add(
    new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(crossPts),
      new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.13 }),
    ),
  )

  const matPlinth = new THREE.MeshStandardMaterial({
    color: 0xe4e0d5,
    roughness: 0.68,
    metalness: 0.02,
    envMapIntensity: 0.55,
  })
  const matPlinthDark = new THREE.MeshStandardMaterial({
    color: 0xd6d1c4,
    roughness: 0.78,
    metalness: 0.03,
    envMapIntensity: 0.45,
  })
  const matMetal = new THREE.MeshStandardMaterial({
    color: 0x94a3b8,
    roughness: 0.24,
    metalness: 0.88,
    envMapIntensity: 1.25,
  })

  function addSeams(mesh: THREE.Mesh, color = 0xb8b2a6, opacity = 0.85, angle = 24) {
    const lm = new THREE.LineBasicMaterial({ color, transparent: true, opacity })
    mesh.add(new THREE.LineSegments(new THREE.EdgesGeometry(mesh.geometry, angle), lm))
    return lm
  }

  function makeFrostedGlass(opacity = 0.22, color = 0xcbd5e1) {
    return new THREE.MeshPhysicalMaterial({
      color,
      roughness: 0.24,
      metalness: 0.02,
      clearcoat: 0.75,
      clearcoatRoughness: 0.12,
      envMapIntensity: 1.05,
      transparent: true,
      opacity,
      depthWrite: false,
      side: THREE.DoubleSide,
    })
  }

  const _v1 = new THREE.Vector3()
  const _obj = new THREE.Object3D()
  const _col = new THREE.Color()
  const _col2 = new THREE.Color()

  const groups: THREE.Group[] = []
  const hitLists: THREE.Object3D[][] = [[], [], [], [], [], []]
  const anchors = Array.from({ length: 6 }, () => new THREE.Vector3())
  let activeRows: StageMetricDatum[] = initialRows

  function regHit(mesh: THREE.Object3D, cIdx: number, mIdx: number) {
    mesh.userData.metricIndex = mIdx
    hitLists[cIdx].push(mesh)
  }

  // =========================================================================
  // 01 — PIN-ART MATRIX (1,728 precision pins)
  // =========================================================================
  const g1 = new THREE.Group()
  scene.add(g1)
  groups.push(g1)

  const PIN_PLINTH_W = 7.0
  const PIN_PLINTH_D = 3.8
  const PIN_PLINTH_H = 0.24
  const pinPlinth = new THREE.Mesh(new THREE.BoxGeometry(PIN_PLINTH_W, PIN_PLINTH_H, PIN_PLINTH_D), matPlinth)
  pinPlinth.position.set(0, PIN_PLINTH_H / 2, 0)
  pinPlinth.castShadow = true
  pinPlinth.receiveShadow = true
  addSeams(pinPlinth, 0xb8b2a6, 0.9)
  g1.add(pinPlinth)

  const collarGeo = new THREE.CylinderGeometry(0.11, 0.11, 0.09, 20)
  for (const [cx, cz] of [
    [-3.22, -1.62],
    [3.22, -1.62],
    [-3.22, 1.62],
    [3.22, 1.62],
  ]) {
    const c = new THREE.Mesh(collarGeo, matMetal)
    c.position.set(cx, PIN_PLINTH_H + 0.04, cz)
    c.castShadow = true
    g1.add(c)
  }

  const PIN_COLS = 16
  const PIN_ROWS = 18
  const PIN_TOTAL = PIN_COLS * PIN_ROWS * 6
  const ZONE_W = 1.92
  const ZONE_D = 1.48
  const ZONE_GAP_X = 0.28
  const ZONE_GAP_Z = 0.3

  const pinZones: Array<{
    zx: number
    zz: number
    cage: THREE.LineSegments
    cageMat: THREE.LineBasicMaterial
    datum: THREE.Mesh
    datumMat: THREE.MeshBasicMaterial
    curBaseH: number
    tgtBaseH: number
  }> = []

  const pinMeta: Array<{
    mIdx: number
    px: number
    pz: number
    ring: number
    crownFactor: number
    diag: number
    curH: number
    velH: number
    tgtH: number
  }> = []

  for (let i = 0; i < 6; i++) {
    const col = i % 3
    const row = Math.floor(i / 3)
    const zx = (col - 1) * (ZONE_W + ZONE_GAP_X)
    const zz = (row - 0.5) * (ZONE_D + ZONE_GAP_Z)

    const pad = new THREE.Mesh(new THREE.PlaneGeometry(ZONE_W + 0.08, ZONE_D + 0.08), matPlinthDark)
    pad.rotation.x = -Math.PI / 2
    pad.position.set(zx, PIN_PLINTH_H + 0.003, zz)
    pad.receiveShadow = true
    addSeams(pad, 0x9e988c, 0.6)
    g1.add(pad)

    const cageGeo = new THREE.BoxGeometry(ZONE_W + 0.08, 1.0, ZONE_D + 0.08)
    cageGeo.translate(0, 0.5, 0)
    const cageMat = new THREE.LineBasicMaterial({ color: 0x64748b, transparent: true, opacity: 0.45 })
    const cage = new THREE.LineSegments(new THREE.EdgesGeometry(cageGeo), cageMat)
    cage.position.set(zx, PIN_PLINTH_H, zz)
    g1.add(cage)

    const datumMat = new THREE.MeshBasicMaterial({
      color: 0xcbd5e1,
      transparent: true,
      opacity: 0.22,
      side: THREE.DoubleSide,
      depthWrite: false,
    })
    const datum = new THREE.Mesh(new THREE.PlaneGeometry(ZONE_W + 0.06, ZONE_D + 0.06), datumMat)
    datum.rotation.x = -Math.PI / 2
    datum.position.set(zx, PIN_PLINTH_H + 1.0, zz)
    g1.add(datum)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(ZONE_W + 0.14, 3.0, ZONE_D + 0.14),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.set(zx, PIN_PLINTH_H + 1.5, zz)
    g1.add(hit)
    regHit(hit, 0, i)

    pinZones.push({ zx, zz, cage, cageMat, datum, datumMat, curBaseH: 1.0, tgtBaseH: 1.0 })

    const stepX = ZONE_W / PIN_COLS
    const stepZ = ZONE_D / PIN_ROWS
    for (let r = 0; r < PIN_ROWS; r++) {
      for (let c = 0; c < PIN_COLS; c++) {
        const px = zx - ZONE_W / 2 + (c + 0.5) * stepX
        const pz = zz - ZONE_D / 2 + (r + 0.5) * stepZ
        const ring = Math.min(c, r, PIN_COLS - 1 - c, PIN_ROWS - 1 - r)
        const crownFactor = ring === 0 ? 0.68 : ring === 1 ? 0.88 : 1.0
        const diag = (px + pz * 0.85) * 0.5
        pinMeta.push({ mIdx: i, px, pz, ring, crownFactor, diag, curH: 0.08, velH: 0, tgtH: 1.0 })
      }
    }
  }

  const pinGeo = new THREE.CylinderGeometry(0.032, 0.032, 1.0, 8)
  pinGeo.translate(0, 0.5, 0)
  const pinMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.22,
    metalness: 0.12,
    clearcoat: 0.85,
    clearcoatRoughness: 0.1,
    envMapIntensity: 1.18,
  })
  const pinInst = new THREE.InstancedMesh(pinGeo, pinMat, PIN_TOTAL)
  pinInst.castShadow = true
  pinInst.receiveShadow = true
  pinInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g1.add(pinInst)

  const capGeo = new THREE.CylinderGeometry(0.033, 0.033, 0.016, 8)
  const capMat = new THREE.MeshStandardMaterial({
    color: 0xffffff,
    roughness: 0.16,
    metalness: 0.72,
    envMapIntensity: 1.4,
  })
  const capInst = new THREE.InstancedMesh(capGeo, capMat, PIN_TOTAL)
  capInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g1.add(capInst)

  for (let i = 0; i < PIN_TOTAL; i++) {
    pinInst.setColorAt(i, C_COBALT)
    capInst.setColorAt(i, C_COBALT_TIP)
  }

  const pinState = { waveTime: 99 }

  // =========================================================================
  // 02 — OCR STRATA (26 optical plates + flatbed laser bar)
  // =========================================================================
  const g2 = new THREE.Group()
  scene.add(g2)
  groups.push(g2)

  const OCR_W = 6.4
  const OCR_D = 2.8
  const OCR_BASE_H = 0.14
  const OCR_LAYERS = 26
  const OCR_Y0 = 0.22
  const OCR_Y1 = 3.18
  const OCR_STEP = (OCR_Y1 - OCR_Y0) / (OCR_LAYERS - 1)

  const ocrBase = new THREE.Mesh(new THREE.BoxGeometry(OCR_W, OCR_BASE_H, OCR_D), matPlinth)
  ocrBase.position.set(0, OCR_BASE_H / 2, 0)
  ocrBase.castShadow = true
  ocrBase.receiveShadow = true
  addSeams(ocrBase, 0xb8b2a6, 0.9)
  g2.add(ocrBase)

  const rodGeo = new THREE.CylinderGeometry(0.036, 0.036, 3.36, 12)
  for (const [rx, rz] of [
    [-3.02, -1.22],
    [3.02, -1.22],
    [-3.02, 1.22],
    [3.02, 1.22],
  ]) {
    const r = new THREE.Mesh(rodGeo, matMetal)
    r.position.set(rx, OCR_BASE_H + 1.68, rz)
    r.castShadow = true
    g2.add(r)
  }

  const plateGeo = new THREE.PlaneGeometry(OCR_W - 0.12, OCR_D - 0.12)
  const plateMat = makeFrostedGlass(0.085, 0xdde5f0)
  const plateEdgePts: THREE.Vector3[] = []
  const phw = (OCR_W - 0.12) / 2
  const phd = (OCR_D - 0.12) / 2
  for (let l = 0; l < OCR_LAYERS; l++) {
    const y = OCR_Y0 + l * OCR_STEP
    const p = new THREE.Mesh(plateGeo, plateMat)
    p.rotation.x = -Math.PI / 2
    p.position.y = y
    g2.add(p)
    plateEdgePts.push(
      new THREE.Vector3(-phw, y, -phd),
      new THREE.Vector3(phw, y, -phd),
      new THREE.Vector3(phw, y, -phd),
      new THREE.Vector3(phw, y, phd),
      new THREE.Vector3(phw, y, phd),
      new THREE.Vector3(-phw, y, phd),
      new THREE.Vector3(-phw, y, phd),
      new THREE.Vector3(-phw, y, -phd),
    )
  }
  g2.add(
    new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(plateEdgePts),
      new THREE.LineBasicMaterial({ color: 0x94a3b8, transparent: true, opacity: 0.28 }),
    ),
  )

  const WAFER_W = 0.72
  const WAFER_D = 1.95
  const WAFER_H = 0.042
  const scanBump = buildScanlineBumpTexture()
  const waferGeo = new THREE.BoxGeometry(WAFER_W, WAFER_H, WAFER_D)
  const waferMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.24,
    metalness: 0.08,
    bumpMap: scanBump,
    bumpScale: 0.012,
    clearcoat: 0.85,
    clearcoatRoughness: 0.12,
    envMapIntensity: 1.2,
  })
  const waferInst = new THREE.InstancedMesh(waferGeo, waferMat, 6 * OCR_LAYERS)
  waferInst.castShadow = true
  waferInst.receiveShadow = true
  waferInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g2.add(waferInst)

  const waferMeta: Array<{
    mIdx: number
    lIdx: number
    bx: number
    y: number
    curScale: number
    tgtScale: number
    isGhost: boolean
  }> = []
  const ocrBays: Array<{
    bx: number
    bCage: THREE.LineSegments
    bCageMat: THREE.LineBasicMaterial
    curBaseH: number
    tgtBaseH: number
    tgtLayers: number
    baseLayers: number
  }> = []

  for (let i = 0; i < 6; i++) {
    const bx = (i - 2.5) * 0.96
    const bCageGeo = new THREE.BoxGeometry(WAFER_W + 0.08, 1.0, WAFER_D + 0.08)
    bCageGeo.translate(0, 0.5, 0)
    const bCageMat = new THREE.LineBasicMaterial({ color: 0x64748b, transparent: true, opacity: 0.45 })
    const bCage = new THREE.LineSegments(new THREE.EdgesGeometry(bCageGeo), bCageMat)
    bCage.position.set(bx, OCR_Y0 - 0.02, 0)
    g2.add(bCage)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(0.88, 3.3, 2.2),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.set(bx, 1.7, 0)
    g2.add(hit)
    regHit(hit, 1, i)

    ocrBays.push({
      bx,
      bCage,
      bCageMat,
      curBaseH: 1.0,
      tgtBaseH: 1.0,
      tgtLayers: 14,
      baseLayers: 14,
    })

    for (let l = 0; l < OCR_LAYERS; l++) {
      waferMeta.push({
        mIdx: i,
        lIdx: l,
        bx,
        y: OCR_Y0 + l * OCR_STEP + 0.025,
        curScale: 1,
        tgtScale: 1,
        isGhost: false,
      })
      waferInst.setColorAt(i * OCR_LAYERS + l, C_COBALT)
    }
  }

  const scanGrp = new THREE.Group()
  const scanCore = new THREE.Mesh(
    new THREE.BoxGeometry(OCR_W + 0.04, 0.026, 0.08),
    new THREE.MeshBasicMaterial({ color: 0x2563eb }),
  )
  scanCore.position.z = OCR_D / 2
  const scanCoreB = scanCore.clone()
  scanCoreB.position.z = -OCR_D / 2
  const scanRibbon = new THREE.Mesh(
    new THREE.PlaneGeometry(OCR_W - 0.06, OCR_D - 0.06),
    new THREE.MeshBasicMaterial({
      color: 0x60a5fa,
      transparent: true,
      opacity: 0.16,
      side: THREE.DoubleSide,
      depthWrite: false,
    }),
  )
  scanRibbon.rotation.x = -Math.PI / 2
  scanGrp.add(scanCore, scanCoreB, scanRibbon)
  g2.add(scanGrp)

  const ocrState = { zipTime: 99, idlePhase: 0, scanY: 1.5 }

  // =========================================================================
  // 03 — PUNCH-CARD LOOM (1,296 bit-cells)
  // =========================================================================
  const g3 = new THREE.Group()
  scene.add(g3)
  groups.push(g3)

  const PC_COLS = 12
  const PC_ROWS = 18
  const PC_TOTAL = 6 * PC_COLS * PC_ROWS
  const TAB_W = 1.08
  const TAB_H = 2.08
  const TAB_T = 0.045
  const RAIL_TOP_Y = 3.12

  const topRail = new THREE.Mesh(new THREE.CylinderGeometry(0.032, 0.032, 7.6, 14), matMetal)
  topRail.rotation.z = Math.PI / 2
  topRail.rotation.y = -0.22
  topRail.position.set(0, RAIL_TOP_Y, 0)
  topRail.castShadow = true
  g3.add(topRail)

  const cellGeo = new THREE.BoxGeometry(0.064, 0.082, 0.056)
  const cellMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.22,
    metalness: 0.1,
    clearcoat: 0.85,
    clearcoatRoughness: 0.1,
    envMapIntensity: 1.2,
  })
  const cellInst = new THREE.InstancedMesh(cellGeo, cellMat, PC_TOTAL)
  cellInst.castShadow = true
  cellInst.receiveShadow = true
  cellInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g3.add(cellInst)

  const pcTablets: Array<{
    divLine: THREE.Line
    divMat: THREE.LineBasicMaterial
    tx: number
    ty: number
    tz: number
    curDivY: number
    tgtDivY: number
    tgtCount: number
    baseCount: number
  }> = []

  const pcMeta: Array<{
    mIdx: number
    r: number
    wx: number
    wy: number
    wz: number
    rotY: number
    flipAngle: number
    stateCode: 0 | 1 | 2
  }> = []
  const wirePts: THREE.Vector3[] = []

  for (let i = 0; i < 6; i++) {
    const u = i - 2.5
    const tx = u * 1.18
    const tz = u * 0.26
    const ty = 1.52

    const tab = new THREE.Mesh(new THREE.BoxGeometry(TAB_W, TAB_H, TAB_T), matPlinth)
    tab.position.set(tx, ty, tz)
    tab.rotation.y = -0.18
    tab.castShadow = true
    tab.receiveShadow = true
    addSeams(tab, 0x9e988c, 0.85)
    g3.add(tab)

    wirePts.push(new THREE.Vector3(tx, ty + TAB_H / 2, tz), new THREE.Vector3(tx, RAIL_TOP_Y, tz))
    wirePts.push(new THREE.Vector3(tx, 0.005, tz), new THREE.Vector3(tx, ty - TAB_H / 2, tz))

    const divGeo = new THREE.BufferGeometry().setFromPoints([
      new THREE.Vector3(-TAB_W / 2 - 0.06, 0, TAB_T / 2 + 0.015),
      new THREE.Vector3(TAB_W / 2 + 0.06, 0, TAB_T / 2 + 0.015),
    ])
    const divMat = new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.48 })
    const divLine = new THREE.Line(divGeo, divMat)
    tab.add(divLine)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(TAB_W + 0.15, TAB_H + 0.2, 0.35),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.copy(tab.position)
    hit.rotation.y = tab.rotation.y
    g3.add(hit)
    regHit(hit, 2, i)

    pcTablets.push({
      divLine,
      divMat,
      tx,
      ty,
      tz,
      curDivY: 0,
      tgtDivY: 0,
      tgtCount: 100,
      baseCount: 100,
    })

    const stepX = (TAB_W - 0.14) / PC_COLS
    const stepY = (TAB_H - 0.18) / PC_ROWS
    const cosR = Math.cos(-0.18)
    const sinR = Math.sin(-0.18)
    for (let r = 0; r < PC_ROWS; r++) {
      for (let c = 0; c < PC_COLS; c++) {
        const lx = -(TAB_W - 0.14) / 2 + (c + 0.5) * stepX
        const ly = -(TAB_H - 0.18) / 2 + (r + 0.5) * stepY
        const wx = tx + lx * cosR
        const wz = tz - lx * sinR
        const wy = ty + ly
        pcMeta.push({
          mIdx: i,
          r,
          wx,
          wy,
          wz,
          rotY: -0.18,
          flipAngle: 0,
          stateCode: 0,
        })
        cellInst.setColorAt(i * 216 + r * PC_COLS + c, C_EMPTY_CELL)
      }
    }
  }

  g3.add(
    new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(wirePts),
      new THREE.LineBasicMaterial({ color: 0x64748b, transparent: true, opacity: 0.42 }),
    ),
  )

  const pcState = { waveTime: 99 }

  // =========================================================================
  // 04 — CONTOUR QUARRY (CNC Stepped Terrace Block, 18 tiers/bay)
  // =========================================================================
  const g4 = new THREE.Group()
  scene.add(g4)
  groups.push(g4)

  const Q_W = 6.8
  const Q_D = 4.0
  const Q_H = 0.2
  const Q_DATUM_Y = 1.15
  const Q_TIERS = 18

  // Open-bay architectural slab frame (perimeter rails + inner crossbars) so downward basins never z-fight
  const bayStepX = 1.9 + 0.28
  const railZGeom = new THREE.BoxGeometry(Q_W, Q_H, 0.28)
  for (const rz of [-Q_D / 2 + 0.14, 0, Q_D / 2 - 0.14]) {
    const rail = new THREE.Mesh(railZGeom, matPlinth)
    rail.position.set(0, Q_DATUM_Y - Q_H / 2, rz)
    rail.castShadow = true
    rail.receiveShadow = true
    addSeams(rail, 0xb8b2a6, 0.85)
    g4.add(rail)
  }
  const strutXGeom = new THREE.BoxGeometry(0.24, Q_H, Q_D - 0.56)
  for (const sx of [-Q_W / 2 + 0.12, -bayStepX / 2, bayStepX / 2, Q_W / 2 - 0.12]) {
    const strut = new THREE.Mesh(strutXGeom, matPlinth)
    strut.position.set(sx, Q_DATUM_Y - Q_H / 2, 0)
    strut.castShadow = true
    strut.receiveShadow = true
    addSeams(strut, 0xb8b2a6, 0.85)
    g4.add(strut)
  }

  const pierGeo = new THREE.BoxGeometry(0.28, Q_DATUM_Y - Q_H, 0.28)
  for (const [px, pz] of [
    [-3.2, -1.8],
    [3.2, -1.8],
    [-3.2, 1.8],
    [3.2, 1.8],
  ]) {
    const p = new THREE.Mesh(pierGeo, matPlinthDark)
    p.position.set(px, (Q_DATUM_Y - Q_H) / 2, pz)
    p.castShadow = true
    p.receiveShadow = true
    addSeams(p, 0xa8a295, 0.8)
    g4.add(p)
  }

  const qTickPts: THREE.Vector3[] = []
  for (let i = 0; i <= 24; i++) {
    const x = lerp(-Q_W / 2, Q_W / 2, i / 24)
    const len = i % 4 === 0 ? 0.14 : 0.06
    qTickPts.push(new THREE.Vector3(x, Q_DATUM_Y + 0.004, Q_D / 2), new THREE.Vector3(x, Q_DATUM_Y + 0.004, Q_D / 2 + len))
    qTickPts.push(new THREE.Vector3(x, Q_DATUM_Y + 0.004, -Q_D / 2), new THREE.Vector3(x, Q_DATUM_Y + 0.004, -Q_D / 2 - len))
  }
  g4.add(
    new THREE.LineSegments(
      new THREE.BufferGeometry().setFromPoints(qTickPts),
      new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.24 }),
    ),
  )

  const QB_W = 1.9
  const QB_D = 1.56
  const tierGeo = new THREE.BoxGeometry(1, 0.055, 1)
  const tierMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.28,
    metalness: 0.06,
    clearcoat: 0.65,
    clearcoatRoughness: 0.16,
    envMapIntensity: 1.05,
  })
  const tierInst = new THREE.InstancedMesh(tierGeo, tierMat, 6 * Q_TIERS)
  tierInst.castShadow = true
  tierInst.receiveShadow = true
  tierInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g4.add(tierInst)

  const qBays: Array<{
    bx: number
    bz: number
    glassMat: THREE.MeshPhysicalMaterial
    curSigned: number
    tgtSigned: number
  }> = []
  const qMeta: Array<{
    mIdx: number
    t: number
    frac: number
    bx: number
    bz: number
    sx: number
    sz: number
  }> = []

  for (let i = 0; i < 6; i++) {
    const col = i % 3
    const row = Math.floor(i / 3)
    const bx = (col - 1) * (QB_W + 0.28)
    const bz = (row - 0.5) * (QB_D + 0.3)

    const glassMat = makeFrostedGlass(0.0, 0xcbd5e1)
    const glass = new THREE.Mesh(new THREE.PlaneGeometry(QB_W + 0.04, QB_D + 0.04), glassMat)
    glass.rotation.x = -Math.PI / 2
    glass.position.set(bx, Q_DATUM_Y + 0.006, bz)
    addSeams(glass, 0x94a3b8, 0.55)
    g4.add(glass)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(QB_W + 0.14, 2.8, QB_D + 0.14),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.set(bx, Q_DATUM_Y + 0.2, bz)
    g4.add(hit)
    regHit(hit, 3, i)

    qBays.push({ bx, bz, glassMat, curSigned: 0, tgtSigned: 0 })

    for (let t = 0; t < Q_TIERS; t++) {
      const frac = t / (Q_TIERS - 1)
      const scale = lerp(1.0, 0.22, frac)
      qMeta.push({ mIdx: i, t, frac, bx, bz, sx: QB_W * scale, sz: QB_D * scale })
      tierInst.setColorAt(i * Q_TIERS + t, C_COBALT)
    }
  }

  const cncMat = new THREE.MeshBasicMaterial({
    color: 0x3b82f6,
    transparent: true,
    opacity: 0,
    side: THREE.DoubleSide,
    depthWrite: false,
  })
  const cncPlane = new THREE.Mesh(new THREE.PlaneGeometry(Q_D + 0.4, 2.4), cncMat)
  cncPlane.rotation.y = Math.PI / 2
  cncPlane.position.set(-4, Q_DATUM_Y, 0)
  g4.add(cncPlane)
  const qState = { scanTime: 99 }

  // =========================================================================
  // 05 — VECTOR LATTICE (1,200 semantic nodes)
  // =========================================================================
  const g5 = new THREE.Group()
  scene.add(g5)
  groups.push(g5)

  const VL_W = 6.2
  const VL_H = 3.2
  const VL_D = 3.2
  const cubeGeo = new THREE.BoxGeometry(VL_W, VL_H, VL_D)
  cubeGeo.translate(0, VL_H / 2 + 0.04, 0)
  g5.add(
    new THREE.LineSegments(
      new THREE.EdgesGeometry(cubeGeo),
      new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.2 }),
    ),
  )

  const vlFloor = new THREE.Mesh(new THREE.PlaneGeometry(VL_W, VL_D), matPlinth)
  vlFloor.rotation.x = -Math.PI / 2
  vlFloor.position.y = 0.01
  vlFloor.receiveShadow = true
  addSeams(vlFloor, 0xb8b2a6, 0.7)
  g5.add(vlFloor)

  const VL_PER_COL = 200
  const VL_TOTAL = 6 * VL_PER_COL
  const nodeGeo = new THREE.OctahedronGeometry(0.042, 0)
  const nodeMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.18,
    metalness: 0.14,
    clearcoat: 0.9,
    clearcoatRoughness: 0.08,
    envMapIntensity: 1.3,
  })
  const nodeInst = new THREE.InstancedMesh(nodeGeo, nodeMat, VL_TOTAL)
  nodeInst.castShadow = true
  nodeInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g5.add(nodeInst)

  const FIL_PER_COL = 160
  const filPos = new Float32Array(6 * FIL_PER_COL * 2 * 3)
  const filGeo = new THREE.BufferGeometry()
  filGeo.setAttribute('position', new THREE.BufferAttribute(filPos, 3))
  const filMat = new THREE.LineBasicMaterial({ color: 0x2563eb, transparent: true, opacity: 0.22 })
  g5.add(new THREE.LineSegments(filGeo, filMat))

  const vlCols: Array<{
    cx: number
    cz: number
    bCage: THREE.LineSegments
    bMat: THREE.LineBasicMaterial
    crown: THREE.Mesh
    crownMat: THREE.MeshBasicMaterial
    curH: number
    tgtH: number
    curBaseH: number
    tgtBaseH: number
    curSpread: number
    tgtSpread: number
  }> = []

  const vlNodes: Array<{
    mIdx: number
    n: number
    uY: number
    angle: number
    rad: number
    burstDir: THREE.Vector3
    phase: number
    wx: number
    wy: number
    wz: number
  }> = []

  for (let i = 0; i < 6; i++) {
    const col = i % 3
    const row = Math.floor(i / 3)
    const cx = (col - 1) * 1.88
    const cz = (row - 0.5) * 1.36

    const bGeo = new THREE.BoxGeometry(1.12, 1.0, 0.96)
    bGeo.translate(0, 0.5, 0)
    const bMat = new THREE.LineBasicMaterial({ color: 0x64748b, transparent: true, opacity: 0.36 })
    const bCage = new THREE.LineSegments(new THREE.EdgesGeometry(bGeo), bMat)
    bCage.position.set(cx, 0.04, cz)
    g5.add(bCage)

    const crownMat = new THREE.MeshBasicMaterial({
      color: 0x60a5fa,
      transparent: true,
      opacity: 0.42,
      side: THREE.DoubleSide,
      depthWrite: false,
    })
    const crown = new THREE.Mesh(new THREE.PlaneGeometry(0.86, 0.72), crownMat)
    crown.rotation.x = -Math.PI / 2
    crown.position.set(cx, 1.5, cz)
    g5.add(crown)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(1.3, 3.1, 1.1),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.set(cx, 1.55, cz)
    g5.add(hit)
    regHit(hit, 4, i)

    vlCols.push({
      cx,
      cz,
      bCage,
      bMat,
      crown,
      crownMat,
      curH: 1.5,
      tgtH: 1.5,
      curBaseH: 1.5,
      tgtBaseH: 1.5,
      curSpread: 0.5,
      tgtSpread: 0.5,
    })

    for (let n = 0; n < VL_PER_COL; n++) {
      const angle = n * 2.39996
      const rad = Math.sqrt(((n % 25) + 1) / 25)
      const uY = n / (VL_PER_COL - 1)
      const pseudoA = Math.sin((n + 1) * 12.9898 + i * 78.233)
      const burstDir = new THREE.Vector3(
        Math.cos(angle) * (0.6 + rad),
        pseudoA * 0.65,
        Math.sin(angle) * (0.6 + rad),
      )
      vlNodes.push({
        mIdx: i,
        n,
        uY,
        angle,
        rad,
        burstDir,
        phase: n * 0.41 + i,
        wx: cx,
        wy: 0.5,
        wz: cz,
      })
      nodeInst.setColorAt(i * VL_PER_COL + n, C_COBALT)
    }
  }
  const vlState = { burst: 0 }

  // =========================================================================
  // 06 — CAPILLARY RACK (432 glass capillaries)
  // =========================================================================
  const g6 = new THREE.Group()
  scene.add(g6)
  groups.push(g6)

  const CR_W = 6.8
  const CR_D = 2.8
  const CR_BASE_H = 0.2
  const CR_TUBE_H = 2.95

  const crBase = new THREE.Mesh(new THREE.BoxGeometry(CR_W, CR_BASE_H, CR_D), matPlinth)
  crBase.position.set(0, CR_BASE_H / 2, 0)
  crBase.castShadow = true
  crBase.receiveShadow = true
  addSeams(crBase, 0xb8b2a6, 0.9)
  g6.add(crBase)

  const postGeo = new THREE.CylinderGeometry(0.04, 0.04, 1.65, 12)
  for (const [px, pz] of [
    [-3.16, -1.16],
    [3.16, -1.16],
    [-3.16, 1.16],
    [3.16, 1.16],
  ]) {
    const p = new THREE.Mesh(postGeo, matMetal)
    p.position.set(px, CR_BASE_H + 0.825, pz)
    p.castShadow = true
    g6.add(p)
  }

  const bridge = new THREE.Mesh(
    new THREE.BoxGeometry(CR_W - 0.16, 0.035, CR_D - 0.16),
    makeFrostedGlass(0.24, 0xdde5f0),
  )
  bridge.position.set(0, CR_BASE_H + 1.52, 0)
  addSeams(bridge, 0x94a3b8, 0.65)
  g6.add(bridge)

  const CR_COLS = 6
  const CR_ROWS = 12
  const CR_TOTAL = 6 * CR_COLS * CR_ROWS

  const outerGeo = new THREE.CylinderGeometry(0.036, 0.036, CR_TUBE_H, 10, 1, true)
  outerGeo.translate(0, CR_TUBE_H / 2, 0)
  const outerMat = new THREE.MeshPhysicalMaterial({
    color: 0xe2e8f0,
    roughness: 0.14,
    metalness: 0.05,
    clearcoat: 1.0,
    clearcoatRoughness: 0.06,
    envMapIntensity: 1.3,
    transparent: true,
    opacity: 0.24,
    depthWrite: false,
    side: THREE.DoubleSide,
  })
  const outerInst = new THREE.InstancedMesh(outerGeo, outerMat, CR_TOTAL)
  g6.add(outerInst)

  const liqGeo = new THREE.CylinderGeometry(0.025, 0.025, 1.0, 10)
  liqGeo.translate(0, 0.5, 0)
  const liqMat = new THREE.MeshPhysicalMaterial({
    color: 0xffffff,
    roughness: 0.16,
    metalness: 0.06,
    clearcoat: 0.9,
    clearcoatRoughness: 0.06,
    envMapIntensity: 1.25,
  })
  const liqInst = new THREE.InstancedMesh(liqGeo, liqMat, CR_TOTAL)
  liqInst.castShadow = true
  liqInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g6.add(liqInst)

  const menGeo = new THREE.CylinderGeometry(0.029, 0.025, 0.022, 10)
  const menMat = new THREE.MeshBasicMaterial({ color: 0xffffff })
  const menInst = new THREE.InstancedMesh(menGeo, menMat, CR_TOTAL)
  menInst.instanceMatrix.setUsage(THREE.DynamicDrawUsage)
  g6.add(menInst)

  const crClusters: Array<{
    cx: number
    ring: THREE.Line
    ringMat: THREE.LineBasicMaterial
    curBaseY: number
    tgtBaseY: number
    curH: number
    tgtH: number
  }> = []

  const crMeta: Array<{
    mIdx: number
    tx: number
    tz: number
    dome: number
    phase: number
    curH: number
    velH: number
    tgtH: number
  }> = []

  for (let i = 0; i < 6; i++) {
    const cx = (i - 2.5) * 1.02
    const cw = 0.66
    const cd = 1.88

    const ringPts = [
      new THREE.Vector3(-cw / 2 - 0.05, 0, -cd / 2 - 0.05),
      new THREE.Vector3(cw / 2 + 0.05, 0, -cd / 2 - 0.05),
      new THREE.Vector3(cw / 2 + 0.05, 0, cd / 2 + 0.05),
      new THREE.Vector3(-cw / 2 - 0.05, 0, cd / 2 + 0.05),
      new THREE.Vector3(-cw / 2 - 0.05, 0, -cd / 2 - 0.05),
    ]
    const ringMat = new THREE.LineBasicMaterial({ color: 0x0f172a, transparent: true, opacity: 0.52 })
    const ring = new THREE.Line(new THREE.BufferGeometry().setFromPoints(ringPts), ringMat)
    ring.position.set(cx, CR_BASE_H + 1.0, 0)
    g6.add(ring)

    const hit = new THREE.Mesh(
      new THREE.BoxGeometry(0.84, 3.2, 2.1),
      new THREE.MeshBasicMaterial({ visible: false }),
    )
    hit.position.set(cx, 1.7, 0)
    g6.add(hit)
    regHit(hit, 5, i)

    crClusters.push({ cx, ring, ringMat, curBaseY: 1.2, tgtBaseY: 1.2, curH: 1.2, tgtH: 1.2 })

    for (let r = 0; r < CR_ROWS; r++) {
      for (let c = 0; c < CR_COLS; c++) {
        const idx = i * 72 + r * CR_COLS + c
        const u = c / (CR_COLS - 1) - 0.5
        const v = r / (CR_ROWS - 1) - 0.5
        const tx = cx + u * cw
        const tz = v * cd
        const dome = 1.0 - (u * u * 0.35 + v * v * 0.25)

        _obj.position.set(tx, CR_BASE_H, tz)
        _obj.rotation.set(0, 0, 0)
        _obj.scale.set(1, 1, 1)
        _obj.updateMatrix()
        outerInst.setMatrixAt(idx, _obj.matrix)

        crMeta.push({ mIdx: i, tx, tz, dome, phase: u * 4 + v * 5 + i, curH: 0.2, velH: 0, tgtH: 1.2 })
        liqInst.setColorAt(idx, C_COBALT)
        menInst.setColorAt(idx, C_COBALT_TIP)
      }
    }
  }
  outerInst.instanceMatrix.needsUpdate = true

  groups.forEach((g, i) => {
    g.visible = i === 0
  })

  // ResizeObserver bounded strictly to container (preserves page scroll & mobile width)
  let viewW = 900
  let viewH = 540

  function handleResize() {
    if (!renderer) return
    const rect = stageWrap.getBoundingClientRect()
    viewW = Math.max(1, Math.round(rect.width))
    viewH = Math.max(1, Math.round(rect.height))
    camera.aspect = viewW / viewH
    if (viewW >= 780) {
      camera.setViewOffset(viewW, viewH, -125, 0, viewW, viewH)
    } else {
      camera.clearViewOffset()
    }
    camera.updateProjectionMatrix()
    renderer.setSize(viewW, viewH, false)
  }

  const ro = new ResizeObserver(handleResize)
  ro.observe(stageWrap)
  handleResize()

  // Pointer picking & locking
  const raycaster = new THREE.Raycaster()
  const pointer = new THREE.Vector2(-9, -9)
  let pointerIn = false
  let downX = 0
  let downY = 0
  let lastPicked = -1

  const onPointerMove = (e: PointerEvent) => {
    const rect = canvas.getBoundingClientRect()
    pointer.x = ((e.clientX - rect.left) / rect.width) * 2 - 1
    pointer.y = -((e.clientY - rect.top) / rect.height) * 2 + 1
    pointerIn = true
  }
  const onPointerLeave = () => {
    pointerIn = false
    if (lastPicked >= 0) {
      lastPicked = -1
      callbacks.onHoverMetric(-1)
    }
  }
  const onPointerDown = (e: PointerEvent) => {
    downX = e.clientX
    downY = e.clientY
  }
  const onPointerUp = (e: PointerEvent) => {
    if (Math.hypot(e.clientX - downX, e.clientY - downY) < 5 && lastPicked >= 0) {
      callbacks.onToggleLockMetric(lastPicked)
    }
  }

  canvas.addEventListener('pointermove', onPointerMove)
  canvas.addEventListener('pointerleave', onPointerLeave)
  canvas.addEventListener('pointerdown', onPointerDown)
  canvas.addEventListener('pointerup', onPointerUp)

  let selectedIdx = -1
  let visIdx = 0
  let targetConceptIdx = 0
  let switchAnim: { outIdx: number; inIdx: number; phase: 'out' | 'in'; t: number } | null = null
  let simActiveUntilMs = performance.now() + 2600
  let lastSimStateKey = ''

  const markDirty = (ms = 1800) => {
    simActiveUntilMs = Math.max(simActiveUntilMs, performance.now() + ms)
  }

  function replaySignature() {
    if (reducedMotion) return
    markDirty(2000)
    if (visIdx === 0) pinState.waveTime = 0
    if (visIdx === 1) ocrState.zipTime = 0
    if (visIdx === 2) pcState.waveTime = 0
    if (visIdx === 3) qState.scanTime = 0
    if (visIdx === 4) vlState.burst = 1.0
    if (visIdx === 5) {
      crMeta.forEach((m) => {
        m.velH -= 4.5 * Math.sin(m.phase + 1.2)
      })
    }
  }

  function applyRows(rows: StageMetricDatum[], animate: boolean) {
    activeRows = rows
    markDirty(animate ? 2000 : 120)
    if (!rows.length) return

    rows.forEach((r, i) => {
      pinZones[i].tgtBaseH = lerp(0.32, 2.35, r.normFrom)
      if (!animate) pinZones[i].curBaseH = pinZones[i].tgtBaseH
    })
    for (let i = 0; i < pinMeta.length; i++) {
      const pm = pinMeta[i]
      const r = rows[pm.mIdx]
      pm.tgtH = lerp(0.32, 2.35, r.normTo) * pm.crownFactor
      if (!animate) pm.curH = pm.tgtH
    }

    rows.forEach((r, i) => {
      const b = ocrBays[i]
      b.baseLayers = Math.max(2, Math.round(r.normFrom * OCR_LAYERS))
      b.tgtLayers = Math.max(2, Math.round(r.normTo * OCR_LAYERS))
      b.tgtBaseH = b.baseLayers * OCR_STEP + 0.04
      if (!animate) b.curBaseH = b.tgtBaseH
      for (let l = 0; l < OCR_LAYERS; l++) {
        const wm = waferMeta[i * OCR_LAYERS + l]
        if (l < b.tgtLayers) {
          wm.tgtScale = 1.0
          wm.isGhost = false
        } else if (l < b.baseLayers) {
          wm.tgtScale = 0.88
          wm.isGhost = true
        } else {
          wm.tgtScale = 0.001
          wm.isGhost = false
        }
        if (!animate) wm.curScale = wm.tgtScale
      }
    })

    rows.forEach((r, i) => {
      const t = pcTablets[i]
      t.baseCount = Math.round(r.normFrom * 216)
      t.tgtCount = Math.round(r.normTo * 216)
      t.tgtDivY = lerp(-TAB_H / 2 + 0.1, TAB_H / 2 - 0.1, r.normFrom)
      if (!animate) t.curDivY = t.tgtDivY
      for (let k = 0; k < 216; k++) {
        const cm = pcMeta[i * 216 + k]
        if (k < t.tgtCount) cm.stateCode = 1
        else if (k < t.baseCount && r.isWin) cm.stateCode = 2
        else cm.stateCode = 0
      }
    })

    rows.forEach((r, i) => {
      const qb = qBays[i]
      const s = r.signedImp
      qb.tgtSigned = Math.sign(s) * Math.pow(Math.abs(s), 0.72)
      if (!animate) qb.curSigned = qb.tgtSigned
    })

    rows.forEach((r, i) => {
      const c = vlCols[i]
      c.tgtBaseH = lerp(0.45, 2.75, r.normFrom)
      c.tgtH = lerp(0.45, 2.75, r.normTo)
      c.tgtSpread = r.polarity === 1 ? 0.34 : r.polarity === -1 ? 0.56 : 0.45
      if (!animate) {
        c.curBaseH = c.tgtBaseH
        c.curH = c.tgtH
        c.curSpread = c.tgtSpread
      }
    })

    rows.forEach((r, i) => {
      const cl = crClusters[i]
      cl.tgtBaseY = CR_BASE_H + lerp(0.28, 2.65, r.normFrom)
      cl.tgtH = lerp(0.28, 2.65, r.normTo)
      if (!animate) {
        cl.curBaseY = cl.tgtBaseY
        cl.curH = cl.tgtH
      }
      for (let k = 0; k < 72; k++) {
        const cm = crMeta[i * 72 + k]
        cm.tgtH = cl.tgtH * cm.dome
        if (!animate) cm.curH = cm.tgtH
      }
    })

    if (animate) replaySignature()
  }

  function updatePinArt(dt: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    pinState.waveTime += dt
    const wt = pinState.waveTime / 0.9
    const waveDiag = lerp(-3.6, 3.6, clamp(wt, 0, 1))
    const waveActive = wt >= 0 && wt <= 1.25

    for (let i = 0; i < 6; i++) {
      const z = pinZones[i]
      z.curBaseH = lerp(z.curBaseH, z.tgtBaseH, k)
      z.cage.scale.y = z.curBaseH
      z.datum.position.y = PIN_PLINTH_H + z.curBaseH
      const dim = act >= 0 && act !== i
      z.cageMat.opacity = dim ? 0.12 : 0.48
      z.datumMat.opacity = dim ? 0.06 : 0.22
      const r = activeRows[i]
      const topH = r ? lerp(0.32, 2.35, r.normTo) : 1.0
      anchors[i].set(z.zx, PIN_PLINTH_H + Math.max(topH, z.curBaseH) + 0.08, z.zz)
    }

    for (let i = 0; i < PIN_TOTAL; i++) {
      const pm = pinMeta[i]
      if (!waveActive || pm.diag <= waveDiag) {
        const f = (pm.tgtH - pm.curH) * 92 - pm.velH * 10.5
        pm.velH += f * dt
        pm.curH += pm.velH * dt
      }
      const h = Math.max(0.03, pm.curH)
      _obj.position.set(pm.px, PIN_PLINTH_H, pm.pz)
      _obj.rotation.set(0, 0, 0)
      _obj.scale.set(1, h, 1)
      _obj.updateMatrix()
      pinInst.setMatrixAt(i, _obj.matrix)

      _obj.position.set(pm.px, PIN_PLINTH_H + h + 0.008, pm.pz)
      _obj.scale.set(1, 1, 1)
      _obj.updateMatrix()
      capInst.setMatrixAt(i, _obj.matrix)

      const r = activeRows[pm.mIdx]
      const dim = act >= 0 && act !== pm.mIdx
      const tCol = clamp((h / 2.35) * 0.7 + (pm.ring / 8) * 0.3, 0, 1)
      evalGradColor(_col, r ? r.isWin : true, r ? r.isEven : false, tCol)
      if (dim) _col.lerp(C_ALABASTER, 0.72)
      pinInst.setColorAt(i, _col)

      const pulse = waveActive ? Math.exp(-Math.pow((pm.diag - waveDiag) * 3.2, 2)) : 0
      _col2.copy(r && r.isWin ? C_COBALT_LIGHT : C_SLATE_LIGHT).lerp(C_COBALT_TIP, pulse * 0.9)
      if (dim) _col2.lerp(C_ALABASTER, 0.7)
      capInst.setColorAt(i, _col2)
    }
    pinInst.instanceMatrix.needsUpdate = true
    capInst.instanceMatrix.needsUpdate = true
    if (pinInst.instanceColor) pinInst.instanceColor.needsUpdate = true
    if (capInst.instanceColor) capInst.instanceColor.needsUpdate = true
  }

  function updateOcrStrata(dt: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    ocrState.zipTime += dt
    ocrState.idlePhase += dt * 0.85
    const zipping = ocrState.zipTime < 0.85
    const scanY = zipping
      ? lerp(OCR_Y0, OCR_Y1, easeOutCubic(ocrState.zipTime / 0.85))
      : lerp(OCR_Y0, OCR_Y1, 0.5 + 0.5 * Math.sin(ocrState.idlePhase))
    ocrState.scanY = scanY
    scanGrp.position.y = scanY

    for (let i = 0; i < 6; i++) {
      const b = ocrBays[i]
      b.curBaseH = lerp(b.curBaseH, b.tgtBaseH, k)
      b.bCage.scale.y = b.curBaseH
      b.bCageMat.opacity = act >= 0 && act !== i ? 0.12 : 0.48
      anchors[i].set(b.bx, OCR_Y0 + Math.max(b.tgtLayers, b.baseLayers) * OCR_STEP + 0.1, 0)
    }

    for (let i = 0; i < waferMeta.length; i++) {
      const wm = waferMeta[i]
      if (!zipping || wm.y <= scanY + 0.12) {
        wm.curScale = lerp(wm.curScale, wm.tgtScale, k)
      }
      const s = wm.curScale
      _obj.position.set(wm.bx, wm.y, 0)
      _obj.rotation.set(0, 0, 0)
      _obj.scale.set(s, s < 0.02 ? 0.001 : 1, s)
      _obj.updateMatrix()
      waferInst.setMatrixAt(i, _obj.matrix)

      const r = activeRows[wm.mIdx]
      const dim = act >= 0 && act !== wm.mIdx
      const glow = Math.exp(-Math.pow((wm.y - scanY) * 5.0, 2))
      if (wm.isGhost) {
        _col.setHex(0xcbd5e1)
      } else {
        evalGradColor(_col, r ? r.isWin : true, r ? r.isEven : false, wm.lIdx / (OCR_LAYERS - 1))
        _col.lerp(C_COBALT_TIP, glow * 0.55)
      }
      if (dim) _col.lerp(C_ALABASTER, 0.74)
      waferInst.setColorAt(i, _col)
    }
    waferInst.instanceMatrix.needsUpdate = true
    if (waferInst.instanceColor) waferInst.instanceColor.needsUpdate = true
  }

  function updatePunchCard(dt: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    pcState.waveTime += dt
    const wt = pcState.waveTime / 0.85
    const waveRow = lerp(-2, PC_ROWS + 2, clamp(wt, 0, 1))
    const waving = wt >= 0 && wt <= 1.15

    for (let i = 0; i < 6; i++) {
      const t = pcTablets[i]
      t.curDivY = lerp(t.curDivY, t.tgtDivY, k)
      t.divLine.position.y = t.curDivY
      t.divMat.opacity = act >= 0 && act !== i ? 0.14 : 0.52
      anchors[i].set(t.tx, t.ty + TAB_H / 2 + 0.08, t.tz)
    }

    for (let i = 0; i < PC_TOTAL; i++) {
      const cm = pcMeta[i]
      const targetFlip = waving && Math.abs(cm.r - waveRow) < 1.8 ? Math.PI : 0
      cm.flipAngle = lerp(cm.flipAngle, targetFlip, Math.min(1, dt * 16))

      _obj.position.set(cm.wx, cm.wy, cm.wz)
      _obj.rotation.set(cm.flipAngle, cm.rotY, 0)
      const sc = cm.stateCode === 1 ? 1.0 : cm.stateCode === 2 ? 0.52 : 0.25
      _obj.scale.set(sc, sc, cm.stateCode === 1 ? 1.0 : 0.35)
      _obj.updateMatrix()
      cellInst.setMatrixAt(i, _obj.matrix)

      const r = activeRows[cm.mIdx]
      const dim = act >= 0 && act !== cm.mIdx
      if (cm.stateCode === 1) {
        evalGradColor(_col, r ? r.isWin : true, r ? r.isEven : false, cm.r / (PC_ROWS - 1))
      } else if (cm.stateCode === 2) {
        _col.setHex(0x94a3b8)
      } else {
        _col.copy(C_EMPTY_CELL)
      }
      if (dim) _col.lerp(C_ALABASTER, 0.72)
      cellInst.setColorAt(i, _col)
    }
    cellInst.instanceMatrix.needsUpdate = true
    if (cellInst.instanceColor) cellInst.instanceColor.needsUpdate = true
  }

  function updateContourQuarry(dt: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    qState.scanTime += dt
    const st = qState.scanTime / 0.9
    const scanX = lerp(-Q_W / 2 - 0.6, Q_W / 2 + 0.6, clamp(st, 0, 1))
    if (st >= 0 && st <= 1) {
      cncPlane.position.x = scanX
      cncMat.opacity = Math.sin(st * Math.PI) * 0.34
    } else {
      cncMat.opacity = 0
    }

    for (let i = 0; i < 6; i++) {
      const qb = qBays[i]
      if (st >= 1 || qb.bx <= scanX) {
        qb.curSigned = lerp(qb.curSigned, qb.tgtSigned, k)
      }
      qb.glassMat.opacity = qb.curSigned < -0.02 ? 0.3 : 0.0
      const peakH = qb.curSigned * 1.15
      anchors[i].set(qb.bx, Q_DATUM_Y + Math.max(0.15, peakH + 0.08), qb.bz)
    }

    for (let i = 0; i < qMeta.length; i++) {
      const qm = qMeta[i]
      const qb = qBays[qm.mIdx]
      const totalH = qb.curSigned * 1.12
      const yOff = (totalH * (qm.t + 0.5)) / Q_TIERS
      const thick = Math.max(0.012, (Math.abs(totalH) / Q_TIERS) * 0.94)

      _obj.position.set(qm.bx, Q_DATUM_Y + yOff, qm.bz)
      _obj.rotation.set(0, 0, 0)
      _obj.scale.set(qm.sx, thick / 0.055, qm.sz)
      _obj.updateMatrix()
      tierInst.setMatrixAt(i, _obj.matrix)

      const r = activeRows[qm.mIdx]
      const dim = act >= 0 && act !== qm.mIdx
      evalGradColor(_col, qb.curSigned >= 0, r ? r.isEven : false, qm.frac)
      if (dim) _col.lerp(C_ALABASTER, 0.72)
      tierInst.setColorAt(i, _col)
    }
    tierInst.instanceMatrix.needsUpdate = true
    if (tierInst.instanceColor) tierInst.instanceColor.needsUpdate = true
  }

  function updateVectorLattice(dt: number, tSec: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    vlState.burst = Math.max(0, vlState.burst - dt * 1.45)
    const burstEnv = Math.sin(vlState.burst * Math.PI)
    filMat.opacity = 0.22 * (1 - burstEnv * 0.85)

    for (let i = 0; i < 6; i++) {
      const c = vlCols[i]
      c.curH = lerp(c.curH, c.tgtH, k)
      c.curBaseH = lerp(c.curBaseH, c.tgtBaseH, k)
      c.curSpread = lerp(c.curSpread, c.tgtSpread, k)
      c.bCage.scale.y = c.curBaseH
      c.crown.position.y = 0.04 + c.curH
      const r = activeRows[i]
      const dim = act >= 0 && act !== i
      c.bMat.opacity = dim ? 0.08 : 0.36
      c.crownMat.opacity = dim ? 0.1 : 0.44
      c.crownMat.color.setHex(r && r.isWin ? 0x60a5fa : 0x94a3b8)
      anchors[i].set(c.cx, 0.04 + c.curH + 0.08, c.cz)
    }

    for (let i = 0; i < VL_TOTAL; i++) {
      const vn = vlNodes[i]
      const c = vlCols[vn.mIdx]
      const driftX = Math.sin(tSec * 1.3 + vn.phase) * 0.025
      const driftZ = Math.cos(tSec * 1.1 + vn.phase) * 0.025
      const r = vn.rad * c.curSpread
      const bx = vn.burstDir.x * burstEnv * 1.65
      const by = vn.burstDir.y * burstEnv * 1.25
      const bz = vn.burstDir.z * burstEnv * 1.65

      vn.wx = c.cx + Math.cos(vn.angle + tSec * 0.12) * r + driftX + bx
      vn.wy = Math.max(0.08, 0.06 + vn.uY * c.curH + by)
      vn.wz = c.cz + Math.sin(vn.angle + tSec * 0.12) * r + driftZ + bz

      _obj.position.set(vn.wx, vn.wy, vn.wz)
      _obj.rotation.set(tSec * 0.5 + vn.phase, tSec * 0.4, 0)
      _obj.scale.setScalar(1.0 - burstEnv * 0.25)
      _obj.updateMatrix()
      nodeInst.setMatrixAt(i, _obj.matrix)

      const row = activeRows[vn.mIdx]
      const dim = act >= 0 && act !== vn.mIdx
      evalGradColor(_col, row ? row.isWin : true, row ? row.isEven : false, vn.uY)
      if (dim) _col.lerp(C_ALABASTER, 0.74)
      nodeInst.setColorAt(i, _col)
    }
    nodeInst.instanceMatrix.needsUpdate = true
    if (nodeInst.instanceColor) nodeInst.instanceColor.needsUpdate = true

    let ptr = 0
    for (let i = 0; i < 6; i++) {
      const base = i * VL_PER_COL
      for (let f = 0; f < FIL_PER_COL; f++) {
        const a = vlNodes[base + f]
        const b = vlNodes[base + ((f + 13) % VL_PER_COL)]
        filPos[ptr++] = a.wx
        filPos[ptr++] = a.wy
        filPos[ptr++] = a.wz
        filPos[ptr++] = b.wx
        filPos[ptr++] = b.wy
        filPos[ptr++] = b.wz
      }
    }
    filGeo.attributes.position.needsUpdate = true
  }

  function updateCapillaryRack(dt: number, tSec: number, act: number) {
    const k = 1 - Math.pow(0.002, dt)
    for (let i = 0; i < 6; i++) {
      const cl = crClusters[i]
      cl.curBaseY = lerp(cl.curBaseY, cl.tgtBaseY, k)
      cl.ring.position.y = cl.curBaseY
      cl.ringMat.opacity = act >= 0 && act !== i ? 0.12 : 0.52
      anchors[i].set(cl.cx, Math.max(CR_BASE_H + cl.tgtH, cl.curBaseY) + 0.12, 0)
    }

    for (let i = 0; i < CR_TOTAL; i++) {
      const cm = crMeta[i]
      const f = (cm.tgtH - cm.curH) * 58 - cm.velH * 7.5
      cm.velH += f * dt
      cm.curH += cm.velH * dt
      const ripple = reducedMotion ? 0 : Math.sin(tSec * 2.1 + cm.phase) * 0.018
      const h = clamp(cm.curH + ripple, 0.05, CR_TUBE_H - 0.08)

      _obj.position.set(cm.tx, CR_BASE_H, cm.tz)
      _obj.rotation.set(0, 0, 0)
      _obj.scale.set(1, h, 1)
      _obj.updateMatrix()
      liqInst.setMatrixAt(i, _obj.matrix)

      _obj.position.set(cm.tx, CR_BASE_H + h + 0.01, cm.tz)
      _obj.scale.set(1, 1, 1)
      _obj.updateMatrix()
      menInst.setMatrixAt(i, _obj.matrix)

      const r = activeRows[cm.mIdx]
      const dim = act >= 0 && act !== cm.mIdx
      evalGradColor(_col, r ? r.isWin : true, r ? r.isEven : false, clamp(h / 2.6, 0, 1))
      if (dim) _col.lerp(C_ALABASTER, 0.72)
      liqInst.setColorAt(i, _col)

      _col2.copy(r && r.isWin ? C_COBALT_TIP : C_SLATE_LIGHT)
      if (dim) _col2.lerp(C_ALABASTER, 0.72)
      menInst.setColorAt(i, _col2)
    }
    liqInst.instanceMatrix.needsUpdate = true
    menInst.instanceMatrix.needsUpdate = true
    if (liqInst.instanceColor) liqInst.instanceColor.needsUpdate = true
    if (menInst.instanceColor) menInst.instanceColor.needsUpdate = true
  }

  function updateLeader(act: number) {
    if (act < 0 || viewW < 780 || switchAnim) {
      callbacks.onLeaderFrame({
        visible: false,
        anchorX: -20,
        anchorY: -20,
        elbowY: 0,
        endX: 0,
        alignRight: false,
        viewWidth: viewW,
      })
      return
    }
    _v1.copy(anchors[act]).project(camera)
    if (_v1.z < -1 || _v1.z > 1) {
      callbacks.onLeaderFrame({
        visible: false,
        anchorX: -20,
        anchorY: -20,
        elbowY: 0,
        endX: 0,
        alignRight: false,
        viewWidth: viewW,
      })
      return
    }
    const sx = (_v1.x * 0.5 + 0.5) * viewW
    const sy = (-_v1.y * 0.5 + 0.5) * viewH
    const goRight = sx < viewW * 0.68
    const elbowY = clamp(sy - 40, 82, viewH - 96)
    const endX = goRight ? Math.min(viewW - 28, sx + 185) : Math.max(296, sx - 185)
    callbacks.onLeaderFrame({
      visible: true,
      anchorX: sx,
      anchorY: sy,
      elbowY,
      endX,
      alignRight: !goRight,
      viewWidth: viewW,
    })
  }

  applyRows(initialRows, false)
  updatePinArt(0.05, -1)

  let rafId = 0
  let disposed = false
  let inViewport = true
  let lastNow = performance.now()
  let lastRender = 0

  const scheduleTick = () => {
    if (!disposed && inViewport && rafId === 0) {
      lastNow = performance.now()
      rafId = window.requestAnimationFrame(tick)
    }
  }

  const io = new IntersectionObserver(
    (entries) => {
      const visible = entries.some((entry) => entry.isIntersecting)
      inViewport = visible
      if (visible) {
        markDirty(400)
        scheduleTick()
      } else if (rafId) {
        window.cancelAnimationFrame(rafId)
        rafId = 0
      }
    },
    { threshold: 0.02 },
  )
  io.observe(stageWrap)

  const tick = (now: number) => {
    rafId = 0
    if (disposed || !inViewport) return
    rafId = window.requestAnimationFrame(tick)

    if (isSoftware && now - lastRender < 100) return
    lastRender = now

    const dt = Math.min((now - lastNow) / 1000, 0.05)
    lastNow = now
    const tSec = now * 0.001

    if (camGoal.active) {
      const kc = 1 - Math.pow(0.0012, dt)
      camera.position.lerp(camGoal.pos, kc)
      controls.target.lerp(camGoal.target, kc)
      if (camera.position.distanceTo(camGoal.pos) < 0.02) camGoal.active = false
    }
    controls.update()

    if (switchAnim) {
      markDirty(1400)
      if (switchAnim.phase === 'out') {
        switchAnim.t += dt / 0.2
        const p = clamp(switchAnim.t, 0, 1)
        const e = easeInCubic(p)
        const og = groups[switchAnim.outIdx]
        og.scale.setScalar(lerp(1, 0.88, e))
        og.position.y = -e * 0.45
        if (p >= 1) {
          og.visible = false
          og.scale.setScalar(1)
          og.position.y = 0
          visIdx = switchAnim.inIdx
          const ig = groups[visIdx]
          ig.visible = true
          ig.scale.setScalar(0.88)
          ig.position.y = -0.45
          switchAnim.phase = 'in'
          switchAnim.t = 0
          replaySignature()
        }
      } else {
        switchAnim.t += dt / 0.34
        const p = clamp(switchAnim.t, 0, 1)
        const e = easeOutCubic(p)
        const ig = groups[switchAnim.inIdx]
        ig.scale.setScalar(lerp(0.88, 1, e))
        ig.position.y = -(1 - e) * 0.45
        if (p >= 1) {
          ig.scale.setScalar(1)
          ig.position.y = 0
          switchAnim = null
        }
      }
    }

    if (pointerIn && !switchAnim) {
      raycaster.setFromCamera(pointer, camera)
      const hits = raycaster.intersectObjects(hitLists[visIdx], false)
      const nextIdx =
        hits.length > 0 && typeof hits[0].object.userData.metricIndex === 'number'
          ? (hits[0].object.userData.metricIndex as number)
          : -1
      if (nextIdx !== lastPicked) {
        lastPicked = nextIdx
        callbacks.onHoverMetric(nextIdx)
      }
    }

    const act = selectedIdx
    const simKey = `${visIdx}:${act}`
    const continuousConcept = !reducedMotion && (visIdx === 1 || visIdx === 4 || visIdx === 5)
    if (simKey !== lastSimStateKey || now < simActiveUntilMs || continuousConcept) {
      lastSimStateKey = simKey
      if (visIdx === 0) updatePinArt(dt, act)
      else if (visIdx === 1) updateOcrStrata(dt, act)
      else if (visIdx === 2) updatePunchCard(dt, act)
      else if (visIdx === 3) updateContourQuarry(dt, act)
      else if (visIdx === 4) updateVectorLattice(dt, tSec, act)
      else updateCapillaryRack(dt, tSec, act)
    }

    updateLeader(act)
    renderer.render(scene, camera)
  }

  scheduleTick()
  const entranceTimer = window.setTimeout(replaySignature, 220)

  return {
    setRows(rows, animate = true) {
      applyRows(rows, animate)
    },
    setConcept(idx) {
      const clamped = clamp(idx, 0, STAGE_CONCEPTS.length - 1)
      targetConceptIdx = clamped
      markDirty(1800)
      const c = STAGE_CONCEPTS[clamped].cam
      camGoal.pos.set(...c.pos)
      camGoal.target.set(...c.target)
      camGoal.active = true
      controls.maxPolarAngle = clamped === 3 ? Math.PI * 0.56 : Math.PI * 0.485
      if (clamped !== visIdx) {
        switchAnim = { outIdx: visIdx, inIdx: clamped, phase: 'out', t: 0 }
      }
    },
    setSelectedIdx(idx) {
      selectedIdx = idx
      markDirty(450)
    },
    setAutoOrbit(enabled) {
      controls.autoRotate = enabled && !reducedMotion
    },
    replaySignature,
    resetCamera() {
      const c = STAGE_CONCEPTS[targetConceptIdx].cam
      camGoal.pos.set(...c.pos)
      camGoal.target.set(...c.target)
      camGoal.active = true
    },
    dispose() {
      disposed = true
      window.clearTimeout(entranceTimer)
      window.cancelAnimationFrame(rafId)
      io.disconnect()
      ro.disconnect()
      canvas.removeEventListener('pointermove', onPointerMove)
      canvas.removeEventListener('pointerleave', onPointerLeave)
      canvas.removeEventListener('pointerdown', onPointerDown)
      canvas.removeEventListener('pointerup', onPointerUp)
      controls.dispose()
      scanBump?.dispose()
      envTex.dispose()
      scene.traverse((obj) => {
        if (obj instanceof THREE.Mesh || obj instanceof THREE.Line || obj instanceof THREE.LineSegments) {
          obj.geometry?.dispose()
          if (Array.isArray(obj.material)) {
            obj.material.forEach((m) => m.dispose())
          } else {
            obj.material?.dispose()
          }
        }
      })
      renderer.dispose()
    },
  }
}
