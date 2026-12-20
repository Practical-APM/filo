# DESIGN_SYSTEM.md — Filo (`Fi/o`) Visual Identity & Interaction Spec

Filo should feel like **Wispr Flow meets Scandinavian industrial design**: warm ivory surfaces, crisp dark-charcoal ink, airy light-weight typography, subtle tactile borders, and zero visual clutter.

---

## 1. Recommended Design Skills for IDE Execution
Before building the landing page or desktop overlay, activate or reference these design disciplines:
- `frontend-design` & `ui-ux-pro-max` — for high-craft, non-generic light-mode surfaces and spacing.
- `web-typography` — for optical sizing, tracking, and light-weight Scandinavian font hierarchy.
- `micro-interactions` — for sub-150ms spring physics, voice waveform states, and tactile drag-out feedback.
- `accessibility-wcag` — to ensure warm ivory + dark slate text maintains `>= 7:1` (AAA) primary contrast.

---

## 2. Brand Identity & `Fi/o` Wordmark
- **Wordmark:** `Fi/o`
  - `Fi` and `o` are set in **Medium (500)** dark ink (`#141413`).
  - The `/` slash is set in **Light (300)** with the canonical warm terracotta accent (`#D97757`, tilted slightly at `12deg` for optical balance).
- **App Icon (macOS Squircle / Windows Tray):**
  - Warm ivory squircle (`#FAF8F5`) with a subtle `1px` inner highlight and crisp dark-ink `Fi/o` monogram centered.
  - Menu bar / tray icon: Minimal monochrome `Fi/o` glyph (adapts automatically to macOS light/dark menu bar).

---

## 3. Color Palette (Warm Ivory Scandinavian Theme)

| Token | Hex | Usage |
| :--- | :--- | :--- |
| `--bg-canvas` | `#FAF8F5` | Primary warm ivory background (landing page & overlay base) |
| `--bg-surface` | `#FFFFFF` | Elevated cards, search input well, active result row |
| `--bg-subtle` | `#F2EFE9` | Hover states, keyboard shortcut badges, subtle pills |
| `--border-hairline` | `rgba(20, 20, 19, 0.08)` | Crisp 1px structural borders |
| `--border-focus` | `rgba(20, 20, 19, 0.22)` | Active input or dragged card outline |
| `--ink-primary` | `#141413` | Primary headings, filenames, typed queries (warm obsidian, never harsh `#000`) |
| `--ink-secondary` | `#57534E` | File paths, matched snippets, secondary copy |
| `--ink-muted` | `#8C877E` | Placeholders, timestamps, shortcut hints |
| `--accent-voice` | `#D97757` | Warm terracotta pulse for active voice recording waveform |
| `--accent-match` | `#E8F0FE` / `#1E40AF` | Subtle highlight for matched Excel cells & search terms |
| `--accent-success` | `#15803D` | Verified local/offline status dot |

---

## 4. Typography (Scandinavian Editorial & Utility)
- **Primary Sans (UI & Headings):** `Inter` or `Plus Jakarta Sans` (fallback: `-apple-system, BlinkMacSystemFont, sans-serif`).
  - **Scandinavian Weight Rule:** Favor **Light (300)** and **Regular (400)** for large headlines (`-0.03em` tracking) and body text, paired with **Medium (500)** strictly for filenames and primary actions. Avoid heavy `700`/`800` bold weights.
- **Monospace (Paths, Excel Cells, Hotkeys):** `JetBrains Mono` or `Geist Mono` (`11.5px–12.5px`, `400` weight).

---

## 5. Desktop Overlay Geometry & Interaction States

### Window Dimensions
- **Width:** `640px` fixed.
- **Height:** `68px` (empty/idle) expanding smoothly up to `440px` max (5–6 visible result cards).
- **Surface:** `rgba(250, 248, 245, 0.92)` with native macOS vibrancy / `backdrop-filter: blur(24px)`, `16px` border radius, `1px solid rgba(20,20,19,0.09)`, and soft ambient shadow (`0 24px 64px rgba(20, 20, 19, 0.14)`).

### Core States
1. **Typing State:** Clean single-line input (`18px`, weight `400`), left `Fi/o` subtle mark, right mic toggle button. Results filter live on every keystroke.
2. **Voice State:** Holding or tapping mic smoothly morphs the right side into a minimal 5-bar terracotta (`#D97757`) audio waveform; live transcribed words stream directly into the input.
3. **Result Card Anatomy (Height `60px`):**
   - **Left:** Crisp file-type icon (PDF, XLSX, DOCX, MD).
   - **Center:** Filename (`14px`, `#141413`, weight `500`) + single-line context subtitle (`12px`, `#57534E`)—for Excel hits, show a compact pill: `Sheet1 · Row 412 · Invoice_ID: 8849`.
   - **Right:** Subtle 6-dot drag grip (`⋮⋮`) that highlights on hover + `↩ Copy` hint on the selected row.
4. **Drag-Out Feedback:** On mousedown + drag, the card lifts with a `0.98` scale micro-press, hands off to the native OS drag preview, and the overlay fades out (`120ms`).

### Keyboard Map
- `Option+Space` (remappable from menu bar tray settings; `Alt+Space` stubbed for Windows) — Wake / toggle overlay
- `Tab` (hold or tap-to-toggle while overlay is focused; zero extra OS permissions) — Default voice search trigger (`Fn` available as optional setting when Accessibility/Input Monitoring permissions are granted)
- `↑` / `↓` — Move selection
- `Enter` — Copy file handle to clipboard & dismiss
- `Esc` — Dismiss immediately

---

## 6. Root Landing Page Direction (`/`)
- **Aesthetic:** Warm ivory canvas (`#FAF8F5`), generous Scandinavian whitespace, dark-charcoal light-weight serif/sans hero headline.
- **Above the Fold:**
  - Minimal top bar: `Fi/o` wordmark on left, `Privacy` / `How it works` / `Download` on right.
  - Hero Headline: *"Press a key. Say the file. Drop it anywhere."*
  - Subhead: *"100% local voice and text file search with instant drag-and-drop. Built for speed."*
  - Primary CTA: `Download for macOS` (dark ink `#141413` pill button with ivory text) + secondary `Windows`.
  - Centerpiece: Interactive browser simulation of the `Fi/o` overlay so visitors feel the 3-second workflow before downloading.