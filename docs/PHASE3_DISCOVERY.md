# Phase 3 Discovery: Frictionless OS & Browser Handoff

> **Status:** Track A + Track B Implemented & Verified (`handoff.rs` + Overlay + Command Center) · Track C (MV3 Browser Extension) Scheduled Next (`v0.3.1`)  
> **Builds On:** Shipped Phase 1 (OCR + Extraction), Phase 2 (Sub-second Hybrid Search + Voice + Multi-File Selection), and v0.2 Local MCP Coworker Baseline.

---

## 1. The Core Problem Phase 3 Solves

Right now, Fi/o finds single or multiple matching files in `< 25 ms`, stages them in a multi-file basket, and supports **1-click native drag-out** (`NSDraggingSession` / OLE) or **`Copy N`** to the OS pasteboard.

However, **two major real-world friction points remain**:
1. **System File-Picker Dialogs (`<input type="file">`, `NSOpenPanel`, Windows Open Dialog):** Many web portals (government forms, ATS job portals, bank KYC uploads, legacy enterprise SaaS) do *not* support dragging files onto a button or pasting from clipboard—they open a native Finder/Explorer modal dialog, forcing the user to click through folders anyway.
2. **App Focus & Drop-Zone Friction After Pressing Enter:** When a user presses `Enter` on 1 or 3 selected files in Gmail, Slack, Notion, or Claude, Fi/o currently puts the file handle(s) on the clipboard and closes—still requiring a manual `Cmd+V` / `Ctrl+V` inside the target window.

**Phase 3 Goal:** Turn **"Select -> Confirm (`Enter`)"** into instant file delivery inside whichever app, upload dialog, or browser tab is waiting—while staying **100% opt-in, reversible, and free of OS false-positive popups**.

---

## 2. What Is Already Built in the Codebase (Verified Assets)

| Asset | Location | Current State |
|---|---|---|
| Multi-file staging basket (`stagedFiles`) | `desktop/src/App.tsx` | Holds 1..N matched files across searches; exposes Drag N & Copy N |
| Cross-OS file pasteboard (`copy_files_to_pasteboard`) | `desktop/src-tauri/src/macos_native.rs` | Writes `NSArray<NSURL>` (macOS), `CF_HDROP` (Windows), `text/uri-list` (Linux) |
| Foreground/focus restore helpers | `desktop/src-tauri/src/macos_native.rs` | `bring_app_to_foreground` / `restore_accessory_mode` return focus cleanly |
| Optional Localhost HTTP Listener | `crates/core/src/mcp/mod.rs` | Already isolated on `127.0.0.1:3791` (off by default) |

---

## 3. Recommended 3-Track Phase 3 Architecture

### Track A — Zero-Permission Clipboard + Previous-App Paste Handoff (Mac, Win, Linux)
- **Default behavior (zero extra OS permissions):** Pressing `Enter` copies single or multiple file handles (`NSArray<NSURL>` / `CF_HDROP` / `text/uri-list`), dismisses Filo cleanly restoring focus to the target app, and shows an ultra-brief non-intrusive status confirmation (`Copied 2 files`).
- **Opt-in Auto-Paste Mode (requires Accessibility on macOS / SendInput on Windows):** When toggled ON by user consent inside Command Center, dismissing after confirmation dispatches a clean synthetic `Cmd+V` / `Ctrl+V` after a short focus-settle window (`~60 ms`), dropping the file(s) straight into Gmail drafts, Slack composers, Notion pages, or Claude/ChatGPT inputs automatically.
- **Safety guard:** Auto-paste fires **only** immediately after explicit user confirmation (`Enter` / Handoff button) and never touches unfocused background apps.

