import { expect, Page, test } from '@playwright/test'

const DESKTOP_URL = 'http://localhost:1420'

async function installFiloBridge(page: Page) {
  await page.addInitScript(() => {
    const listeners = new Map<string, Array<(ev: { payload: unknown }) => void>>()
    const calls: Array<{ cmd: string; args?: Record<string, unknown> }> = []
    const drags: Array<{ item: string[]; icon: string }> = []

    const state = {
      settings: {
        hotkey: 'Option+Space',
        voiceHotkey: 'Option+Shift+Space',
        voiceTrigger: 'Tab',
        voiceAutoStop: true,
        voiceEnabled: true,
        semanticEnabled: true,
        deepDocReading: true,
        useSystemDictation: false,
        foldersAuthorized: false,
        folderAccessMode: 'manual',
        directHandoffEnabled: false,
        watchedFolders: ['/Users/sakar/Filo'],
        mcpLocalhostEnabled: false,
        mcpLocalhostPort: 3791,
        onboardingCompleted: false,
        onboardingVersion: 2,
        telemetryOptIn: false,
        account: null as null | {
          provider: string
          name: string
          email?: string | null
          handle?: string | null
          signedInAt: number
        },
      },
      perms: {
        fullDiskAccess: false,
        foldersGranted: false,
        microphoneStatus: 'not_determined',
        speechStatus: 'not_determined',
        accessibilityGranted: false,
      },
      resizedHeights: [] as number[],
    }

    const emit = (event: string, payload: unknown) => {
      for (const cb of listeners.get(event) ?? []) {
        cb({ payload })
      }
    }

    ;(window as unknown as Record<string, unknown>).__FILO_TEST_STATE__ = { state, calls, drags, emit }

    ;(window as unknown as Record<string, unknown>).__FILO_TEST_BRIDGE__ = {
      async invoke(cmd: string, args?: Record<string, unknown>) {
        calls.push({ cmd, args })
        switch (cmd) {
          case 'get_drag_icon_path':
            return '/tmp/drag-icon-32.png'
          case 'get_index_status':
            return { totalFiles: 315, indexedFiles: 315, isIndexing: true, lastUpdated: 1700000000 }
          case 'search_files': {
            const q = String(args?.query ?? '').toLowerCase()
            if (q.includes('zzz_no_such_file_xyz')) {
              return []
            }
            if (q.includes('design_fundamentals')) {
              return [
                {
                  fileId: 'df-1',
                  filename: 'design_fundamentals.md',
                  extension: 'md',
                  uri: '/Users/sakar/Filo/design_fundamentals.md',
                  sourceType: 'local',
                  matchType: 'filename',
                  snippet: 'sakar/Filo',
                  modifiedAt: 1700000500,
                  score: 0.99,
                },
              ]
            }
            return [0, 1, 2, 3, 4].map((i) => ({
              fileId: `file-${i}`,
              filename: i === 0 ? 'design_fundamentals.md' : `document_${i}.pdf`,
              extension: i === 0 ? 'md' : 'pdf',
              uri: `/Users/sakar/Filo/doc_${i}`,
              sourceType: 'local',
              matchType: 'filename',
              snippet: `sakar/Filo/sub_${i}`,
              modifiedAt: 1700000000 - i,
              score: 0.9 - i * 0.1,
            }))
          }
          case 'resize_overlay':
            state.resizedHeights.push(Number(args?.height ?? 68))
            return null
          case 'start_voice_capture':
            return null
          case 'stop_voice_capture':
            return null
          case 'set_dragging':
          case 'dismiss_overlay':
          case 'complete_onboarding':
          case 'open_preferences_window':
          case 'trigger_reindex':
          case 'open_privacy_settings':
            return null
          case 'request_microphone_permission':
            state.perms.microphoneStatus = 'granted'
            return state.perms
          case 'request_full_disk_access':
            state.settings.foldersAuthorized = true
            state.settings.folderAccessMode = 'full_system'
            state.perms.fullDiskAccess = true
            state.perms.foldersGranted = true
            return state.perms
          case 'allow_and_scan_folders':
            state.settings.foldersAuthorized = true
            state.settings.folderAccessMode = 'manual'
            state.perms.foldersGranted = true
            return state.perms
          case 'add_standard_folder': {
            const folder = String(args?.folder ?? 'desktop')
            const map: Record<string, string> = {
              desktop: '/Users/sakar/Desktop',
              documents: '/Users/sakar/Documents',
              downloads: '/Users/sakar/Downloads',
            }
            const next = map[folder]
            if (next && !state.settings.watchedFolders.includes(next)) {
              state.settings.watchedFolders.push(next)
            }
            state.settings.folderAccessMode = 'manual'
            return {
              defaultRoots: [],
              customRoots: state.settings.watchedFolders,
              activeRoots: [...state.settings.watchedFolders],
            }
          }
          case 'copy_files_to_clipboard':
            return null
          case 'copy_text_to_clipboard':
          case 'reveal_file_in_finder':
            return null
          case 'handoff_files': {
            const ids = Array.isArray(args?.fileIds) ? (args?.fileIds as string[]) : []
            return {
              action: args?.mode === 'dialog_inject' ? 'injected' : 'pasted',
              count: ids.length,
              targetApp: 'Google Chrome',
              isFileDialog: args?.mode === 'dialog_inject',
              stagedDir: ids.length > 1 ? '/tmp/filo-cache/batch-mock' : null,
              needsAccessibility: !state.perms.accessibilityGranted,
            }
          }
          case 'request_accessibility_permission':
            state.perms.accessibilityGranted = true
            state.settings.directHandoffEnabled = true
            return state.perms
          case 'relaunch_app':
            return null
          case 'request_speech_permission':
            state.perms.speechStatus = 'granted'
            return state.perms
          case 'suspend_hotkeys':
          case 'resume_hotkeys':
            return null
          case 'check_permissions':
            return state.perms
          case 'list_audio_input_devices':
            return [
              {
                name: 'MacBook Air Microphone',
                sampleRate: 48000,
                channels: 1,
                isDefault: false,
                isBluetoothHfp: false,
              },
              {
                name: 'PartyPal 30',
                sampleRate: 16000,
                channels: 1,
                isDefault: true,
                isBluetoothHfp: true,
              },
            ]
          case 'get_models_status':
            return { embeddingsReady: true, asrReady: true, modelsDir: '/tmp/models' }
          case 'get_settings':
            return state.settings
          case 'update_settings':
            state.settings = args?.next as typeof state.settings
            return state.settings
          case 'get_watched_folders': {
            const def =
              state.settings.folderAccessMode === 'full_system' || state.settings.foldersAuthorized
                ? ['/Users/sakar/Desktop', '/Users/sakar/Documents', '/Users/sakar/Downloads']
                : []
            return {
              defaultRoots: def,
              customRoots: state.settings.watchedFolders,
              activeRoots: [...def, ...state.settings.watchedFolders],
            }
          }
          case 'pick_watched_folder':
            if (!state.settings.watchedFolders.includes('/Users/sakar/Projects')) {
              state.settings.watchedFolders.push('/Users/sakar/Projects')
            }
            return {
              defaultRoots: ['/Users/sakar/Desktop', '/Users/sakar/Documents', '/Users/sakar/Downloads'],
              customRoots: state.settings.watchedFolders,
              activeRoots: ['/Users/sakar/Desktop', '/Users/sakar/Documents', '/Users/sakar/Downloads', ...state.settings.watchedFolders],
            }
          case 'get_oauth_capabilities':
            return { githubConfigured: false, googleConfigured: false }
          case 'sign_in_local_profile':
            state.settings.account = {
              provider: 'local',
              name: String(args?.name ?? 'Sakar'),
              email: args?.email ? String(args.email) : null,
              handle: 'sakar',
              signedInAt: 1700000000,
            }
            return state.settings.account
          case 'sign_out_account':
            state.settings.account = null
            return null
          case 'get_mcp_clients_status':
            return [
              {
                id: 'claude',
                name: 'Claude Desktop',
                description: 'Let Claude query your indexed files & Excel cells over stdio',
                installed: Boolean((state as unknown as Record<string, boolean>).mcpClaudeInstalled),
                detected: true,
                configPath: '/Users/sakar/Library/Application Support/Claude/claude_desktop_config.json',
              },
              {
                id: 'cursor',
                name: 'Cursor',
                description: 'Give Cursor instant local read-only file handles via MCP',
                installed: false,
                detected: true,
                configPath: '/Users/sakar/.cursor/mcp.json',
              },
            ]
          case 'install_mcp_client':
            if (args?.clientId === 'claude') {
              ;(state as unknown as Record<string, boolean>).mcpClaudeInstalled = true
            }
            return [
              {
                id: 'claude',
                name: 'Claude Desktop',
                description: 'Let Claude query your indexed files & Excel cells over stdio',
                installed: true,
                detected: true,
                configPath: '/Users/sakar/Library/Application Support/Claude/claude_desktop_config.json',
              },
              {
                id: 'cursor',
                name: 'Cursor',
                description: 'Give Cursor instant local read-only file handles via MCP',
                installed: false,
                detected: true,
                configPath: '/Users/sakar/.cursor/mcp.json',
              },
            ]
          case 'get_mcp_config_snippet':
            return '{"mcpServers":{"filo":{"command":"filo","args":["--mcp"]}}}'
          case 'test_mcp_server':
            return {
              ok: true,
              latencyMs: 14,
              executable: '/Applications/Filo.app/Contents/MacOS/filo',
              toolsCount: 2,
              sampleHits: 2,
              message:
                'Verified live stdio MCP (/Applications/Filo.app/Contents/MacOS/filo) — 2 tools ready, 2 sample hits in 14ms',
            }
          case 'get_app_version':
            return '0.2.0'
          case 'get_local_reflex_stats':
            return {
              enabled: state.settings.telemetryOptIn,
              hotkeyWakeCount: state.settings.telemetryOptIn ? 12 : 0,
              lastWakeUs: state.settings.telemetryOptIn ? 8400 : 0,
              avgWakeUs: state.settings.telemetryOptIn ? 9100 : 0,
              dropCount: state.settings.telemetryOptIn ? 9 : 0,
              lastSearchToDropMs: state.settings.telemetryOptIn ? 1420 : 0,
            }
          case 'set_mcp_allowed_folders':
            return Array.isArray(args?.folders) ? args.folders : []
          case 'get_diagnostic_packet':
            return {
              appVersion: '0.3.2',
              os: 'macos',
              arch: 'aarch64',
              voiceEngine: 'offline_neural',
              noiseCancellationMode: 'auto',
              semanticEnabled: true,
              ocrEnabled: true,
              deepDocReading: true,
              folderAccessMode: state.settings.folderAccessMode,
              watchedFoldersCount: state.settings.watchedFolders.length,
              indexedFiles: 315,
              mcpLocalhostEnabled: state.settings.mcpLocalhostEnabled,
              embeddingsReady: true,
              asrReady: true,
              microphoneStatus: state.perms.microphoneStatus,
              accessibilityGranted: state.perms.accessibilityGranted,
              fullDiskAccess: state.perms.fullDiskAccess,
              telemetryOptIn: state.settings.telemetryOptIn,
              lastWakeUs: 8400,
              avgWakeUs: 9100,
              dropCount: 9,
              lastSearchToDropMs: 1420,
            }
          case 'submit_feedback_direct':
            return {
              ok: true,
              referenceId: 'FILO-TEST01',
              message: 'Received cleanly (FILO-TEST01). Zero personal files or searches were shared.',
            }
          case 'check_for_updates':
            return {
              available: false,
              currentVersion: '0.2.0',
              version: null,
              notes: null,
              error: null,
            }
          default:
            return null
        }
      },
      listen(event: string, cb: (ev: { payload: unknown }) => void) {
        const list = listeners.get(event) ?? []
        list.push(cb)
        listeners.set(event, list)
        return () => {
          listeners.set(
            event,
            (listeners.get(event) ?? []).filter((x) => x !== cb),
          )
        }
      },
      async startDrag(opts: { item: string[]; icon: string }, onDone?: () => void) {
        drags.push(opts)
        if (onDone) setTimeout(onDone, 50)
      },
    }
  })
}

