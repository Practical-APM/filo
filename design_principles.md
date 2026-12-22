# Fi/o (`filo`) — Extracted Design Palette & UI Principles

This document extracts the live design tokens, typography, surfaces, file-type badges, motion primitives, and UX guardrails currently implemented across both the **Landing Page** ([src/](src/)) and the **Desktop App** ([desktop/src/](desktop/src/)).

---

## 1. Visual Identity & Aesthetic Direction
- **Theme:** Warm ivory Scandinavian editorial minimalism — soft off-white paper canvas, crisp white elevated cards, deep obsidian charcoal ink, hairline neutral borders, and calm cobalt blue accents.
- **Logo / Brand Mark:** Uses the custom image asset `/filo-logo.png` rendered without text wordmark clutter ([src/components/Wordmark.tsx](src/components/Wordmark.tsx), sizes `sm: 24px`, `md: 28px`, `lg: 32px`, and `24px` inside the desktop overlay).
- **Zero-Chrome Philosophy:** Avoid pill-bar wrappers around navigation, boxed feature walls beside demos, or heavy dark sidebars. Let typography, whitespace, and real interactive product stages carry hierarchy.

---

## 2. Canonical Color Palette

### Core Canvas, Surfaces & Ink
Both [src/index.css](src/index.css) and [desktop/src/index.css](desktop/src/index.css) share the exact same foundational CSS variables:

| Token | Hex / Value | Usage |
| :--- | :--- | :--- |
| `--bg-canvas` | `#FAF8F5` | Primary page background (Landing, `/roadmap`, `/mcp`, `/help`, `/admin`, Onboarding, Preferences) and frosted `97%` overlay fill (`bg-[#FAF8F5]/[0.97] backdrop-blur-2xl`). |
| `--bg-surface` | `#FFFFFF` | Elevated cards, modals, active selected overlay row, dropdown menus, form inputs, and toggle thumbs. |
| `--bg-subtle` | `#F2EFE9` | Subtle neutral badges, secondary button fills, mic idle pill (`bg-[#F2EFE9]/80`), and muted table headers. |
| Warm Stone Hover / Alt Surface | `#F5F2EC` | Interactive row/menu hover states (`hover:bg-[#F5F2EC]`). |
| Toggle Off Track | `#E4DFD7` | Unchecked switch background in [SliderToggle.tsx](desktop/src/components/SliderToggle.tsx). |
| `--ink-primary` | `#141413` | Primary headlines, body copy, filenames, dark primary buttons (`bg-[#141413] text-[#FAF8F5]`), and text selection ink. |
| `--ink-secondary` | `#57534E` | Follow-up prose, labels, helper copy, and secondary nav items. |
| `--ink-muted` | `#8C877E` | Timestamps, parent folder hints, placeholders, shortcut `<kbd>` hints, and subtle captions. |

