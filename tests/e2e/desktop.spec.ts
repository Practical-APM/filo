import { expect, Page, test } from '@playwright/test'

const DESKTOP_URL = 'http://localhost:1420'

async function installFiloBridge(page: Page) {
  await page.addInitScript(() => {
    Object.defineProperty(navigator, 'platform', { value: 'MacIntel', configurable: true })
    Object.defineProperty(navigator, 'userAgent', {
      value: 'Mozilla/5.0 (Macintosh; Intel Mac OS X 15_0) AppleWebKit/537.36 Chrome/131.0.0.0',
      configurable: true,
    })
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
        sensitiveGuardrailEnabled: true,
        customBlockedTerms: [] as string[],
        confirmBeforeInsert: false,
        singleKeyTrigger: 'right_option',
        ambientPillEnabled: true,
        ideAtPathEnabled: true,
        handsFreeEnabled: false,
      },
      handsFreeStatus: {
        enabled: false,
        active: false,
        pauseReason: null as string | null,
        calibrated: false,
        sampleCount: 0,
        wakePhrase: 'Hey Filo',
      },
      perms: {
        fullDiskAccess: false,
        foldersGranted: false,
        microphoneStatus: 'not_determined',
        speechStatus: 'not_determined',
        accessibilityGranted: false,
      },
      aliases: [] as Array<{
        id: string
        fileId: string
        alias: string
        filename: string
        extension: string
        uri: string
        createdAt: number
      }>,
      learnedAliases: [
        {
          queryNorm: 'vendor contract',
          fileId: 'file-1',
          filename: 'document_1.pdf',
          extension: 'pdf',
          uri: '/Users/sakar/Filo/document_1.pdf',
          confirmCount: 3,
          lastConfirmedAt: 1700000600,
        },
      ],
      voiceCorrections: [
        {
          heardNorm: 'exl',
          targetTerm: 'excel',
          confirmCount: 2,
        },
      ],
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
            if (q.includes('zzz_no_such_file_xyz') || q.includes('aws_credentials')) {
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
          case 'start_drag_out': {
            const fid = String(args?.fileId ?? 'file-0')
            const uris = Array.isArray(args?.stagedFileIds) && args.stagedFileIds.length > 0
              ? (args.stagedFileIds as string[]).map((id) => `/Users/sakar/Filo/${id}.pdf`)
              : [`/Users/sakar/Filo/${fid}.md`]
            return { uri: uris[0], uris, iconPath: '/tmp/drag-icon-32.png' }
          }
          case 'finish_drag_out':
            return null
          case 'set_dragging':
          case 'dismiss_overlay':
          case 'complete_onboarding':
          case 'open_preferences_window':
          case 'trigger_reindex':
          case 'open_privacy_settings':
            return null
          case 'run_local_benchmark_suite':
            return {
              schemaVersion: '1.0',
              platform: 'macos',
              os: 'macOS (aarch64)',
              cpu: '8-core aarch64',
              ramGb: 0,
              timestampUtc: '2026-12-29T16:00:00Z',
              metrics: [
                {
                  area: 'Keyword & spreadsheet search (4k sample)',
                  measured: '0.28 ms p50 · 0.42 ms p95',
                  target: 'Under 5 ms',
                  status: 'Beats Goal',
                },
              ],
            }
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
          case 'get_file_preview_info': {
            const fid = String(args?.fileId ?? 'file-1')
            const isPdf = fid === 'file-1' || fid === 'file-2'
            const pdfName = fid === 'file-2' ? 'document_2.pdf' : 'document_1.pdf'
            return {
              fileId: fid,
              filename: isPdf ? pdfName : 'design_fundamentals.md',
              extension: isPdf ? 'pdf' : 'md',
              uri: isPdf ? `/Users/sakar/Filo/${pdfName}` : '/Users/sakar/Filo/design_fundamentals.md',
              sizeBytes: 428_000,
              modifiedAt: 1700000500,
              aliases: state.aliases.filter((a) => a.fileId === fid).map((a) => a.alias),
              supportedActions: isPdf
                ? [
                    {
                      id: 'pdf_to_docx',
                      label: '-> Word (.docx)',
                      hint: 'Extract text into a clean editable Word file',
                      targetExtension: 'docx',
                      action: { kind: 'pdfToDocx' },
                    },
                    {
                      id: 'pdf_to_txt',
                      label: '-> Text (.txt)',
                      hint: 'Extract clean plain text file for notes or uploads',
                      targetExtension: 'txt',
                      action: { kind: 'pdfToTxt' },
                    },
                  ]
                : [],
              contextLabel: 'Docs, Decks & Sheets priority',
              previewExcerpt: isPdf
                ? 'Quarter 4 vendor services contract and renewal pricing schedule.'
                : 'Warm ivory Scandinavian visual guardrails.',
              pageCount: isPdf ? 6 : null,
              dimensions: null,
              sheetNames: [],
            }
          }
          case 'transform_and_stage_file': {
            const kind = String((args?.action as { kind?: string } | undefined)?.kind ?? 'pdfToDocx')
            if (kind === 'pdfSplit') {
              return {
                sourcePath: '/Users/sakar/Filo/document_1.pdf',
                stagedPath: '/tmp/filo-cache/transforms/document_1_pages_1-2.pdf',
                filename: 'document_1_pages_1-2.pdf',
                extension: 'pdf',
                sizeBytes: 94_200,
                actionLabel: 'Split PDF (1-2)',
                summary: 'Extracted 2 lossless vector page(s)',
              }
            }
            if (kind === 'stageRenamedCopy') {
              return {
                sourcePath: '/Users/sakar/Filo/document_1.pdf',
                stagedPath: '/tmp/filo-cache/transforms/Clean_Vendor_Deck.pdf',
                filename: 'Clean_Vendor_Deck.pdf',
                extension: 'pdf',
                sizeBytes: 428_000,
                actionLabel: 'Staged Clean Copy',
                summary: 'Staged renamed read-only copy (418.0 KB)',
              }
            }
            return {
              sourcePath: '/Users/sakar/Filo/document_1.pdf',
              stagedPath: '/tmp/filo-cache/transforms/document_1_17977000.docx',
              filename: 'document_1_17977000.docx',
              extension: 'docx',
              sizeBytes: 18_420,
              actionLabel: 'PDF -> Word (.docx)',
              summary: 'Converted 14 extracted paragraphs to Word',
            }
          }
          case 'parse_search_command': {
            const q = String(args?.query ?? '').toLowerCase()
            if ((q.includes('convert') && q.includes('docx')) || q.includes('/docx')) {
              return {
                rawQuery: String(args?.query ?? ''),
                cleanSearchQuery: 'document',
                actionHint: { kind: 'convertPdfToDocx' },
                actionLabel: 'Convert -> Word (.docx)',
                actionSummary: 'Extract text to Word & stage in /tmp/filo-cache',
              }
            }
            if (q.includes('/split')) {
              return {
                rawQuery: String(args?.query ?? ''),
                cleanSearchQuery: 'document',
                actionHint: { kind: 'splitPdf', pageRange: '1-2' },
                actionLabel: 'Split pages 1-2 (.pdf)',
                actionSummary: 'Extract lossless vector PDF pages',
              }
            }
            if (q.includes('/txt')) {
              return {
                rawQuery: String(args?.query ?? ''),
                cleanSearchQuery: 'document',
                actionHint: { kind: 'convertPdfToTxt' },
                actionLabel: 'Extract -> Text (.txt)',
                actionSummary: 'Extract clean plain text file in cache',
              }
            }
            return {
              rawQuery: String(args?.query ?? ''),
              cleanSearchQuery: String(args?.query ?? ''),
              actionHint: null,
              actionLabel: null,
              actionSummary: null,
            }
          }
          case 'copy_extracted_file_text':
            return 1420
          case 'check_guardrail_hidden_count': {
            const q = String(args?.query ?? '').toLowerCase()
            return q.includes('aws_credentials') ? 1 : 0
          }
          case 'execute_action_hint_on_file':
            return {
              sourcePath: '/Users/sakar/Filo/document_1.pdf',
              stagedPath: '/tmp/filo-cache/transforms/document_1_cmd.docx',
              filename: 'document_1_cmd.docx',
              extension: 'docx',
              sizeBytes: 19_100,
              actionLabel: 'PDF -> Word (.docx)',
              summary: 'Converted 14 extracted paragraphs to Word',
            }
          case 'batch_transform_and_stage': {
            const kind = String((args?.action as { kind?: string } | undefined)?.kind ?? 'zipBundle')
            if (kind === 'mergePdfs') {
              return {
                stagedPath: '/tmp/filo-cache/transforms/merged_documents_1.pdf',
                allStagedPaths: ['/tmp/filo-cache/transforms/merged_documents_1.pdf'],
                filename: 'merged_documents_1.pdf',
                extension: 'pdf',
                sizeBytes: 840_000,
                actionLabel: 'Merged PDF',
                summary: 'Merged 2 PDFs (12 pages, 820.3 KB)',
              }
            }
            if (kind === 'imagesToPdf') {
              return {
                stagedPath: '/tmp/filo-cache/transforms/combined_images_1.pdf',
                allStagedPaths: ['/tmp/filo-cache/transforms/combined_images_1.pdf'],
                filename: 'combined_images_1.pdf',
                extension: 'pdf',
                sizeBytes: 640_000,
                actionLabel: 'Images -> Multi-Page PDF',
                summary: 'Combined 2 image(s) into 1 PDF',
              }
            }
            if (kind === 'stageRenamedBatch') {
              const pfx = String((args?.action as { prefix?: string } | undefined)?.prefix ?? 'Q4')
              return {
                stagedPath: `/tmp/filo-cache/transforms/${pfx}_01_document_1.pdf`,
                allStagedPaths: [
                  `/tmp/filo-cache/transforms/${pfx}_01_document_1.pdf`,
                  `/tmp/filo-cache/transforms/${pfx}_02_document_2.pdf`,
                ],
                filename: `${pfx}_01_document_1.pdf`,
                extension: 'batch',
                sizeBytes: 512_000,
                actionLabel: 'Batch Renamed Copies',
                summary: `Staged 2 renamed read-only file(s) with prefix "${pfx}"`,
              }
            }
            return {
              stagedPath: '/tmp/filo-cache/transforms/filo_bundle_1.zip',
              allStagedPaths: ['/tmp/filo-cache/transforms/filo_bundle_1.zip'],
              filename: 'filo_bundle_1.zip',
              extension: 'zip',
              sizeBytes: 512_000,
              actionLabel: 'ZIP Archive',
              summary: 'Bundled 2 file(s) (500.0 KB)',
            }
          }
          case 'set_file_alias': {
            const fid = String(args?.fileId ?? 'file-1')
            const alias = String(args?.alias ?? '')
            const rec = {
              id: `alias_${fid}_${alias}`,
              fileId: fid,
              alias,
              filename: fid === 'file-1' ? 'document_1.pdf' : 'design_fundamentals.md',
              extension: fid === 'file-1' ? 'pdf' : 'md',
              uri: fid === 'file-1' ? '/Users/sakar/Filo/document_1.pdf' : '/Users/sakar/Filo/design_fundamentals.md',
              createdAt: 1700000600,
            }
            state.aliases = [rec, ...state.aliases.filter((a) => a.id !== rec.id)]
            return rec
          }
          case 'rename_file_alias': {
            const fid = String(args?.fileId ?? 'file-1')
            const oldAlias = String(args?.oldAlias ?? '')
            const newAlias = String(args?.newAlias ?? '')
            const prev = state.aliases.find((a) => a.fileId === fid && a.alias === oldAlias)
            const rec = {
              id: `alias_${fid}_${newAlias}`,
              fileId: fid,
              alias: newAlias,
              filename: prev?.filename ?? 'document_1.pdf',
              extension: prev?.extension ?? 'pdf',
              uri: prev?.uri ?? '/Users/sakar/Filo/document_1.pdf',
              createdAt: 1700000610,
            }
            state.aliases = [
              rec,
              ...state.aliases.filter((a) => !(a.fileId === fid && (a.alias === oldAlias || a.alias === newAlias))),
            ]
            return rec
          }
          case 'search_files_for_alias': {
            const q = String(args?.query ?? '').toLowerCase()
            const catalog = [
              {
                fileId: 'file-1',
                filename: 'document_1.pdf',
                extension: 'pdf',
                uri: '/Users/sakar/Filo/document_1.pdf',
                sourceType: 'local',
                matchType: 'filename',
                snippet: 'Quarter 4 vendor agreement',
                modifiedAt: 1700000100,
                score: 1.0,
              },
              {
                fileId: 'file-0',
                filename: 'design_fundamentals.md',
                extension: 'md',
                uri: '/Users/sakar/Filo/design_fundamentals.md',
                sourceType: 'local',
                matchType: 'filename',
                snippet: 'Filo design fundamentals',
                modifiedAt: 1700000000,
                score: 0.9,
              },
            ]
            return q ? catalog.filter((c) => c.filename.toLowerCase().includes(q)) : catalog
          }
          case 'pick_alias_file':
            return {
              fileId: 'file-1',
              filename: 'document_1.pdf',
              extension: 'pdf',
              uri: '/Users/sakar/Filo/document_1.pdf',
              sourceType: 'local',
              matchType: 'filename',
              snippet: 'Filo',
              modifiedAt: 1700000100,
              score: 1.0,
            }
          case 'remove_file_alias':
            state.aliases = state.aliases.filter(
              (a) => !(a.fileId === String(args?.fileId ?? '') && a.alias === String(args?.alias ?? '')),
            )
            return true
          case 'list_file_aliases':
            return state.aliases
          case 'get_diagnostic_packet':
            return {
              appVersion: '0.5.0',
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
              currentVersion: '0.5.0',
              version: null,
              notes: null,
              error: null,
            }
          case 'get_app_version':
            return '0.5.0'
          case 'get_hands_free_status':
            return state.handsFreeStatus
          case 'capture_wake_calibration_sample':
            state.handsFreeStatus = {
              ...state.handsFreeStatus,
              sampleCount: 3,
              calibrated: true,
            }
            emit('wake-calibration:updated', state.handsFreeStatus)
            return state.handsFreeStatus
          case 'save_text_file':
            return true
          case 'get_just_landed_files':
            return [
              {
                fileId: 'landed-1',
                filename: 'Screenshot_2026_12_24.png',
                extension: 'png',
                uri: '/Users/sakar/Desktop/Screenshot_2026_12_24.png',
                sourceType: 'local',
                matchType: 'filename',
                snippet: 'sakar/Desktop',
                modifiedAt: 1700000900,
                score: 1.0,
                matchedAlias: null,
                thumbnailDataUrl:
                  'data:image/png;base64,iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR42mNk+M9QDwADhgGAWjR9awAAAABJRU5ErkJggg==',
              },
            ]
          case 'get_reflex_metrics':
            return {
              lastWakeUs: 4200,
              hotkey: state.settings.hotkey,
              voiceHotkey: state.settings.voiceHotkey,
              voiceTrigger: state.settings.voiceTrigger,
              singleKeyChordSafe: true,
            }
          case 'set_onboarding_live_test':
            return null
          case 'run_quick_hotkey_transform':
            return {
              sourcePath: '/Users/sakar/Desktop/Screenshot_2026_12_24.png',
              stagedPath: '/tmp/filo-cache/transforms/Screenshot_2026_12_24_1280px.png',
              filename: 'Screenshot_2026_12_24_1280px.png',
              extension: 'png',
              sizeBytes: 120_000,
              actionLabel: 'Resized Image (1280px)',
              summary: 'Quick shrink staged read-only',
            }
          case 'copy_ide_at_path':
            return '@/Users/sakar/Desktop/Screenshot_2026_12_24.png'
          case 'dismiss_ambient_pill':
            return null
          case 'list_learned_aliases':
            return state.learnedAliases
          case 'list_voice_corrections':
            return state.voiceCorrections
          case 'remove_voice_correction':
            state.voiceCorrections = state.voiceCorrections.filter(
              (v) =>
                !(
                  v.heardNorm === String(args?.heardNorm ?? '') &&
                  v.targetTerm === String(args?.targetTerm ?? '')
                ),
            )
            return true
          case 'clear_voice_corrections':
            state.voiceCorrections = []
            return 1
          case 'remove_learned_alias':
            state.learnedAliases = state.learnedAliases.filter(
              (a) => !(a.queryNorm === String(args?.queryNorm ?? '') && a.fileId === String(args?.fileId ?? '')),
            )
            return true
          case 'promote_learned_alias': {
            const qNorm = String(args?.queryNorm ?? '')
            const fid = String(args?.fileId ?? '')
            state.learnedAliases = state.learnedAliases.filter(
              (a) => !(a.queryNorm === qNorm && a.fileId === fid),
            )
            state.aliases = [
              {
                id: `alias_${fid}_${qNorm}`,
                fileId: fid,
                alias: qNorm,
                filename: 'document_1.pdf',
                extension: 'pdf',
                uri: '/Users/sakar/Filo/document_1.pdf',
                createdAt: 1700000700,
              },
              ...state.aliases,
            ]
            return state.aliases
          }
          case 'export_team_alias_pack_json':
            return JSON.stringify(
              {
                version: 1,
                packName: String(args?.packName ?? 'Team Shortcuts'),
                exportedAtUtc: '2026-12-24T10:00:00Z',
                entries: [{ alias: 'vendor contract', filenameHint: 'document_1.pdf', folderHint: 'Filo' }],
              },
              null,
              2,
            )
          case 'import_team_alias_pack_json':
            return { imported: 1, unmatched: [], skippedSensitive: 0 }
          case 'get_impact_summary':
            return {
              totalGrabs: 24,
              weeklyGrabs: 9,
              excelSkipsEstimate: 6,
              ocrHitsCount: 5,
              top1RatePct: 83,
              top2RatePct: 92,
              pasteSuccessRatePct: 96,
              pasteAttempts: 12,
              topApp: 'ide',
              avgWakeMs: 9,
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
      async startDrag(
        opts: { item: string[]; icon: string },
        onDone?: (payload: { result: string }) => void,
      ) {
        drags.push(opts)
        if (onDone) setTimeout(() => onDone({ result: 'Dropped' }), 50)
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
    await expect(page.getByTestId('overlay-toggle-more-hits')).toBeVisible()
    await page.getByTestId('overlay-toggle-more-hits').click()
    await expect(row3).toBeVisible()
    await page.getByTestId('overlay-toggle-more-hits').click()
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
    await expect
      .poll(async () => {
        const calls = await page.evaluate(() =>
          (
            window as unknown as {
              __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
            }
          ).__FILO_TEST_STATE__.calls,
        )
        const hasStart = calls.some((c) => c.cmd === 'start_drag_out')
        const hasFinish = calls.some(
          (c) => c.cmd === 'finish_drag_out' && c.args?.dismiss === true,
        )
        return hasStart && hasFinish
      })
      .toBe(true)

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

  test('onboarding wizard handles calm 4-step studio setup with opt-in controls and completion', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(`${DESKTOP_URL}#onboarding`)

    // Step 1: Folders (Manual Folders default + optional Full System Access)
    await expect(page.getByTestId('onboarding-step-1')).toBeVisible()
    await expect(page.getByText('Continue & Open macOS Prompt')).toHaveCount(0)
    await page.getByTestId('onboarding-add-desktop').click()
    await page.getByTestId('toggle-folders-permission').check()
    await expect(page.getByText('Full Access')).toBeVisible()
    await page.getByTestId('onboarding-next').click()

    // Step 2: Voice & Engine (Mic slider + Offline Pack)
    await expect(page.getByTestId('onboarding-step-2')).toBeVisible()
    await page.getByTestId('toggle-mic-permission').check()
    await expect(page.getByText('Allowed', { exact: true })).toBeVisible()
    await page.getByTestId('toggle-semantic-enabled').uncheck()
    await page.getByTestId('onboarding-next').click()

    // Step 3: Trigger & Paste (Single-Key default + Auto-Paste + Opt-in Hands-Free calibration guard)
    await expect(page.getByTestId('onboarding-step-3')).toBeVisible()
    await page.getByTestId('onboarding-toggle-direct-handoff').check()
    await expect(page.getByTestId('onboarding-autopaste-ready')).toBeVisible()
    await expect(page.getByTestId('onboarding-toggle-hands-free')).not.toBeChecked()
    await page.getByTestId('onboarding-toggle-hands-free').click()
    await expect(page.getByTestId('onboarding-toggle-hands-free')).not.toBeChecked()
    await page.getByTestId('onboarding-record-wake-sample').click()
    await page.getByTestId('onboarding-toggle-hands-free').check()
    await expect(page.getByTestId('onboarding-hands-free-disclosure')).toBeVisible()
    await page.getByTestId('onboarding-toggle-hands-free').uncheck()
    await page.getByTestId('onboarding-next').click()

    // Step 4: Try Live & Complete
    await expect(page.getByTestId('onboarding-step-4')).toBeVisible()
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
    expect(called).toContain('request_accessibility_permission')
    expect(called).toContain('complete_onboarding')
  })

  test('settings window manages overview hotkeys, files & aliases, voice & safety, MCP tools, and feedback', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(`${DESKTOP_URL}#preferences`)

    // Overview tab: record custom Command+Shift+K, verify Single-Key trigger, Auto-Paste, Telemetry & Updates
    const recorder = page.getByTestId('recorder-search-hotkey')
    await recorder.click()
    await expect(recorder).toContainText('Press keys')
    await page.keyboard.press('Meta+Shift+KeyK')
    await expect(recorder).toHaveText('⌘ ⇧ K')
    await expect(page.getByTestId('cc-single-key-chord-status')).toContainText('Chord-safe hook active')
    await page.getByTestId('cc-single-key-left_option').click()
    await page.getByTestId('prefs-toggle-direct-handoff').check()
    await expect(page.getByText('Ready', { exact: true })).toBeVisible()
    await page.getByTestId('cc-toggle-telemetry').check()
    await expect(page.getByTestId('cc-reflex-stats-panel')).toContainText('12 / 9')
    await page.getByTestId('cc-check-updates').click()
    await expect(page.getByTestId('cc-update-status')).toContainText('v0.5.0 is up to date')
    await page.getByTestId('cc-run-benchmark').click()
    await expect(page.getByTestId('cc-benchmark-report')).toContainText('0.28 ms p50')
    await expect(page.getByTestId('cc-export-benchmark')).toBeVisible()

    // Files & Actions tab: add folder + voice alias CRUD
    await page.getByTestId('cc-tab-files').click()
    await page.getByTestId('prefs-quick-add-downloads').click()
    await expect(page.getByText('/Users/sakar/Downloads')).toBeVisible()
    await page.getByTestId('cc-add-folder').click()
    await expect(page.getByText('/Users/sakar/Projects')).toBeVisible()
    await page.getByTestId('cc-alias-search-input').fill('document')
    await expect(page.getByTestId('cc-alias-pick-0')).toContainText('document_1.pdf')
    await page.getByTestId('cc-alias-pick-0').click()
    await page.getByTestId('cc-alias-phrase-input').fill('my PAN card')
    await page.getByTestId('cc-alias-save-btn').click()
    await expect(page.getByTestId('cc-alias-row')).toContainText('my PAN card')
    await page.getByTestId('cc-alias-edit-btn').click()
    await page.getByTestId('cc-alias-edit-input').fill('Q4 tax id')
    await page.getByTestId('cc-alias-edit-save').click()
    await expect(page.getByTestId('cc-alias-row')).toContainText('Q4 tax id')

    // Voice & Safety tab: Hands-free Beta calibration guard, disclosure, Guardrail & Confirm Preview
    await page.getByTestId('cc-tab-voice').click()
    await expect(page.getByTestId('cc-hands-free-disclosure')).toBeVisible()
    await expect(page.getByTestId('cc-toggle-hands-free')).not.toBeChecked()
    await page.getByTestId('cc-toggle-hands-free').click()
    await expect(page.getByTestId('cc-toggle-hands-free')).not.toBeChecked()
    await page.getByTestId('cc-record-wake-sample').click()
    await page.getByTestId('cc-toggle-hands-free').check()
    await expect(page.getByTestId('cc-toggle-hands-free')).toBeChecked()
    await expect(page.getByTestId('cc-toggle-guardrail')).toBeChecked()
    await page.getByTestId('cc-toggle-confirm-buffer').check()
    await page.getByTestId('cc-blocked-term-input').fill('tax_return')
    await page.getByTestId('cc-blocked-term-add').click()
    await expect(page.getByText('tax_return')).toBeVisible()

    // Advanced & Help -> AI Tools (MCP) + Advanced Engine Toggles
    await page.getByTestId('cc-toggle-advanced-nav').click()
    await page.getByTestId('cc-tab-mcp').click()
    await page.getByTestId('mcp-client-claude').getByRole('button').click()
    await expect(page.getByTestId('mcp-client-claude')).toContainText('Added')
    await expect(page.getByTestId('cc-mcp-folder-scope')).toBeVisible()
    await page.getByTestId('cc-test-mcp').click()
    await expect(page.getByTestId('cc-mcp-test-result')).toContainText('Verified live stdio MCP')
    await expect(page.getByTestId('cc-toggle-advanced-engines')).toBeVisible()
    await page.getByTestId('cc-toggle-advanced-engines').click()
    await expect(page.getByLabel('Image and Scanned Document OCR')).toBeVisible()

    // Advanced & Help -> Report Issue tab: non-tech 1-tap symptom picker & transparent privacy-safe receipt
    await page.getByTestId('cc-tab-feedback').click()
    await expect(page.getByTestId('cc-feedback-section')).toBeVisible()
    await page.getByTestId('feedback-symptom-search_miss').click()
    await page.getByTestId('cc-feedback-note').fill('Could not find Q4 vendor tax receipt')
    await page.getByTestId('cc-toggle-receipt').click()
    await expect(page.getByTestId('cc-diagnostic-preview')).toContainText('indexed files')
    await expect(page.getByTestId('cc-diagnostic-preview')).toContainText('v0.5.0')
    await page.getByTestId('cc-feedback-direct').click()
    await expect(page.getByTestId('cc-feedback-banner')).toContainText('FILO-TEST01')
  })

  test('overlay Phase 4 human-buffer preview, local transform staging, voice aliases, and context ranking', async ({
    page,
  }) => {
    await installFiloBridge(page)
    await page.goto(DESKTOP_URL)

    await page.evaluate(() => {
      ;(
        window as unknown as { __FILO_TEST_STATE__: { emit: (e: string, p: unknown) => void } }
      ).__FILO_TEST_STATE__.emit('overlay:woke', {
        mode: 'search',
        targetApp: 'Slack',
        contextLabel: 'Docs, Decks & Sheets priority',
        isFileDialog: false,
        accessibilityGranted: true,
        directHandoffEnabled: true,
      })
    })
    await expect(page.getByTestId('overlay-context-pill')).toContainText('Slack')

    const input = page.getByTestId('overlay-search-input')
    await input.fill('document')
    await expect(page.getByTestId('overlay-result-row-1')).toBeVisible()

    // Select second row (document_1.pdf) and open Phase 4 Actions / Preview drawer
    await page.keyboard.press('ArrowDown')
    await page.getByTestId('overlay-actions-btn-1').click()
    const drawer = page.getByTestId('overlay-preview-drawer')
    await expect(drawer).toBeVisible()
    await expect(drawer).toContainText('418.0 KB')
    await expect(drawer).toContainText('6 pg')
    await expect(page.getByTestId('overlay-preview-excerpt')).toContainText('Quarter 4 vendor')
    await expect(drawer).toContainText('Original stays read-only')
    await expect(drawer).toContainText('Ready for Slack')

    // Pin a voice alias
    await page.getByTestId('overlay-alias-input').fill('Q4 deck')
    await page.getByTestId('overlay-alias-save').click()
    await expect(page.getByTestId('overlay-alias-notice')).toContainText('Q4 deck')

    // Split PDF range & stage renamed read-only copy cleanly
    await page.getByTestId('overlay-split-range-input').fill('1-2')
    await page.getByTestId('overlay-split-range-btn').click()
    await expect(page.getByTestId('overlay-transform-output')).toContainText('document_1_pages_1-2.pdf')

    await page.getByTestId('overlay-rename-copy-input').fill('Clean_Vendor_Deck.pdf')
    await page.getByTestId('overlay-rename-copy-btn').click()
    await expect(page.getByTestId('overlay-transform-output')).toContainText('Clean_Vendor_Deck.pdf')

    // Execute local PDF -> Word (.docx) transform via ⌘K palette filter & stage output cleanly
    await page.getByTestId('overlay-action-filter').fill('word')
    await page.getByTestId('overlay-action-filter').press('Enter')
    await expect(page.getByTestId('overlay-transform-output')).toContainText(
      'document_1_17977000.docx',
    )
    await page.getByTestId('overlay-confirm-staged-btn').click()

    // Copy extracted text directly without staging a temp file
    await page.getByTestId('overlay-copy-full-text').click()
    await expect(page.getByTestId('overlay-handoff-notice')).toContainText('1,420 chars')

    // Navigating via ArrowUp/ArrowDown syncs open preview drawer cleanly with selected row
    await input.press('ArrowUp')
    await expect(drawer).toContainText('design_fundamentals.md')
    await input.press('ArrowDown')
    await expect(drawer).toContainText('document_1.pdf')

    // Slash command & 1-click Run & Copy triggers Transform + Copy/Inject seamlessly
    await input.fill('document /txt')
    await expect(page.getByTestId('overlay-detected-action-banner')).toContainText('Extract -> Text (.txt)')
    await expect(page.getByTestId('overlay-run-and-copy-detected')).toBeVisible()

    // PDF-only slash command skips row 0 (.md) and targets compatible PDF row 1 cleanly
    await input.fill('document /split 1-2')
    await expect(page.getByTestId('overlay-detected-action-banner')).toContainText('on document_1.pdf')

    // Compound NL command triggers Detected Action 1-click Run & Stage banner
    await input.fill('find document convert to docx')
    await expect(page.getByTestId('overlay-detected-action-banner')).toContainText('Convert -> Word (.docx)')
    await expect(page.getByTestId('overlay-detected-action-banner')).toContainText('on design_fundamentals.md')
    await page.getByTestId('overlay-run-detected-action').click()
    await expect(page.getByTestId('overlay-selection-bar')).toContainText('document_1_cmd.docx')
    await expect(page.getByTestId('overlay-handoff-notice')).toContainText('ready to copy or drop')

    // Pressing Escape inside search input closes open Actions drawer cleanly without closing overlay
    await input.press('Escape')
    await expect(drawer).toHaveCount(0)
    await expect(page.getByTestId('overlay-search-input')).toBeVisible()

    // Clear staged & stage 2 PDFs -> Merge PDFs, Batch Rename Prefix (via Enter) + Zip (.zip)
    await page.getByTestId('overlay-clear-staged').click()
    await expect(page.getByTestId('overlay-selection-bar')).not.toContainText('document_1_cmd.docx')
    await page.getByTestId('overlay-select-toggle-1').click()
    await page.getByTestId('overlay-select-toggle-2').click()
    await expect(page.getByTestId('overlay-batch-merge-pdf')).toBeVisible()
    await page.getByTestId('overlay-batch-rename-input').fill('VendorQ4')
    await page.getByTestId('overlay-batch-rename-input').press('Enter')
    await expect(page.getByTestId('overlay-handoff-notice')).toContainText('Batch Renamed Copies')
    await page.getByTestId('overlay-batch-zip').click()
    await expect(page.getByTestId('overlay-handoff-notice')).toContainText('ZIP Archive')

    // Blocked Vault Guardrail search explains exclusion cleanly without leaking filenames
    await input.fill('aws_credentials')
    await expect(page.getByTestId('overlay-guardrail-notice')).toContainText(
      'Protected by Vault Guardrail (1 credential/private match hidden)',
    )

    const handoffStagedCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
        }
      ).__FILO_TEST_STATE__.calls.find(
        (c) =>
          (c.cmd === 'handoff_files' || c.cmd === 'copy_files_to_clipboard') &&
          Array.isArray(c.args?.fileIds) &&
          c.args.fileIds[0] === 'staged:/tmp/filo-cache/transforms/document_1_17977000.docx',
      ),
    )
    expect(handoffStagedCall?.args?.fileIds).toEqual([
      'staged:/tmp/filo-cache/transforms/document_1_17977000.docx',
    ])
  })

  test('moat loop: Just-Landed shelf, Alt+1 transform, IDE @filepath, 4-step rehearsal & settings impact', async ({
    page,
  }) => {
    await installFiloBridge(page)

    // 1) Overlay empty-state Just-Landed shelf + IDE @filepath copy on plain Enter
    await page.goto(`${DESKTOP_URL}/`)
    await page.evaluate(() => {
      const bridge = (
        window as unknown as {
          __FILO_TEST_STATE__: { emit: (ev: string, payload: unknown) => void }
        }
      ).__FILO_TEST_STATE__
      bridge.emit('overlay:woke', {
        mode: 'search',
        targetApp: 'Cursor',
        contextLabel: 'Developer IDE',
        isFileDialog: false,
        accessibilityGranted: true,
        directHandoffEnabled: true,
      })
    })
    await expect(page.getByTestId('overlay-just-landed-shelf')).toBeVisible()
    await expect(page.getByText('Screenshot_2026_12_24.png')).toBeVisible()
    await expect(page.getByTestId('overlay-quick-actions-label')).toContainText('Resize 1280px')
    await expect(page.getByTestId('overlay-result-row-0').locator('img')).toBeVisible()
    await expect(page.getByTestId('overlay-context-pill')).toContainText('Cursor · ↵ @path')

    await page.getByTestId('overlay-search-input').press('Enter')
    const ideCopyCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
        }
      ).__FILO_TEST_STATE__.calls.find((c) => c.cmd === 'copy_ide_at_path'),
    )
    expect(ideCopyCall?.args?.fileId).toBe('landed-1')

    // 1b) Alt+1 quick hotkey transform on highlighted shelf file without leaking '¡' into search box
    await page.keyboard.press('Alt+1')
    await expect(page.getByTestId('overlay-search-input')).toHaveValue('')
    const quickTransformCall = await page.evaluate(() =>
      (
        window as unknown as {
          __FILO_TEST_STATE__: { calls: Array<{ cmd: string; args?: Record<string, unknown> }> }
        }
      ).__FILO_TEST_STATE__.calls.find((c) => c.cmd === 'run_quick_hotkey_transform'),
    )
    expect(quickTransformCall?.args).toEqual({ fileId: 'landed-1', preset: '1' })

    // 2) Onboarding 4-step live rehearsal + real external hotkey rep event
    await page.goto(`${DESKTOP_URL}/?view=onboarding#onboarding`)
    await page.getByTestId('onboarding-next').click()
    await page.getByTestId('onboarding-next').click()
    await page.getByTestId('onboarding-next').click()
    await expect(page.getByTestId('onboarding-3rep-rehearsal')).toBeVisible()
    await page.evaluate(() => {
      const bridge = (
        window as unknown as {
          __FILO_TEST_STATE__: { emit: (ev: string, payload: unknown) => void }
        }
      ).__FILO_TEST_STATE__
      bridge.emit('onboarding:live-rep', { kind: 'wake', mode: 'search' })
    })
    await expect(page.getByTestId('onboarding-live-wake-badge')).toContainText('Real hotkey verified')
    await page.getByTestId('onboarding-rep1-grab').click()
    await page.getByTestId('onboarding-rep3-pin').click()
    await expect(page.getByText('2/3 complete')).toBeVisible()

    // 3) Settings overview impact & single-key trigger, voice swaps & team alias pack export
    await page.goto(`${DESKTOP_URL}/?view=prefs#preferences`)
    await expect(page.getByTestId('cc-impact-summary')).toContainText('92%')
    await expect(page.getByTestId('cc-single-key-chord-status')).toContainText('Chord-safe hook active')
    await page.getByTestId('cc-single-key-left_option').click()
    await expect(page.getByTestId('cc-single-key-left_option')).toHaveClass(/bg-\[#1D4ED8\]/)

    await page.getByTestId('cc-tab-voice').click()
    await expect(page.getByTestId('cc-voice-corrections-card')).toContainText('exl')
    await expect(page.getByTestId('cc-voice-corrections-card')).toContainText('excel')
    await page.getByTestId('cc-remove-vc-exl').click()
    await expect(page.getByTestId('cc-voice-corrections-card')).toContainText('No learned voice swaps yet')

    await page.getByTestId('cc-tab-files').click()
    await expect(page.getByText('vendor contract')).toBeVisible()
    await page.getByTestId('cc-export-team-pack').click()
    await expect(page.getByTestId('cc-team-pack-notice')).toContainText('.filo-aliases.json')
  })
})