test.describe('Fi/o Desktop UI Regression Suite', () => {
  test('overlay fits capped 3 rows + status strip without bottom clipping, finds underscore files, and retries voice', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(DESKTOP_URL)

    const input = page.getByTestId('overlay-search-input')
    await input.fill('document')

    const row2 = page.getByTestId('overlay-result-row-2')
    const row3 = page.getByTestId('overlay-result-row-3')
    const strip = page.getByTestId('overlay-status-strip')
    const overlay = page.getByTestId('filo-overlay')

    await expect(row2).toBeVisible()
    await expect(row3).toHaveCount(0)
    await expect(strip).toBeVisible()

    const overlayBox = await overlay.boundingBox()
    const row2Box = await row2.boundingBox()
    const stripBox = await strip.boundingBox()
    expect(overlayBox).not.toBeNull()
    expect(row2Box).not.toBeNull()
    expect(stripBox).not.toBeNull()

    // Guarantee the 3rd row and status strip are completely unclipped inside the panel height.
    expect(row2Box!.y + row2Box!.height).toBeLessThanOrEqual(overlayBox!.y + overlayBox!.height)
    expect(stripBox!.y + stripBox!.height).toBeLessThanOrEqual(overlayBox!.y + overlayBox!.height + 1)

    // Verify ResizeObserver synced exact unclipped height >= 260px.
    const resizedHeights = await page.evaluate(
      () => (window as unknown as { __FILO_TEST_STATE__: { state: { resizedHeights: number[] } } }).__FILO_TEST_STATE__.state.resizedHeights,
    )
    expect(resizedHeights[resizedHeights.length - 1]).toBeGreaterThanOrEqual(260)

    // Underscore exact filename query returns design_fundamentals.md with parent folder snippet.
    await input.fill('design_fundamentals.md')
    await expect(page.getByText('design_fundamentals.md')).toBeVisible()
    await expect(page.getByText('sakar/Filo', { exact: true })).toBeVisible()

    // Test first-click drag threshold (>= 4px movement triggers native drag with crisp 32x32 icon).
    const firstRow = page.getByTestId('overlay-result-row-0')
    const r0 = (await firstRow.boundingBox())!
    await page.mouse.move(r0.x + 120, r0.y + 20)
    await page.mouse.down()
    await page.mouse.move(r0.x + 135, r0.y + 28)
    await page.mouse.up()

    const drags = await page.evaluate(
      () => (window as unknown as { __FILO_TEST_STATE__: { drags: Array<{ item: string[]; icon: string }> } }).__FILO_TEST_STATE__.drags,
    )
    expect(drags.length).toBe(1)
    expect(drags[0].icon).toContain('drag-icon-32.png')

    // v0.3.6 quick in-place actions: Reveal in Finder button & Cmd+Shift+C copy snippet
    await expect(page.getByTestId('overlay-reveal-selected')).toBeVisible()
    await page.getByTestId('overlay-reveal-selected').click()
    await page.keyboard.press('Meta+Shift+KeyC')
    const quickCalls = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string }> }
        }
      ).__FILO_TEST_STATE__.calls.map((c) => c.cmd),
    )
    expect(quickCalls).toContain('reveal_file_in_finder')
    expect(quickCalls).toContain('copy_text_to_clipboard')

    // Unrelated query surfaces clear "No results found" empty state
    await input.fill('zzz_no_such_file_xyz')
    await expect(page.getByTestId('overlay-no-results')).toContainText('No results found')

    // Multi-file bulk selection & copy across queries
    await input.fill('document')
    await expect(page.getByTestId('overlay-result-row-1')).toBeVisible()
    await page.getByTestId('overlay-select-toggle-1').click()
    await input.fill('design_fundamentals.md')
    await expect(page.getByTestId('overlay-result-row-0')).toBeVisible()
    await page.getByTestId('overlay-select-toggle-0').click()

    const selBar = page.getByTestId('overlay-selection-bar')
    await expect(selBar).toBeVisible()
    await expect(selBar).toContainText('2 selected')
    await page.getByTestId('overlay-copy-staged').click()
    await expect(selBar).toHaveCount(0)

    const clipboardCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
        }
      ).__FILO_TEST_STATE__.calls.find((c) => c.cmd === 'copy_files_to_clipboard'),
    )
    expect((clipboardCall?.args?.fileIds as string[] | undefined)?.length).toBe(2)

    // Phase 3 Track A + B: waking over an upload dialog surfaces dialog badge & direct Insert N handoff
    await page.evaluate(() => {
      ;(window as unknown as { __FILO_TEST_STATE__: { emit: (e: string, p: unknown) => void } }).__FILO_TEST_STATE__.emit('overlay:woke', {
        mode: 'search',
        targetApp: 'Google Chrome',
        isFileDialog: true,
        accessibilityGranted: true,
        directHandoffEnabled: true,
      })
    })
    await expect(page.getByTestId('overlay-dialog-detected')).toContainText('Google Chrome')
    await input.fill('document')
    await expect(page.getByTestId('overlay-result-row-0')).toBeVisible()
    await page.getByTestId('overlay-select-toggle-0').click()
    await expect(page.getByTestId('overlay-handoff-staged')).toContainText('Insert 1')
    await page.getByTestId('overlay-handoff-staged').click()
    const handoffCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
        }
      ).__FILO_TEST_STATE__.calls.find((c) => c.cmd === 'handoff_files'),
    )
    expect(handoffCall?.args?.mode).toBe('dialog_inject')

    // Clear query for voice error check & Escape cancel check
    await input.fill('document')

    // Voice error surfaces Retry button, retry enters Listening, and Escape cleanly cancels capture.
    await page.getByTestId('overlay-mic-button').click()
    await page.evaluate(() => {
      ;(window as unknown as { __FILO_TEST_STATE__: { emit: (e: string, p: unknown) => void } }).__FILO_TEST_STATE__.emit('voice:error', {
        message: 'No speech heard — click Retry',
      })
    })
    await expect(page.getByTestId('overlay-voice-retry')).toBeVisible()
    await page.getByTestId('overlay-voice-retry').click()
    await expect(page.getByText(/Listening/)).toBeVisible()
    await page.keyboard.press('Escape')
    const cancelCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string }> }
        }
      ).__FILO_TEST_STATE__.calls.some((c) => c.cmd === 'cancel_voice_capture'),
    )
    expect(cancelCall).toBe(true)
  })

  test('onboarding wizard handles zero-wall 2-step setup with direct toggles and completion', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(`${DESKTOP_URL}#onboarding`)

    // Step 1 defaults to Manual Folders (no silent full-disk access) with quick standard folder pills
    await expect(page.getByText('Continue & Open macOS Prompt')).toHaveCount(0)
    await page.getByTestId('onboarding-add-desktop').click()
    await page.getByTestId('toggle-folders-permission').check()
    await expect(page.getByText('Full Access')).toBeVisible()

    await page.getByTestId('toggle-mic-permission').check()
    await expect(page.getByText('Allowed', { exact: true })).toBeVisible()

    // Toggle semantic search off in Step 1, then advance to Step 2 and verify click-to-listen stays active.
    await page.getByTestId('toggle-semantic-enabled').uncheck()
    await page.getByTestId('onboarding-next').click()
    const testMic = page.getByTestId('onboarding-test-mic')
    await expect(testMic).toBeVisible()
    await testMic.click()
    await expect(testMic).toContainText('Stop')
    await page.getByTestId('onboarding-finish').click()

    const called = await page.evaluate(() =>
      (window as unknown as { __FILO_TEST_STATE__: { calls: Array<{ cmd: string }> } }).__FILO_TEST_STATE__.calls.map(
        (c) => c.cmd,
      ),
    )
    expect(called).toContain('request_full_disk_access')
    expect(called).toContain('request_microphone_permission')
    expect(called).toContain('complete_onboarding')
  })

  test('command center records custom hotkeys, adds folders, installs 1-click MCP, checks updates, and manages account', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(`${DESKTOP_URL}#preferences`)

    // Default Hotkeys tab: record custom Command+Shift+K for Search Hotkey & toggle Phase 3 Direct Handoff
    const recorder = page.getByTestId('recorder-search-hotkey')
    await recorder.click()
    await expect(recorder).toContainText('Press keys')
    await page.keyboard.press('Meta+Shift+KeyK')
    await expect(recorder).toHaveText('⌘ ⇧ K')
    await page.getByTestId('prefs-toggle-direct-handoff').check()
    await expect(page.getByText('Ready', { exact: true })).toBeVisible()

    // Folders tab: add custom folder & switch manual vs full-system mode
    await page.getByTestId('cc-tab-folders').click()
    await page.getByTestId('prefs-quick-add-downloads').click()
    await expect(page.getByText('/Users/sakar/Downloads')).toBeVisible()
    await page.getByTestId('cc-add-folder').click()
    await expect(page.getByText('/Users/sakar/Projects')).toBeVisible()

    // Voice & AI tab: streamlined main card with collapsible advanced local engines
    await page.getByTestId('cc-tab-voice').click()
    await expect(page.getByTestId('cc-toggle-advanced-engines')).toBeVisible()
    await page.getByTestId('cc-toggle-advanced-engines').click()
    await expect(page.getByLabel('Image and Scanned Document OCR')).toBeVisible()

    // MCP tab: 1-click Add to Claude, folder scope toggle & live Test Connection
    await page.getByTestId('cc-tab-mcp').click()
    await page.getByTestId('mcp-client-claude').getByRole('button').click()
    await expect(page.getByTestId('mcp-client-claude')).toContainText('Added')
    await expect(page.getByTestId('cc-mcp-folder-scope')).toBeVisible()
    await page.getByTestId('cc-test-mcp').click()
    await expect(page.getByTestId('cc-mcp-test-result')).toContainText('Verified live stdio MCP')

    // Account & Privacy tab: shows honest offline OAuth notice, local sign-in/out & opt-in reflex telemetry
    await page.getByTestId('cc-tab-account').click()
    await expect(page.getByTestId('cc-oauth-offline-note')).toBeVisible()
    await page.getByTestId('cc-local-name').fill('Sakar')
    await page.getByTestId('cc-local-signin-btn').click()
    await expect(page.getByTestId('cc-account-name')).toHaveText('Sakar')
    await page.getByTestId('cc-toggle-telemetry').check()
    await expect(page.getByTestId('cc-reflex-stats-panel')).toContainText('12 / 9')
    await page.getByTestId('cc-sign-out').click()
    await expect(page.getByTestId('cc-local-name')).toBeVisible()

    // Support / Report Issue tab: non-tech 1-tap symptom picker & transparent privacy-safe receipt
    await page.getByTestId('cc-tab-feedback').click()
    await expect(page.getByTestId('cc-feedback-section')).toBeVisible()
    await page.getByTestId('feedback-symptom-search_miss').click()
    await page.getByTestId('cc-feedback-note').fill('Could not find Q4 vendor tax receipt')
    await page.getByTestId('cc-toggle-receipt').click()
    await expect(page.getByTestId('cc-diagnostic-preview')).toContainText('indexed files')
    await expect(page.getByTestId('cc-diagnostic-preview')).toContainText('v0.3.2')
    await page.getByTestId('cc-feedback-direct').click()
    await expect(page.getByTestId('cc-feedback-banner')).toContainText('FILO-TEST01')

    // Updates tab: check for updates
    await page.getByTestId('cc-tab-updates').click()
    await page.getByTestId('cc-check-updates').click()
    await expect(page.getByTestId('cc-update-status')).toContainText('v0.2.0 is up to date')
  })
})
