export interface StageMetricDatum {
  id: string
  name: string
  unitHint: 'Higher is better' | 'Lower is better'
  fromValueText: string
  toValueText: string
  deltaText: string
  isWin: boolean
  isEven: boolean
  polarity: -1 | 0 | 1
  normFrom: number
  normTo: number
  signedImp: number
}

export interface StageConceptSpec {
  code: string
  tab: string
  cam: {
    pos: [number, number, number]
    target: [number, number, number]
  }
}

export interface LeaderScreenProjection {
  visible: boolean
  anchorX: number
  anchorY: number
  elbowY: number
  endX: number
  alignRight: boolean
  viewWidth: number
}

export interface CobaltStageController {
  setRows: (rows: StageMetricDatum[], animate?: boolean) => void
  setConcept: (idx: number) => void
  setSelectedIdx: (idx: number) => void
  setAutoOrbit: (enabled: boolean) => void
  replaySignature: () => void
  resetCamera: () => void
  dispose: () => void
}

export const STAGE_CONCEPTS: StageConceptSpec[] = [
  { code: '01', tab: 'Pin-Art', cam: { pos: [6.4, 5.4, 7.6], target: [0.0, 0.9, 0.0] } },
  { code: '02', tab: 'OCR Strata', cam: { pos: [4.8, 3.6, 8.8], target: [0.0, 1.5, 0.0] } },
  { code: '03', tab: 'Punch-Card', cam: { pos: [5.4, 3.4, 8.6], target: [0.0, 1.45, 0.0] } },
  { code: '04', tab: 'Contour Quarry', cam: { pos: [6.6, 5.2, 7.4], target: [0.0, 1.05, 0.0] } },
  { code: '05', tab: 'Vector Lattice', cam: { pos: [5.8, 4.1, 7.8], target: [0.0, 1.4, 0.0] } },
  { code: '06', tab: 'Capillary Rack', cam: { pos: [4.6, 3.4, 8.8], target: [0.0, 1.45, 0.0] } },
]
