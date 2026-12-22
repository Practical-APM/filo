# Fi/o Mid-Product Plan: Honest Flaw Audit, Signup/Login Evolution, Privacy-Safe Telemetry & Non-Tech Feedback

**Author:** Product Management (Codebase Audit & Mid-Cycle Plan)  
**Scope:** Fi/o Desktop App (`desktop/`), Rust Core (`crates/core/`), Website (`src/`), Downloads & Distribution  
**Product Promise Check:** *100% local, strictly read-only, sub-3-second file reflex with zero file bytes or personal queries leaving the machine.*

---

## 1. Brutal PM Audit: Flaws, Unbaked & Half-Baked Features Found in the Wild

Before planning the next sprint, we audited every screen, button, IPC handler, workflow YAML, and landing page component in the repository. Below is every gap where shipped UI either misled users, dead-ended, or left backend work half-wired:

| Area | Half-Baked / Broken Behavior Found | User Impact | Status After This Audit |
| --- | --- | --- | --- |
| **Account OAuth (`Preferences.tsx`, `auth.rs`)** | "Continue with GitHub" & "Continue with Google" buttons rendered unconditionally even when `FILO_GITHUB_CLIENT_ID` / `FILO_GOOGLE_CLIENT_ID` were unset (`get_oauth_capabilities` existed in Rust but was never called!). Google PKCE skipped `state` CSRF verification, and `auth:device-code` had no UI listener so users never saw their GitHub verification code. | Clicking GitHub or Google immediately threw an internal developer error (`"requires FILO_GITHUB_CLIENT_ID. Use Local Profile sign-in for offline testing"`). Looked broken on day 1. | **Fixed in code:** UI now queries `get_oauth_capabilities`, shows an honest Local Profile explanation when cloud keys aren't bundled, listens to `auth:device-code` to render copyable codes, and enforces `state` matching on Google callbacks. Full brokered OAuth plan is in **Section 2**. |
| **Dead Telemetry Flag (`settings.rs`, `lib.rs`, `entitlements.rs`)** | `telemetryOptIn` & `LocalReflexStats` (`hotkey_wake_count`, `avg_wake_us`, `drop_count`, `last_search_to_drop_ms`) existed in Rust, but had **zero toggle in the UI** and weren't persisted across restarts (`telemetry_opt_in` stayed `false` forever). | PM & founders had zero visibility into real wake/drop health, and users couldn't inspect their own speed gains. | **Fixed in code (Local):** Persisted opt-in stats cleanly in `reflex_stats.json` (wipes on opt-out), added **Local Speed & Health Counters (Opt-In)** toggle & readouts inside **Command Center → Account & Privacy**. Remote reporting pipeline designed in **Section 3 & 4**. |
| **Unwired MCP Folder Scope (`lib.rs`, `Preferences.tsx`)** | Rust implemented `set_mcp_allowed_folders` and least-privilege `McpPolicy`, yet Command Center → MCP offered no UI to limit which folders AI agents could search. | Security-conscious users & teams couldn't restrict Claude/Cursor to a single work folder inside the app. | **Fixed in code:** Added **MCP Folder Scope** pills inside **Command Center → MCP** wired directly to `set_mcp_allowed_folders`. |
| **Silent In-App Update Download (`Preferences.tsx`)** | `lib.rs` emitted `updater:progress`, but `Preferences.tsx` didn't render progress—and `.github/workflows/release.yml` builds with `createUpdaterArtifacts: false` until `TAURI_SIGNING_PRIVATE_KEY` is added in GitHub Secrets. | Clicking "Check for Updates" will show an error/no-op until signed `latest.json` artifacts are published. | **Progress UI fixed in code.** Publishing `latest.json` & `.sig` requires setting signing secrets in [checklist_self.md](checklist_self.md). |
| **Non-macOS Copy & Tray Presets (`Onboarding.tsx`, `Preferences.tsx`, `App.tsx`, `lib.rs`)** | Screens hardcoded `"on your Mac"`, `"Full Mac"`, `"macOS System Default"`, `"⌘↵"`, and `"Option+Space"` tray items—even on Windows & Linux builds. | Windows & Linux users saw Mac-only keyboard glyphs and misleading Mac wording. | **Fixed in code:** Added OS detection helper (`platformCopy`) across Overlay, Onboarding, Command Center, and Tray presets (`Alt+Space` / `Ctrl+↵` on Win/Linux). |
| **Version Drift (`tauri.conf.json` vs Docs/Downloads)** | `tauri.conf.json` still said `"version": "0.2.0"` while release notes/CI were at `0.3.x`. Public site still points to committed `Filo_0.2.0_aarch64.dmg` + `.zip` Setup Kits requiring `git clone` for Windows/Linux. | Non-technical Windows/Linux users downloading `.zip` Setup Kits cannot run `powershell BUILD_WINDOWS.ps1` comfortably; they expect a direct `.exe` / `.AppImage` / `.deb`. | **Bumped `tauri.conf.json` to `0.3.2`.** Direct `.exe` / `.dmg` / `.AppImage` links wait on GitHub Release `v0.3.4` + signing (`checklist_self.md`). |
| **Landing Page Stale Counts & Unpublished SDK Framing** | `RoadmapPage.tsx` still said `"5 read-only tools"` instead of `"7"`. `McpPage.tsx` showed `@filo/mcp-client` & `filo_mcp` imports without noting local `.zip` installation before npm/PyPI publishing. Legacy unused pages (`OverviewPage.tsx`, `GuidePage.tsx`) sit unreferenced with `"Windows coming soon"` copy. | Confuses AI builders (`npm install @filo/mcp-client` fails until published) and contradicts Phase 3 docs. | **Roadmap count & SDK install guidance fixed now.** Legacy unreferenced files should be archived cleanly in next cleanup. |
| **Zero Bug / Complaint Channel** | Neither the desktop app nor the website had any way for a user to report a miss, crash, or complaint. | Silent churn—especially from non-technical users who will never open a raw GitHub issue from scratch. | **Built now:** Added the **Fix-It Card** (`Report Issue` tab + tray link + no-results/voice-error quick link + Website `FeedbackModal`). Details in **Section 5**. |
| **Local-Only Benchmark Uploads (`PerformancePage.tsx`)** | Users can upload `.json`/`.csv`/`.md` rig benchmarks to view on their screen (`localStorage`), but reports aren't persisted globally. | No central proof database across third-party Intel/AMD/Windows/Linux laptops yet. | **Planned (`checklist_self.md` §4):** Wire `POST /api/benchmarks` on Vercel + Supabase. |

