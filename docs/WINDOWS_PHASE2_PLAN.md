# Filo (`Fi/o`) — Windows Phase 2 Parity Engineering & Release Plan

**Objective:** Deliver a native Windows (x64 & ARM64) build of Fi/o up through **Phase 2 (inclusive)**—matching macOS v0.2.0 on every core parameter:
- **Idle RAM:** `< 200 MB` (target `< 80 MB` idle via ephemeral `--ml-worker`)
- **Bundle / Installer Size:** `< 200 MB` (`.msi` / NSIS `< 30 MB` before optional 159 MB one-time model download)
- **Latency:** `< 2 ms` keyword/Excel search, `< 30 ms` warm semantic search, `< 2 s` warm voice-to-results
- **Accuracy & Privacy:** `>= 98%` voice accuracy, Apple Vision parity via Windows OCR (`0 MB` extra download), 100% offline & strictly read-only (`File::open`)

---

## 1. Current Cross-Platform Status Audit

Good news: `crates/core` is already ~90% OS-agnostic. Only these isolated boundaries have `#[cfg(target_os = "macos")]` today:

1. **Audio & Voice (`crates/core/src/voice/mod.rs`):** Pure Rust `cpal` + `ringbuf` + `rubato` + `nnnoiseless` + `earshot` + `ort` (Parakeet 110M INT8) — **already runs on Windows WASAPI** with zero macOS APIs!
2. **Search, Indexing & MCP (`crates/core/src/{db,search,indexer,embeddings,parsers,mcp,worker}.rs`):** `rusqlite`, `sqlite-vec`, `notify` (ReadDirectoryChangesW on Windows), `calamine`, `ort` — **already cross-platform**, except two PDFium/filename spots:
   - `desktop/src-tauri/tauri.conf.json` bundles `resources/libpdfium.dylib` (needs `resources/pdfium.dll` on Windows).
   - `desktop/src-tauri/src/lib.rs` `filo_mcp_executable()` & `mcp_client_targets()` need Windows `%LOCALAPPDATA%\Programs\Filo\filo.exe` & `%APPDATA%\Claude\claude_desktop_config.json`.
3. **Zero-Download OCR (`crates/core/src/ocr/mod.rs`):** Uses Apple `Vision.framework` on macOS; non-macOS currently compiles a clean no-op stub.
4. **Native Overlay, Permissions & Drag-Out (`desktop/src-tauri/src/macos_native.rs` + `crates/core/src/platform.rs`):** Uses `tauri-nspanel`, `NSPasteboard`, TCC permission checks, and Apple Speech fallback.

---

## 2. Step-by-Step Phase 0–2 Parity Execution Plan

### Workstream A — Phase 1 Windows OCR Parity (`crates/core/src/ocr/mod.rs`)
- **Library:** Official Microsoft `windows` crate (`0.58+`) with WinRT `Windows.Media.Ocr.OcrEngine`, `Windows.Graphics.Imaging.BitmapDecoder`, and `Windows.Storage.Streams.InMemoryRandomAccessStream`.
- **Implementation:**
  - Inside `#[cfg(target_os = "windows")] recognize_image_bytes(bytes: &[u8])`: decode image bytes via `BitmapDecoder` -> `SoftwareBitmap` (`Bgra8` / `Gray8`) -> `OcrEngine::TryCreateFromUserProfileLanguages()` -> `RecognizeAsync().get()`.
  - Ensure strict `0 MB` extra model download (uses Windows 10/11 built-in WinRT OCR language pack) and single-image safety caps (`25 MB` max).
  - Run `recognize_rgba_bytes` identically for scanned PDF pages rendered via `pdfium.dll`.
- **Verification:** Run `ocr::tests::recognizes_text_from_synthesized_invoice_image` and `parsers::tests::parses_standalone_png_and_scanned_image_only_pdf_with_ocr` natively on Windows runner.

### Workstream B — PDFium & Windows Dependencies (`crates/core`, `desktop/src-tauri`)
- Download official `pdfium-win-x64` (`pdfium.dll`) and `pdfium-win-arm64` artifacts in CI (or bundle clean dev asset) and load `pdfium.dll` in `acquire_pdfium`.
- Configure `desktop/src-tauri/tauri.windows.conf.json` (Tauri platform override config):
  - Bundle `resources/pdfium.dll` instead of `libpdfium.dylib`.
  - Default `macOSPrivateApi: false`, enable clean Win32 transparent frameless overlay window.
- Update `crates/core/src/platform.rs` `CurrentPlatform` (`#[cfg(target_os = "windows")]`):
  - `default_hotkey()` -> `"Alt+Space"`
  - `supports_native_drag_out()` -> `true`

### Workstream C — Native Windows Shell, Overlay & Drag-Out (`desktop/src-tauri/src/windows_native.rs`)
Split OS helpers into clean trait/module dispatch (`macos_native.rs` on macOS, `windows_native.rs` on Windows):
1. **Non-Stealing Focus Overlay (`WS_EX_TOOLWINDOW | WS_EX_TOPMOST`):**
   - Center on the active monitor containing `GetCursorPos` (DPI-aware via `MonitorFromPoint` + `GetDpiForMonitor`).
   - Show without stealing taskbar entry (`skipTaskbar: true`), auto-hide on `WM_ACTIVATE(WA_INACTIVE)` unless `is_dragging` is `true`.
   - Set Windows 11 DWM rounded corners (`DWMWA_WINDOW_CORNER_PREFERENCE = DWMWCP_ROUND`) and subtle shadow.