### Track B — Native Upload / Open Modal Detection & Path Injection (Mac & Windows)
When the user presses `Option+Space` *while an OS Open/Upload modal dialog is frontmost*:
- **macOS (`AXUIElement` behind explicit Accessibility consent):**
  1. Inspect `NSWorkspace.shared.frontmostApplication` and active focused window/sheet (`AXSheet` / `NSOpenPanel` dialog detection).
  2. When the user confirms 1 or multiple files in Filo, focus returns to the modal, sends `Cmd+Shift+G` ("Go to Folder") with the file's parent directory/path (`Return`), waits for sheet selection, or highlights single exact files immediately—eliminating Finder traversal inside Chrome/Safari file pickers.
  3. *Multi-file open modal nuance:* On macOS, `Cmd+Shift+G` in `NSOpenPanel` jumps directly to a single file (selecting it); for multi-file selection in the *same* folder it jumps to the folder cleanly, or if files span multiple folders, Filo can fall back to creating a read-only symlink/hardlink staging bundle in `/tmp/filo-cache/batch-<ts>/` (keeping user originals 100% untouched & read-only!).
- **Windows (`UIAutomation` / Win32 `#32770`, zero extra UAC needed):**
  1. Detect frontmost Common Item Open Dialog (`class #32770` or `DirectUIHWND` owned by Chrome/Edge/Slack/Explorer).
  2. Locate the `"File name:"` `Edit` field and inject `"C:\path\a.pdf"` (or quoted multi-file list `"file1.pdf" "file2.xlsx"` when in the same parent directory) and trigger the Open button/Enter.
- **Strict Anti-Popup Guarantee (Learned from `pre v3 handoff.md`):** Filo **never** hijacks or replaces OS modals automatically without `Option+Space`. Zero unrequested popups or background polling loops.

### Track C — Browser Extension / Localhost Upload Bridge (Optional Web Precision)
- Some web upload portals (strict `<input type="file">`) disable paste events (`onpaste` doesn't accept attachments).
- **Bridge design:** Add an authenticated localhost endpoint (`/v1/handoff/stage`) alongside `127.0.0.1:3791` using a per-install bearer secret + signed MV3 Chrome/Edge companion extension (`"Insert from Fi/o"` context menu or shortcut on file inputs).
- Extension intercepts the drop target / clipboard handoff inside the active web tab cleanly via `DataTransfer` (for JS dropzones) or prompts native file chooser immediately pre-seeded via Track B.

---

## 4. Latency, Privacy & Stability Guardrails for Phase 3

| Guardrail | Requirement |
|---|---|
| **Consent-First Permissions** | Accessibility (`AXUIElement` / `CGEvent`) stays **OFF by default**; prompted **only** if the user toggles **Auto-Paste / Dialog Handoff** ON in Settings/Onboarding. |
| **Idle RAM Impact** | `< 2 MB` delta — query frontmost window metadata on-demand when `Option+Space` fires, not via continuous timers. |
| **Read-Only Invariant (`AGENTS.md`)** | Never move, rename, or mutate user originals; any multi-folder batch staging uses temporary read-only links/copies only with explicit user action. |
| **Focus Determinism** | Track previous frontmost `PID` / `HWND` on overlay wake so `dismiss_overlay` always hands focus back to the exact window that spawned Fi/o. |

---

## 5. Open Decisions Needed Before Implementing Phase 3

1. **Auto-Paste Default:** After Accessibility permission is granted, should `Enter` default to **Copy + Auto-Paste (`Cmd+V`)** right into emails/chats/dialogs, or keep **`Enter` = Copy** and add **`Cmd+Enter` = Direct Inject / Paste** so accidental pastes never happen in text editors?
2. **Multi-Folder OS Dialog Strategy:** When the user selects 3 files from **3 different folders** and injects into a legacy `<input type="file">` picker that only opens one directory at a time, should Filo offer an instant **staged bundle folder** in `/tmp/filo-cache/` (containing read-only hardlinks/copies) or auto-paste sequentially?
3. **Browser Extension Timing:** Ship Track A + Track B (`Auto-Paste` + `macOS AXUIElement` / `Windows #32770` dialog injection) first in `v0.3`, and follow with the Chrome/Edge MV3 companion extension as `v0.3.1`?
