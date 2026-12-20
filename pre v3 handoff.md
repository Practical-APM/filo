# Pre-v3 Handoff: User Roast, MVP Gap Analysis & Engineering Spec

**Target Release:** Fi/o v0.3 / Launch-Ready MVP (`com.filo.app`)  
**Product Guardrails:** 100% local & offline, strictly read-only (`File::open`), zero persistent floating chrome, zero AI chat sidebars, `acceptFirstMouse: true`, `filo-core` decoupled from UI/Tauri (`AGENTS.md`).

---

## 1. Brutally Honest User Roast (Seed Feedback for PM & Design Lead)

1. **"Why am I looking at a Sign-In / Email form on Step 1 of an offline file launcher?"**  
   Fi/o's entire pitch is *"zero cloud, zero accounts, 100% local"*. Opening the app for the first time and hitting GitHub / Google / Email profile sign-in before searching a single file feels backwards and creates instant drop-off. Look at Raycast or Spotlight: zero login screen. Keep optional Profile/Sync tucked quietly inside Preferences -> Account, never blocking first launch.
2. **"4 steps before I can press `Option+Space` is too slow."**  
   Right now onboarding spans Account -> Permissions -> AI Model Pack -> Hotkeys & Mic Test. Even with slider toggles on Permissions, forcing 4 screens + an explicit `Download Voice & Search Resources` step makes setup feel like heavy enterprise software instead of a crisp 10-second Mac reflex.
3. **"If I skip downloading the 143 MB models, pressing `Tab` to speak just throws an error."**  
   I pressed `Tab` / `Option+Shift+Space` and saw *"Offline voice pack isn't installed yet"*. Meanwhile macOS already has Apple On-Device Speech, OR onboarding/voice should offer automatic background model setup and never drop me into a broken dead-end. Also, closing the overlay (`Esc` or clicking Chrome) while recording left my Mac's orange mic dot stuck ON!
4. **"Your Landing Page literally tells visitors `run xattr -cr /Applications/Filo.app` right under the Download button."**  
   Putting a Terminal quarantine command under the hero CTA immediately makes regular users close the tab. Wispr Flow's landing page earns trust in 2 seconds with a floating pill nav bar, expressive editorial serif contrast, generous breathing room, and interactive preview—tucking installation nuances cleanly into the Guide tab.
5. **"Preferences feels like nested forms instead of Wispr Flow's calm Command Center."**  
   Look at the Wispr Flow Settings & MCP screenshots: clean sidebar sections, crisp right-aligned switches, compact bottom-left version + `Update` pill, and **one-click `Add to Claude` / `Add to Cursor`** MCP installation buttons instead of raw JSON copy-paste.

---

## 2. Product Manager Gap Analysis & Engineering Solutions