---

## 2. Better Signup & Login UX (Post-Aha, Zero-Friction, Local-First)

### Why Our Current Auth Model Needs Rethinking
1. **Desktop utility users hate login walls:** People install Fi/o for a 3-second file reflex (`Option+Space` → drop). Putting sign-up before first search kills Day-0 activation.
2. **Never ship OAuth secrets in a desktop binary:** Desktop apps cannot keep a Google `client_secret` hidden. Relying on build-time env vars (`FILO_GITHUB_CLIENT_ID`) without a tiny auth broker caused our shipped OAuth buttons to fail out of the box.

### Target Signup & Login Flow ("Zero-Wall Onboarding → Optional Sync Account")
1. **Stage 0 — Zero-Account Install & Aha Moment:**
   - User installs `.dmg` / `.exe` / `.AppImage`, completes the 2-step **Consent-First Setup Wizard** (Folders + Mic + Offline Models), and drops their first file. **No email, password, or OAuth gate.**
2. **Stage 1 — Soft Value-Triggered Sign-In (After 3–5 Drops or Cloud Sync Need):**
   - Only ask to sign in when the user wants something that genuinely benefits from an account:
     - **Backup Preferences & Hotkeys** across Mac/Windows machines
     - **Verified Community Rig Badge** on the Performance leaderboard
     - **Team / Enterprise Seat Activation** (for org-wide MCP audit & curated connector packs)
     - **v2 Cloud Drive Connectors** (Google Drive / OneDrive indexing)
3. **Recommended Auth Architecture (Clean & Maintenance-Light):**
   - **Brokered Browser Sign-In (Supabase Auth or Auth.js on Vercel at `auth.filo.app`)** + custom deep-link callback (`filo://auth/callback?code=...&state=...`) or loopback `127.0.0.1` PKCE:
     - **Sign in with Google / GitHub / Magic Email Link (OTP)**: Click **Continue with Email / Google / GitHub** inside Command Center → opens system browser to `auth.filo.app` → sends short-lived PKCE token back to `filo://` or `http://127.0.0.1:<port>/callback`.
     - **6-Digit Backup Code Fallback:** If enterprise firewalls block loopback callbacks, display a 6-digit code in the browser (`ABC-123`) that the user pastes once into Command Center (just like GitHub Device Flow UI now wired in `Preferences.tsx`).
     - **Offline Local Profile Remains First-Class:** Users who want 100% air-gapped operation keep a Local Profile with zero network calls.
   - **Crucial Architectural Separation:** Store two separate identifiers so compliance stays airtight:
     - `account_id` (PII: name, email — used strictly for login, billing, cloud settings backup)
     - `telemetry_install_id` (random UUID rotated every 30 days on device — **never linked to email or account_id**).