### Brand Accent & Interactive Highlights
| Role | Hex / Value | Usage |
| :--- | :--- | :--- |
| Primary Brand Accent (`--accent-brand` / `--accent-voice`) | `#1D4ED8` | Hero italic emphasis (*"Just ask Filo."*), primary Download CTA (`bg-[#1D4ED8]`), active voice pulse/bars, active tab indicators, staged-file check badges, focus rings, and text links. |
| Primary CTA Hover | `#1E40AF` | Hover state for `#1D4ED8` CTA buttons (`hover:bg-[#1E40AF]`). |
| Soft Cobalt Tint (`--accent-tint`) | `#EFF6FF` | Selected/staged row background (`bg-[#EFF6FF]/65`), info banners, active menu cards, and PDF icon background. |
| Badge Cobalt Tint | `#EEF2FF` | Platform badge pills (`.dmg`, `.zip`) in header download menu. |
| Match Highlight Pill (`--accent-match-bg` / `--accent-match-ink`) | `#E8F0FE` / `#1E40AF` | Inline keyword highlight `<mark>` tags inside matched filenames and `[Sheet · Row]` cell badges ([desktop/src/App.tsx](desktop/src/App.tsx#L76-L80)). |
| Text Selection | `rgba(29, 78, 216, 0.16)` | Browser `::selection` highlight with `#141413` ink. |

### Semantic Status & File-Type Palette
Extracted directly from `FileIcon` in [desktop/src/App.tsx](desktop/src/App.tsx#L19-L37) and status banners across Onboarding, Preferences, Feedback, and Admin:

| Category | Background Hex | Foreground Hex | Usage |
| :--- | :--- | :--- | :--- |
| **Spreadsheets (`.xlsx`, `.xls`, `.csv`)** | `#EEF5F0` | `#15803D` | Spreadsheet file icons & "Complete / Active / Ready offline / Verified" badges. |
| **PDFs (`.pdf`)** | `#EFF6FF` | `#1D4ED8` | PDF file icons, OCR/MCP info badges. |
| **Images / Scans (`.png`, `.jpg`, `.heic`, `.tiff`, `.webp`, `.bmp`, `.gif`)** | `#FEF6E8` | `#B45309` | Receipt/image file icons, warning/setup banners (e.g., missing env var / pending config), with `#92400E` deep amber text where needed. |
| **Markdown / Text / Docs (default)** | `#F2EFE9` | `#57534E` | Text, Markdown, Word, and generic file icons. |
| **Errors / Blocked / Critical Alerts** | `#FEF2F2` | `#B91C1C` | Form validation errors, compliance alerts, and voice capture error callouts. |

---

## 3. Borders, Radii & Elevation Shadows

### Hairline Borders
- `--border-hairline`: `rgba(20, 20, 19, 0.08)` — card outlines, dividers, top bars, and default input wells.
- Overlay outer stroke: `rgba(20, 20, 19, 0.10)` ([desktop/src/App.tsx](desktop/src/App.tsx#L656)).
- Hover/active card border: `rgba(20, 20, 19, 0.12)` to `rgba(20, 20, 19, 0.14)`.
- `--border-focus`: `rgba(20, 20, 19, 0.22)` (with `#1D4ED8` / `rgba(29, 78, 216, 0.5)` focus rings on interactive inputs/switches).

### Corner Radii
- Inline highlight mark: `3px`
- Icon badge / staged tile (`h-8 w-8` / `h-9 w-9`): `8px`–`10px`
- Overlay result row / menu option: `10px`–`11px`
- Floating Spotlight-style search overlay: `16px`
- Editorial cards & modals: `16px`–`22px`
- Pills, primary CTAs, switches, and progress bars: `9999px` (`rounded-full`)

### Shadows
- **Desktop Overlay Window:** `0 22px 60px rgba(20, 20, 19, 0.16)` with `backdrop-blur-2xl`
- **Selected Row Card:** `0 2px 8px rgba(20, 20, 19, 0.04)`
- **Staged Multi-File Row:** `0 2px 8px rgba(29, 78, 216, 0.06)`
- **Primary Cobalt CTA (`#1D4ED8`):** `0 12px 28px rgba(29, 78, 216, 0.26)` (header/card CTAs: `0 10px 22px rgba(29, 78, 216, 0.22)`)
- **Dropdown / Modal Cards:** `0 22px 50px rgba(20, 20, 19, 0.12)` to `0 24px 60px rgba(20, 20, 19, 0.07)`

---

## 4. Typography System
All fonts are self-hosted offline in `public/fonts/*.woff2` (`@font-face` in both stylesheets):

| Role | Font Family | Weights & Styles | CSS Class / Application |
| :--- | :--- | :--- | :--- |
| **Editorial Display** | `'Fraunces', Georgia, serif` | Regular `400`, Medium `500`, + Italic `400..500` | `.font-editorial` — Hero `<h1>` (`36px` mobile → `66px` desktop, `leading-[1.06]`, `tracking-[-0.025em]`), page headings, workflow chapter headlines (`40px`, `leading-[1.08]`). Uses italic `#1D4ED8` phrase accents. |
| **UI & Body Sans** | `'Plus Jakarta Sans', -apple-system, BlinkMacSystemFont, sans-serif` (`Inter` included as fallback in desktop) | `400`–`600` | `.font-narrative` / default body, nav links, follow-up prose (`17.5px`, `leading-[1.65]`, `max-w-[36ch]`), overlay query input (`17px`), and Preferences/Onboarding controls. |
| **Monospace / Shortcuts / Metrics** | `'JetBrains Mono', ui-monospace, SFMono-Regular, Menlo, monospace` | `400`–`500` | `.font-mono`, `<code>`, `<kbd>` — keycaps (`⌥ Space`, `⌘↵`, `Tab`), benchmark tables, spreadsheet `[Sheet · Row]` pills, and MCP code snippets. |
| **Brand Script Accent** | `'Calligraffitti', Georgia, cursive` | `400` | `.font-logo` — bundled for display typography parity; UI logo itself renders `/filo-logo.png`. |

---

## 5. Motion & Micro-Interactions
- **Voice Waveform Bars (`.filo-wave-bar`):** `5` vertical bars (`w-[2.5px] rounded-full bg-[#1D4ED8]`), keyframe `filo-wave` scaling Y between `0.35` and `1.0` (`0.78s ease-in-out infinite`) in landing mocks, or live RMS-driven bar heights (`transition-transform duration-75`) in the desktop overlay.
- **Scroll-Locked Editorial Story Stage:** In [VideoShowcase.tsx](src/components/VideoShowcase.tsx), left-column copy fades and glides (`opacity`, `translateY`) strictly synced to vertical scroll across up to 5 chapters (`lg:h-[430vh]`) alongside a sticky physical `MacBookFrame` on the right (and stacks cleanly into vertical cards under `lg`).
- **Roadmap Flowchart Animation (`.filo-flow-line` / `.filo-phase-enter`):** Dashed SVG connectors (`stroke-dasharray: 7 7`, `1.3s linear infinite`) and soft `10px` upward reveal for phase details.
- **Slider Switch:** `h-[22px] w-[40px]` rounded track with smooth `200ms ease-out` `16px` white knob (`translate-x-[18px]`).

---

## 6. Cross-Surface Architecture & UX Principles
1. **Sub-3-Second Overlay Discipline ([desktop/src/App.tsx](desktop/src/App.tsx)):**
   - Fixed `640px` width, `68px` input well height, transparent Tauri backdrop (`bg-transparent` on `body`), `acceptFirstMouse: true` so the very first click initiates native drag-out.
   - Maximum **3 visible result rows** (`results.slice(0, 3)`) above an explicit `"No results found for …"` empty state — never show noisy low-confidence filler.
   - Immediate opacity fade (`duration-150`) and window dismissal on drop, `Esc`, or focus loss.
2. **Consent-First Desktop Setup ([desktop/src/Onboarding.tsx](desktop/src/Onboarding.tsx)):**
   - Maximum **2 steps**: flipping a Folder or Microphone slider triggers the OS permission prompt only on user consent, and users explicitly choose between **Manual Folders** (`+ Desktop`, `+ Documents`, `+ Downloads`, `+ Folder`) or **Full System Access**.
3. **Human, Plain-English Copy:**
   - Zero internal jargon in primary user copy (explain capabilities by everyday outcome—e.g. *“Stop digging through Downloads while someone waits on your reply”* rather than technical terms like `AXUIElement`, `FTS5`, or `RRF`).
   - Hide internal-only tooling (`/admin`) completely from landing navigation headers, footers, and public release notes.
4. **Responsive Web Layout:**
   - Landing uses a `1360px` max container (`1400px` for the MacBook showcase stage), `overflow-x: clip`, responsive mobile nav drawer below `md`, and vertical stacked workflow cards below `lg`.