| ID | Surface | Gap / Edge Case Observed | Concrete Solution & Owner |
| :--- | :--- | :--- | :--- |
| **G1** | Desktop Onboarding | 4-step wizard opens with an Account Sign-In wall (`Step 1`), causing pre-use churn for an offline tool. | **Streamline to 2-step zero-wall onboarding** (`Onboarding.tsx`, `settings.rs`): Step 1 = Permissions & Access (`Full Disk Access` + `Microphone` direct sliders, plus non-blocking background Toggle/Download status); Step 2 = Ready (`⌥ Space` / `⌥ ⇧ Space`, interactive mic test, `Start Using Fi/o`). Move Account sign-in cleanly into **Command Center → Account** (kept accessible, zero launch wall). |
| **G2** | Desktop Audio Lifecycle | Closing/hiding the overlay on blur (`window_did_resign_key` in `macos_native.rs` or `Focused(false)` / `toggle_overlay` off in `lib.rs`) leaves an active `voice_session` capturing audio in the background. | **Cancel active voice session on hide** (`macos_native.rs`, `lib.rs`): Add `abort_active_voice` / emit cleanup so `hide_overlay` and `toggle_overlay` off always terminate any live `AudioCaptureStream` / `AppleVoiceSession` cleanly and reset frontend state via `overlay:hidden`. |
| **G3** | Desktop Voice Hotkey & Auth | (a) Pressing `Option+Shift+Space` while already listening re-wakes instead of toggling off cleanly. (b) Pressing `Tab` when mic permission is `not_determined` fails with an error even if user clicks `Allow`. (c) `start_oauth_login` writes `account` only to memory (`guard.save()` missing) and `sign_in_local_profile` loads stale disk settings. | **Fix state & voice UX (`lib.rs`, `auth.rs`):** (a) On `voice_hotkey` press when `voice_session` is active, stop & transcribe immediately; (b) If `request_microphone_permission` returns `granted`, proceed directly into voice capture without forcing Retry; (c) Persist account changes directly through `DesktopState.settings` under lock with `save()`. |
| **G4** | Core Engine Indexer & Parser | (a) Removing folders or deleting files offline leaves dead URIs in `files` / `fts_index` / `vec_chunks`. (b) `parse_plain_text` tries to load up to `50 MB` `.log`/`.json` dumps fully into RAM and SQLite chunks. | **Prune ghost rows & bound plain-text reads (`db/mod.rs`, `indexer/mod.rs`, `parsers/mod.rs`):** (a) Call `db.prune_missing_local_files(&live_uris)` at end of `run_full_scan` (scoped strictly to `source_type = 'local'`); (b) Cap plain-text content read at `2 MB` (`MAX_PLAINTEXT_BYTES`) while still indexing metadata up to `50 MB`. |
| **G5** | Core Search | Underscore filenames (e.g. `Q4_Vendor_Ledger.xlsx`) miss `LOWER(filename) LIKE '%q4 vendor%'` when typed with spaces (`q4 vendor`), and deleted files between scans aren't guarded. | **Space-tolerant filename matching (`search/mod.rs`):** Match multi-token queries cleanly across FTS5 and filename fallback (replacing `_`/`-` with spaces in lowercase check) so `"q4 vendor"` and `"Q4_Ven"` both score filename boosts accurately. |
| **G6** | Desktop MCP Experience | Preferences MCP tab only exposes raw JSON copy-paste (`Copy JSON`), whereas Flow offers 1-click app connectors. | **One-click MCP installer (`lib.rs`, `Preferences.tsx`):** Add `get_mcp_clients_status` & `install_mcp_client(client)` (`claude`, `cursor`, `windsurf`) that reads the target client JSON config, preserves all existing servers, merges `mcpServers.filo`, and reflects live `Added` / `Add to Claude` / `Add to Cursor` status. |
| **G7** | Desktop Settings UI (`Preferences.tsx`) | Uses nested double-bordered cards, mixed HTML checkboxes, and lacks sidebar section grouping or bottom `Update` pill seen in Wispr Flow screenshots. | **Command Center Redesign (`Preferences.tsx`, `SliderToggle.tsx`):** Reorganize sidebar into grouped sections (`GENERAL`, `ACCESS & AI`, `DEVELOPER`), pin version + `Check/Update` pill to sidebar footer, add `Start Tutorial` action in header, use unified hairline divider rows + `<SliderToggle>` everywhere, and align default tab cleanly to `Folders` or `Hotkeys`. |
| **G8** | Landing Page (`/` `src/`) | (a) Hero shows an intimidating `xattr -cr` terminal command right under `Download for macOS`. (b) Header feels boxed-out rather than Flow's floating pill navbar. (c) `GuidePage` and `DevelopersPage` use Craft-Floor-banned eyebrow kickers and stale `"Setup Wizard v2"` copy. | **Landing Page Editorial Polish (`src/`):** Introduce self-hosted `Instrument Serif` + `Inter` + `JetBrains Mono` typography; upgrade header to a calm floating pill bar; remove `xattr` warning from hero (keeping Gatekeeper install help inside `Step-by-Step Guide` Step 1); remove uppercase kickers; enrich visual hierarchy across all 4 paginated routes while keeping Fi/o's warm ivory `#FAF8F5` + obsidian `#141413` + terracotta `#D97757` palette. |

---

## 3. Design Lead Spec (Translating Wispr Flow Reference Craft to Fi/o)

1. **Preserve Fi/o's Identity:** Warm Ivory canvas (`#FAF8F5`), pure white elevated interactive panels (`#FFFFFF`), Obsidian primary ink (`#141413`), muted taupe secondary (`#57534E` / `#8C877E`), and Terracotta accent (`#D97757`). Zero dark-mode copycatting for Fi/o's canvas—instead, adopt Wispr Flow's **spatial discipline, editorial typography, border restraint, and one-click ergonomics**:
   - **Landing Page (Persuade mode):**
     - **Floating Pill Navigation (`media_1797509441100_cd285831.jpg`):** Rounded floating ivory bar centered cleanly (`max-w-[920px]`), `Fi/o` wordmark, segmented pill route switcher, crisp dark-ink `Download for macOS` button.
     - **Editorial Display Contrast (`media_1797509441100_cd285831.jpg`, `179e4e96.jpg`):** Pair `Instrument Serif` headline (`"Press a key. Say the file. *Drop it anywhere.*"`, italic serif accent) with crisp `Inter` body copy—clean, iconic, immediately scannable.
     - **Clean Hero Focal Hierarchy:** Interactive overlay centerpiece directly below primary CTA—zero terminal flags or clutter in the hero.
   - **Desktop Onboarding (Zero-Friction 2-Step Flow):**
     - **Step 1 (`Permissions & Access`):** Two calm permission cards (`Search Every Folder on Mac` via Full Disk Access, `Microphone`) with direct-trigger `<SliderToggle>` pills + lightweight optional offline intelligence bar. No account wall, no multi-click confirmation boxes.
     - **Step 2 (`Ready when you are`):** Compact dual-hotkey strip (`⌥ Space`, `⌥ ⇧ Space`), live interactive mic check (`Tap Test Mic or hold to talk`), and bold `Start Using Fi/o` button.
   - **Desktop Command Center (`Preferences.tsx`, Operate mode):**
     - Flow Settings layout (`media_1797509384119_cde4863d.jpg`, `5e403c3d.jpg`): Grouped sidebar (`GENERAL`, `LOCAL ENGINE`, `DEVELOPER`), unified single-surface settings rows with `1px rgba(20,20,19,0.07)` dividers, right-aligned `<SliderToggle>` switches, sidebar footer `v0.2.0` + `Update` pill, and one-click `Add to Claude` / `Add to Cursor` MCP connectors.