---

## 3. PM Metrics Framework & Telemetry Execution Plan

### North Star Metric
**Weekly Successful Reflex Drops (WSRD):** Count of search/voice wakes per active device per week that finish in under 3 seconds with a real delivery action (`Drag-Out`, `Copy`, `⌘↵ Auto-Paste`, `Upload Dialog Inject`, or `Extension Attach`) — plus **Successful Local MCP Tool Calls** for AI-connected installs.

Why this North Star: Opening the bar or typing isn't value. **Attaching the file back into Chrome, Email, Slack, or Claude without opening Finder is the entire product.**

### Core Metrics Tree (Simple Definitions, Formulas & Targets)

| Pillar | Metric Name | Plain-English Definition & Formula | Target Gate |
| --- | --- | --- | --- |
| **Acquisition & Setup** | **Setup Completion Rate** | `% of first launches that pass Step 1 + Step 2 and authorize >= 1 folder` | >= **80%** |
| **Activation (Day 0)** | **First-Drop Activation** | `% of completed setups that achieve >= 1 Drop/Paste within 24 hours` | >= **65%** |
| **Speed Guardrails** | **Wake & Search Latency (p50 / p95)** | `Median & 95th-percentile time for Overlay Wake, Exact/Excel FTS, Hybrid Semantic, and Voice Processing` | Wake < **30 ms**, FTS < **2 ms**, Hybrid < **30 ms**, Warm Voice < **400 ms** |
| **Search & Voice Quality** | **Zero-Result Rate** | `% of submitted searches (> 2 chars) returning 0 results` | < **12%** |
| **Voice Quality** | **Voice Retry / Abandon Rate** | `% of voice sessions ending in Retry, Error, or Esc before selecting a result` | < **10%** |
| **Ranking Relevance** | **Rank-1 Hit Share** | `% of drops where the user picked Result #1 vs #2 or #3` | >= **70%** on Rank #1 |
| **Feature Adoption** | **Multi-File & Handoff Mix** | `% of drops using >= 2 staged files; % using Auto-Paste / Dialog Inject / Browser Extension` | Batch >= **15%**, Direct Handoff >= **35%** |
| **MCP Adoption** | **Active MCP Installs & Weekly Calls** | `% of installs with >= 1 connected client (Claude/Cursor/HTTP); median tool calls/week` | >= **20%** of technical installs |
| **Retention & Stability** | **D7 / D30 Dropper Retention** | `% of Week-0 installers completing >= 3 drops in Week 1 / Week 4; Crash-free session %` | D7 >= **45%**, Crash-free >= **99.7%** |

### How & When Telemetry Fires (Zero Performance Penalty)
1. **Opt-In First (No Silent Collection):**
   - `telemetryOptIn` defaults to `false` (already enforced in `settings.rs`).
   - Users can opt in cleanly during onboarding or Command Center → **Account & Privacy** (*"Help make Fi/o faster & catch voice misses (Anonymous numbers only — never filenames or search text)"*).
2. **When Events Are Recorded Locally (In-Memory Ring Buffer -> SQLite `telemetry_queue`):**
   - **Lifecycle:** `app_launched`, `onboarding_step_completed`, `models_downloaded` (duration + success/fail), `update_checked`.
   - **Search Session Summary (1 tiny summary ONLY when overlay dismisses — never per keystroke!):** `trigger_mode` (`hotkey_search` | `hotkey_voice` | `tab_voice` | `tray`), `wake_bucket`, `query_length_bucket`, `had_ocr_hit`, `had_cell_hit`, `result_count_bucket` (`0` | `1` | `2-3` | `4+`), `exit_action` (`drag` | `copy` | `auto_paste` | `dialog_inject` | `esc_abandon`), `selected_rank` (`1` | `2` | `3` | `none`), `staged_count`, `duration_ms_bucket`.
   - **Voice Outcome:** `voice_outcome` (`success` | `empty_silence` | `error` | `cancelled`), `mic_kind` (`builtin` | `usb` | `bluetooth_hfp`), `noise_mode`, `capture_duration_bucket`, `asr_ms_bucket`.
   - **MCP Summary (Hourly Aggregate):** `stdio_calls`, `http_calls`, `tool_counts_by_name` (`search_local_files`, `read_spreadsheet_rows`, etc.), `error_count`.
