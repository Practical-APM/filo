# Fi/o Launch & Wiring Checklist (`checklist_self.md`)

Everything **you** (the founder/maintainer) need to configure outside this local macOS repository so Fi/o ships with one-click signed installers on **macOS, Windows (`.exe`), and Linux**, auto-updates, browser store installation, live shared community benchmarks, and public MCP discovery.

---

## 1. Fix GitHub Push & Trigger Native Builds (`.exe`, `.dmg`, `.deb`, `.AppImage`)

Why this comes first: A real signed Windows `.exe` cannot be compiled on an Apple Silicon MacBook without the Windows SDK, MSVC/WinRT headers, and NSIS. This repository already includes [`.github/workflows/release.yml`](.github/workflows/release.yml), which builds **all three OS installers natively** on GitHub's cloud runners.

1. **Authenticate Git / GitHub CLI on your Mac**
   - Generate a GitHub Personal Access Token (`repo` + `workflow` scopes) for `sakar-baxi`, or sign in via `GitHub Desktop.app` / SSH key with write access to `Practical-APM/filo`.
   - Push local `main` commits:
     ```bash
     git push origin main
     ```
2. **Verify Repo CI Runs Cleanly**
   - Open `https://github.com/Practical-APM/filo/actions` and confirm **Fi/o CI** passes (`landing`, `rust-and-desktop-macos`, `rust-and-desktop-windows`, `rust-and-desktop-linux`).
3. **Generate & Publish the Downloadable Windows `.exe` (plus Mac `.dmg` & Linux `.AppImage`/`.deb`)**
   - Tag and push a release:
     ```bash
     git tag v0.3.0
     git push origin v0.3.0
     ```
   - Or trigger **Release Build (macOS, Windows, Linux)** manually in GitHub Actions → **Run workflow**.
   - Once complete (~8–12 minutes), GitHub Releases automatically hosts:
     - **Windows:** `Filo_0.2.0_x64-setup.exe` + `.msi` (bump `"version"` in `desktop/src-tauri/tauri.conf.json` to `"0.3.0"` first if you want `Filo_0.3.0_x64-setup.exe`).
     - **macOS:** `Filo_0.3.0_aarch64.dmg`
     - **Linux:** `.deb` + `.AppImage`
4. **Point the Website's Windows Download Directly to the `.exe`**
   - Update `WIN_KIT_DOWNLOAD_PATH` in `src/components/SiteHeader.tsx` and `PLATFORM_META.windows.downloadHref` in `src/pages/HelpPage.tsx` to `https://github.com/Practical-APM/filo/releases/latest/download/Filo_0.3.0_x64-setup.exe` (or copy the generated `.exe` into `public/downloads/`).

---

## 2. Code Signing & Auto-Updater Secrets (Eliminate OS Security Warnings)

Add these **GitHub Repository Secrets** (`Settings → Secrets and variables → Actions`):

1. **Tauri In-App Auto-Updater (`Command Center → Updates`)**
   - Generate your keypair once with `pnpm tauri signer generate -w ~/.tauri/filo.key`.
   - Put the public key inside `desktop/src-tauri/tauri.conf.json` → `plugins.updater.pubkey` (already pointed to `https://github.com/Practical-APM/filo/releases/latest/download/latest.json`).
   - Add GitHub Secrets:
     - `TAURI_SIGNING_PRIVATE_KEY`
     - `TAURI_SIGNING_PRIVATE_KEY_PASSWORD`
2. **macOS Gatekeeper Notarization (Apple Developer Program — $99/yr)**
   - Export your **Developer ID Application** `.p12` certificate from Keychain Access.
   - Add GitHub Secrets: `APPLE_CERTIFICATE`, `APPLE_CERTIFICATE_PASSWORD`, `APPLE_SIGNING_IDENTITY`, `APPLE_ID`, `APPLE_PASSWORD` (app-specific password), `APPLE_TEAM_ID`.
   - Removes macOS `"unidentified developer"` warnings completely.
3. **Windows Authenticode Code Signing (SmartScreen)**
   - Set up **Azure Trusted Signing** or an EV/OV Code Signing certificate so Windows 10/11 users never see *"Windows protected your PC"* when launching the `.exe`.

---

## 3. Landing Page Deployment & Custom Domain

1. **Deploy Landing Page on Vercel (`vercel.json` is already configured)**
   - Connect `Practical-APM/filo` on `vercel.com` → root directory `/` → `pnpm build` → output `dist`.
   - All client routes (`/roadmap`, `/performance`, `/mcp`, `/releases`, `/help`) rewrite cleanly via `vercel.json`.
2. **Attach Your Domain & SSL**
   - Point your domain (`Filosearch.com`) CNAME/A records to Vercel.
   - Canonical URLs (`Filosearch.com`) are wired in `server.json`, `desktop/src-tauri/tauri.conf.json`, and `desktop/src-tauri/src/telemetry.rs` (with automatic fallback to `filo-search.vercel.app` until DNS propagates).

---

## 4. Shared Global Benchmark Leaderboard (Optional Upgrade)

