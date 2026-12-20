import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import './index.css'
import App from './App.tsx'
import { Onboarding } from './Onboarding.tsx'
import { Preferences } from './Preferences.tsx'

const hash = window.location.hash
const RootComponent =
  hash === '#onboarding' ? Onboarding : hash === '#preferences' ? Preferences : App

createRoot(document.getElementById('root')!).render(
  <StrictMode>
    <RootComponent />
  </StrictMode>,
)