3. **Batching & Flush Schedule:**
   - Events accumulate locally on-device.
   - **Once every 24 hours** (or cleanly on app quit if online + queue >= 5 events), a background non-blocking worker sends one compressed JSON batch (`< 4 KB`) to `https://api.filo.app/v1/telemetry` (Vercel Edge Function) and deletes the local queue rows immediately. If offline, rows wait silently (capped at 7 days / 500 events so disk never grows).

### Converting Raw Telemetry Into Internal Dashboards
1. **Ingestion Pipeline (Low Cost, Zero Maintenance):**
   - `filo-desktop` → `POST https://telemetry.filo.app/v1/events` (Vercel Edge Function strips client IP, validates strict JSON schema rejecting unexpected strings, writes straight into **PostHog** or **Supabase Postgres `telemetry_events` table**).
2. **Sample Safe Batch Payload:**
   ```json
   {
     "install_id": "rot-8f3c2a1b-90e4",
     "app_version": "0.3.2",
     "os": "macos",
     "os_major": "15",
     "arch": "aarch64",
     "events": [
       {
         "ts_hour": "2026-12-22T11:00:00Z",
         "kind": "search_session",
         "trigger": "tab_voice",
         "mic_kind": "builtin",
         "wake_bucket": "lt_15ms",
         "search_bucket": "lt_5ms",
         "result_bucket": "2_3",
         "exit": "dialog_inject",
         "selected_rank": 1,
         "staged_count": 2,
         "duration_bucket": "1_to_3s"
       }
     ]
   }
   ```
3. **Four Internal Founder Views (SQL / PostHog Views):**
   - **Morning Pulse Card:** Active Weekly Droppers, WSRD, D1/D7 cohort curve, % of installs updated to latest version.
   - **Latency Regression Board (by OS × Version):** p95 Wake & Hybrid Search buckets across macOS, Windows, and Linux — catches any Windows Defender or Linux audio lag immediately after a release.
   - **Voice Miss Diagnosis:** `empty_silence` and `error` rates segmented by `mic_kind` (`bluetooth_hfp` vs `builtin`) × `noise_mode` (`auto` vs `always`).
   - **Onboarding Funnel:** App Opened → Folder Mode Chosen → Mic Allowed → Models Installed → First Drop Achieved.

---

## 4. Plain-English Privacy & Compliance Red Lines ("What Can vs. Cannot Be Tracked")

Fi/o's competitive moat is trust. If an enterprise security team, lawyer, or everyday user opens a packet sniffer (Wireshark / Little Snitch) on Fi/o, **nothing sensitive can ever leave the machine.**

### What We **CAN** Track (Strictly With Opt-In Consent)
* **Which app version and operating system you use** (e.g., `Fi/o 0.3.2`, `Windows 11`, `Apple Silicon`) — so we catch OS-specific slowdowns.
* **Which engines are switched on** (Voice on/off, Meaning search on/off, Receipt reading on/off) — so we know what features people actually rely on.
* **Rough folder size bucket** (`Under 1,000 files`, `1,000–10,000`, `10,000+`) — so we know if huge folders cause slowdowns.
* **Speed & outcome buckets** (e.g., `"Search took under 5ms"`, `"Found 3 matches"`, `"User dragged result #1"`, `"Voice timed out on Bluetooth headset"`) — strictly numbers and fixed categories.
* **A temporary random device ID** that automatically resets every 30 days and has **no connection** to your name or email.

### What We **NEVER** Track (Hard Compliance & Engineering Ban)
* **ZERO file names or document titles** (`Q4_Salaries.xlsx` never leaves your drive).
* **ZERO folder paths or usernames** (`/Users/sakar/Clients/Acme` is strictly forbidden).
* **ZERO typed search words or voice transcripts** (what you searched for or said out loud is never logged or uploaded).
* **ZERO audio clips or microphone recordings** (voice processing happens locally and audio stays in temporary memory only).
* **ZERO contents from inside PDFs, emails, spreadsheets, or OCR screenshots** (receipt text, spreadsheet cells, and contract snippets never touch a network socket).
* **ZERO exact microphone hardware names that expose personal info** (never send `"Sakar's AirPods Pro"` — only map locally to `"bluetooth_hfp"` or `"builtin"`).
* **ZERO IP addresses, MAC addresses, or serial numbers stored** (telemetry endpoint strips IP at ingestion).
* **ZERO third-party ad pixels or screen-recording analytics** (no Hotjar, FullStory, Meta Pixel, or keystroke loggers on desktop or web).