Right now, users can run `benchmark_my_rig.sh` / `.ps1` to generate `.json`, `.csv`, and `.md`, and upload any of them directly onto the **Performance** page to inspect results locally in their browser (or submit via GitHub Issues).

To make uploaded rig reports **save globally for all website visitors**:
1. Create a lightweight database table (`rig_benchmarks`: `id, filo_version, platform, os, cpu, ram_gb, metrics_json, raw_lines, created_at`) on **Supabase** or **Neon**.
2. Add one Vercel Serverless Function (`api/benchmarks.ts`) with basic rate-limiting + JSON schema validation.
3. Wire `PerformancePage.tsx`'s existing `handleReportFile` upload handler to `POST /api/benchmarks` and display verified community averages under each OS tab.

---

## 5. Browser Extension Listing (Chrome & Edge Stores)

Instead of asking users to turn on Chrome Developer Mode for `extensions/chrome-mv3/`:
1. Register a Chrome Web Store Developer account ($5 one-time fee) and upload `Filo_Chrome_Edge_Extension_v0.5.0.zip`.
2. Submit the same zip to Microsoft Partner Center (**Edge Add-ons** — free).
3. Update `HelpPage.tsx` (`chrome://extensions` guide) with your one-click **Add to Chrome** / **Add to Edge** store URLs.

---

## 6. Publish & List Fi/o MCP Publicly

**Yes — you can and should publish & list Fi/o MCP across the ecosystem** so Claude, Cursor, Windsurf, LangGraph, CrewAI, and Antigravity users discover it cleanly:

1. **Publish the Thin Client Packages First (`packages/filo-mcp-ts` & `packages/filo-mcp-py`)**
   - Create/verify npm org `@filo` and publish:
     ```bash
     cd packages/filo-mcp-ts && npm publish --access public
     ```
   - Create PyPI account (`pypi.org`) and publish:
     ```bash
     cd packages/filo-mcp-py && python3 -m build && twine upload dist/*
     ```
2. **Publish to the Official MCP Registry (`registry.modelcontextprotocol.io`) — #1 Source of Truth**
   - Install the official [`mcp-publisher`](https://github.com/modelcontextprotocol/registry) CLI.
   - Add a `server.json` manifest at repo root describing Fi/o (`io.github.Practical-APM/filo` or `com.filo/mcp`), `stdio` command `filo --mcp`, all 7 read-only tools, and OS requirements.
   - Authenticate via GitHub OIDC (`mcp-publisher login github`) and run `mcp-publisher publish`.
   - Downstream directories automatically pull from the official registry.
3. **Verify & Claim Listings on Major Community MCP Directories**
   - **Glama (`glama.ai/mcp/servers`):** Submit repo URL so Glama scores license (`MIT`), tool definitions, and security posture.
   - **PulseMCP (`pulsemcp.com`) & Smithery (`smithery.ai`):** Submit listing linking straight to your setup docs (`/mcp`), package names (`@filo/mcp-client`, `filo-mcp`), and macOS/Windows/Linux install steps.
   - *(Note: Do **not** submit a PR to `github.com/modelcontextprotocol/servers` — that repo only accepts official core reference servers maintained by the MCP steering team.)*
4. **Desktop Client Marketplaces**
   - Submit **Filo Local Memory** to Anthropic's Claude Desktop Extensions directory (`.mcpb` bundle) and Cursor's MCP directory (`cursor.directory`).

---

## 7. Package Managers (Fastest Adoption for Devs)

- **macOS Homebrew Cask:** Submit a Cask formula (`brew install --cask filo`) pointing to your signed GitHub Release `.dmg`.
- **Windows Winget / Scoop:** Submit a `winget-pkgs` PR (`winget install Filo.Filo`) pointing to your signed `.exe` installer once Release CI completes.

---

## 8. Internal Metrics & Complaints Dashboard (`/admin`) Production Setup

The repository now includes the hidden internal dashboard (`/admin`), privacy-safe telemetry endpoint (`/api/telemetry`), direct complaint collector (`/api/feedback`), and shared benchmark endpoint (`/api/benchmarks`).

1. **Add Vercel Environment Variables (`Vercel Project → Settings → Environment Variables`):**
   - `FILO_ADMIN_EMAIL`: your team login email (e.g., `duskiflake@gmail.com`)
   - `FILO_ADMIN_PASSWORD`: strong private passcode for `/admin`
   - `FILO_ADMIN_SESSION_SECRET`: random 64-char hex string to sign HTTP-only cookies
2. **Enable Durable Storage Across Serverless Restarts (Supabase Postgres):**
   - Run [`api/_lib/schema.sql`](api/_lib/schema.sql) once inside your Supabase SQL Editor (`filo_telemetry_events`, `filo_feedback_items`, `filo_benchmark_runs`).
   - Add `SUPABASE_URL` and `SUPABASE_SERVICE_ROLE_KEY` to Vercel Environment Variables.
3. **Desktop API Origin (`FILO_API_ORIGIN`):**
   - Once your custom domain is live on Vercel, set `FILO_API_ORIGIN=https://your-domain.com` in GitHub Actions / build env so opt-in desktop health pings and direct bug reports point straight to your deployed backend.
