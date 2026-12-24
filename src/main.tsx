import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { DemoRecorderStage, type DemoSceneId } from './components/DemoRecorderStage'
import { SpeedInsights } from '@vercel/speed-insights/react'
import { Analytics } from '@vercel/analytics/react'

const recordScene =
  typeof window !== 'undefined' ? new URLSearchParams(window.location.search).get('record') : null

const VALID_SCENES = new Set<DemoSceneId>(['gmail', 'excel', 'ocr', 'mcp'])

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    {recordScene && VALID_SCENES.has(recordScene as DemoSceneId) ? (
      <DemoRecorderStage scene={recordScene as DemoSceneId} />
    ) : (
      <App />
    )}
    <SpeedInsights />
    <Analytics />
  </StrictMode>,
)