**Compliance Takeaway:** Because telemetry contains **zero file bytes, zero user strings, zero PII, and zero persistent identifiers**, it avoids storing GDPR "Personal Data" inside product analytics and keeps enterprise IT / HIPAA-adjacent / SOC2 security questionnaires trivial (*"Can any company file content or search query ever reach Fi/o servers?" → **"Impossible by architecture."***).

---

## 5. Creative, Non-Tech-Friendly Bug & Complaint Flow ("Fix-It Card")

Regular users don't know what a "console log," "repro step," or "GitHub repository" is. Asking them for technical forms guarantees silent uninstalls.

### How Fi/o's Creative Reporter Works (Implemented in App & Website)
1. **Context-Triggered Entry Points (Catch Frustration When It Happens):**
   - When Fi/o hits **"No results found"** or **"Voice error"** inside the quick overlay, a subtle **`Report miss`** / **`Report`** link sits quietly next to `Retry` / `Check folders`.
   - Top **Menu Bar / System Tray** has **`Report Bug / Feedback...`**, opening Command Center directly to the **Report Issue** tab.
   - Landing page footer and Help page carry **`Report Issue / Feedback`** (zero account needed).
2. **1-Tap Human Symptoms Instead of Jargon:**
   - Users tap one friendly card instead of inventing bug titles:
     - *"Voice heard the wrong words or cut off"*
     - *"Couldn't find a file I know exists"*
     - *"Felt slow, lagged, or froze"*
     - *"Paste or drag didn't insert into my app"*
     - *"Something else or a feature idea"*
3. **1-Sentence Context Box:** `"What were you trying to do? (1 sentence is plenty)"`.
4. **Visual "Privacy-Safe Technical Receipt" (Transparency Builds Delight):**
   - Fi/o auto-generates a safe 7-line receipt in the background (`App version`, `OS`, `Voice engine`, `Noise cleanup mode`, `Models ready`, `Indexed file count`, `Last wake latency`) with an expandable **Preview what is included** toggle right inside the UI so users verify **zero filenames or search words** leave their computer.
5. **Multi-Channel Zero-Dead-End Submission:**
   - **Open Pre-Filled Report** (GitHub Issue pre-populated cleanly in 1 click)
   - **Email Support** (`mailto:` pre-filled for non-GitHub everyday users)
   - **Copy Report** or **Save `.json` Receipt** (works even 100% offline!).
   - *Next Step (`v0.4`):* Wire optional 1-click **"Send Anonymously Directly"** (`POST /api/feedback`) right inside the card so non-tech users don't even have to switch out to Gmail or GitHub!

---

## 6. Recommended Next Execution Order (Sprints)

1. **Today (Included in this commit):** Non-tech Fix-It Card in Desktop + Web, OS-aware copy across Mac/Windows/Linux, honest OAuth capability detection + GitHub device-code UI + Google PKCE state check, wired MCP Folder Scope pills, persistent opt-in local reflex counters, updater progress bar, bumped `0.3.2` desktop version, corrected `7` MCP tools copy.
2. **Sprint Next (2–3 days, per [checklist_self.md](checklist_self.md)):** Push `main` & tag `v0.3.4` so GitHub Actions builds real signed `.exe` / `.dmg` / `.AppImage` / `.deb`, add `TAURI_SIGNING_PRIVATE_KEY` for in-app auto-updates, switch website Download buttons from `.zip` setup kits directly to `.exe` / `.AppImage` / `.dmg`.
3. **Sprint +1 (1 week):** Ship Vercel Edge `POST /api/telemetry` (strict whitelist validator, IP-stripped → PostHog/Supabase) + `POST /api/benchmarks` (makes `PerformancePage.tsx` rig uploads global) + `POST /api/feedback` (1-click in-app bug delivery without opening Mail/GitHub).
4. **Sprint +2 (1–2 weeks):** Launch `auth.filo.app` lightweight OAuth/Magic-Link broker (`filo://auth/callback`) for optional Cloud Settings Backup & Enterprise License Activation.