2. **1-Click Native Drag-and-Drop Out & Clipboard File Drop:**
   - Primary drag-out uses `tauri-plugin-drag` (`IDataObject` + `DoDragDrop` with `CF_HDROP` + PNG drag preview) verified against Chrome (Gmail/Claude upload zones), Slack Desktop, File Explorer, and Teams.
   - `Enter` key copies an actual Windows Explorer file-drop handle (`CF_HDROP` via `OpenClipboard` + `SetClipboardData`, fallback to `powershell`/Win32 `GlobalAlloc(GHND)` `DROPFILES` struct) so `Ctrl+V` pastes the actual file attachment—not just a text path string!
3. **Permissions & System Onboarding:**
   - Unlike macOS TCC, Windows allows reading `Desktop`, `Documents`, `Downloads` without folder popups—onboarding auto-verifies read access cleanly in Step 1.
   - Check Windows Microphone Privacy Setting (`HKCU\Software\Microsoft\Windows\CurrentVersion\CapabilityAccessManager\ConsentStore\microphone`) and open `ms-settings:privacy-microphone` only if denied.
4. **Hotkey & Tray Ergonomics:**
   - Default global hotkeys: `Alt+Space` (Search) and `Alt+Shift+Space` (Voice); capture clean Win32 shortcuts in `HotkeyRecorder.tsx` without colliding with `Option` wording on Windows UI (`Alt` label formatting).

### Workstream D — WASAPI Audio & Windows Voice Verification (`crates/core/src/voice/mod.rs`)
- **WASAPI Quirks to Guard:**
  - Windows Bluetooth Hands-Free (`HFP` `16 kHz`) creates `"Headset (Hands-Free AG Audio)"` endpoints alongside stereo A2DP `"Headphones"`—extend `looks_like_builtin_wideband` & `resolve_input_device` to also deprioritize `"hands-free"` / `"ag audio"` endpoints in `"auto"` mode so built-in/USB `48 kHz` mics take priority.
  - Validate `VoiceEndpointer` and `Parakeet 110M` inside `filo.exe --ml-worker` on Windows Task Manager (`WorkingSetPrivate` `< 120 MB` idle, `0 MB` leaked after worker exit).

### Workstream E — Packaging, Code Signing & Distribution to Microsoft Users
1. **Installer Targets (`tauri build --bundles nsis,msi`):**
   - Produce both **`Filo_0.2.0_x64-setup.exe` (NSIS, ~21 MB)** and **`Filo_0.2.0_x64_en-US.msi`**, plus **ARM64** if targeting Snapdragon Copilot+ PCs (`aarch64-pc-windows-msvc`).
   - WebView2 bootstrapper: set `"webviewInstallMode": { "type": "embedBootstrapper" }` (pre-installed on all Windows 11 & most Windows 10 machines, tiny fallback otherwise).
2. **Microsoft SmartScreen Mitigation (Zero Scary Warnings):**
   - Unsigned `.exe`/`.msi` installers trigger Microsoft Defender SmartScreen ("Windows protected your PC").
   - Sign with **Azure Trusted Signing** (~$9.99/mo, instant SmartScreen reputation) or an EV/OV Authenticode certificate inside GitHub Actions CI (`azure/trusted-signing-action`).
3. **CI Matrix + Landing Page Integration:**
   - Extend [`.github/workflows/ci.yml`](file:///Users/sakar/Filo/.github/workflows/ci.yml) with `windows-latest` running `cargo test -p filo-core`, `cargo test -p filo-core --release --test perf_suite`, `tauri build --bundles nsis,msi`, and publishing release artifacts + `latest.json` updater manifest.
   - Update [`SiteHeader.tsx`](file:///Users/sakar/Filo/src/components/SiteHeader.tsx) Windows dropdown option from `Coming soon` to live `.exe` download URL + add `.exe`/`.msi` `Content-Disposition: attachment` headers to [`vercel.json`](file:///Users/sakar/Filo/vercel.json).

---

## 3. Acceptance Checklist Before Sharing With Windows Users
- [ ] `cargo test -p filo-core --release --test perf_suite` passes on `windows-latest` (`< 2 ms` FTS5, `< 30 ms` warm semantic, `< 1 s` WinRT OCR).
- [ ] First-click drag-out works straight into Chrome Gmail/Claude/Notion & Slack Desktop without focusing overlay twice.
- [ ] `Ctrl+V` after `Enter` attaches the real file via `CF_HDROP`.
- [ ] `Alt+Space` wakes overlay cleanly in `< 30 ms`; `filo.exe --ml-worker` reclaims all ONNX RAM after idle TTL.
- [ ] Authenticode/Trusted-Signed `.exe` installs silently with zero SmartScreen block, and `filo.exe --mcp` connects 1-click to Claude Desktop, Claude Code, Cursor, Windsurf, and Antigravity.
