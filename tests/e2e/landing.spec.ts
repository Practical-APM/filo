import { expect, test } from '@playwright/test'

const BASE = 'http://localhost:5173'

test.describe('Fi/o Landing Page', () => {
  test('renders updated hero, platform download selector, showcase, MCP section, Roadmap, and Performance pages', async ({
    page,
    request,
  }) => {
    const errors: string[] = []
    page.on('pageerror', (err) => errors.push(err.message))
    page.on('console', (msg) => {
      if (msg.type() === 'error') errors.push(msg.text())
    })

    await page.goto(BASE)

    // Updated hero & follow-up copy; preview launch warning removed
    const h1 = page.getByRole('heading', { level: 1 })
    await expect(h1).toContainText('Looking for a file?')
    await expect(h1).toContainText('Just ask Filo.')
    await expect(page.getByText('Speak or type to find any file.')).toBeVisible()
    await expect(page.getByText(/Right-click Filo in Applications/i)).toHaveCount(0)
    await expect(page.getByText(/\$12\/mo|₹320\/mo|FILO-PRO/i)).toHaveCount(0)

    // Simple primary Download CTA adapts to visitor OS cleanly and links real v0.5.0 artifacts
    const downloadBtn = page.getByTestId('landing-download-btn')
    await expect(downloadBtn).toBeVisible()
    await expect(downloadBtn).toHaveText(/Download/)
    const visitorSig = await page.evaluate(
      () => `${navigator.platform ?? ''} ${navigator.userAgent ?? ''}`.toLowerCase(),
    )
    const expectedPrimaryHref = visitorSig.includes('win')
      ? 'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_x64-setup.exe'
      : visitorSig.includes('linux') && !visitorSig.includes('android')
        ? 'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_amd64.AppImage'
        : '/downloads/Filo_0.5.0_aarch64.dmg'
    await expect(downloadBtn).toHaveAttribute('href', expectedPrimaryHref)

    const dmgResp = await request.head(`${BASE}/downloads/Filo_0.5.0_aarch64.dmg`)
    expect(dmgResp.status()).toBe(200)
    const dmgSize = Number(dmgResp.headers()['content-length'] ?? 0)
    expect(dmgSize).toBeGreaterThan(1_000_000)

    // Header platform dropdown: macOS .dmg, Windows .exe, Linux .AppImage (v0.5.0)
    await page.getByTestId('header-download-dropdown').click()
    const macOption = page.getByTestId('platform-option-macos')
    await expect(macOption).toHaveAttribute('href', '/downloads/Filo_0.5.0_aarch64.dmg')
    const winOption = page.getByTestId('platform-option-windows')
    await expect(winOption).toHaveAttribute(
      'href',
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_x64-setup.exe',
    )
    const linuxOption = page.getByTestId('platform-option-linux')
    await expect(linuxOption).toHaveAttribute(
      'href',
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_amd64.AppImage',
    )
    const extResp = await request.head(`${BASE}/downloads/Filo_Chrome_Edge_Extension_v0.5.0.zip`)
    expect(extResp.status()).toBe(200)
    const sdkResp = await request.head(`${BASE}/downloads/Filo_MCP_SDK_Bundle_v0.5.0.zip`)
    expect(sdkResp.status()).toBe(200)
    await page.keyboard.press('Escape')

    // Showcase videos/tabs
    await expect(page.getByTestId('video-showcase')).toBeVisible()
    await expect(page.getByTestId('macos-dock-bar').first()).toBeVisible()

    const cases = [
      { id: 'gmail', headline: 'Hold one key, speak normally, and drop the file straight in.' },
      { id: 'excel', headline: 'Copy one spreadsheet row without opening Excel.' },
      { id: 'ocr', headline: 'Remove image backgrounds, combine receipts, and search inside scans.' },
      { id: 'dialog', headline: 'Change your mind mid-sentence and skip folder hunting.' },
      { id: 'mcp', headline: 'Let AI assistants read only the folders you pick.' },
    ]
    for (const item of cases) {
      await page.getByTestId(`video-tab-${item.id}`).click()
      const chapter = page.getByTestId(`story-chapter-${item.id}`).first()
      await expect(chapter).toBeVisible()
      await expect(chapter).toContainText(item.headline)
    }

    // Local MCP lives on its own dedicated /mcp route rather than crowding the main landing page
    await expect(page.getByTestId('landing-mcp-section')).toHaveCount(0)
    await page.getByTestId('nav-mcp').click()
    await expect(page.getByTestId('mcp-page')).toBeVisible()
    const mcpSection = page.getByTestId('landing-mcp-section')
    await expect(mcpSection).toBeVisible()
    await page.getByTestId('mcp-tab-claude_code').click()
    await expect(mcpSection).toContainText('claude mcp add filo')
    await page.getByTestId('mcp-tab-antigravity').click()
    await expect(mcpSection).toContainText('mcp_config.json')
    await expect(page.getByTestId('mcp-tool-card-search_local_files')).toBeVisible()
    await expect(page.getByTestId('mcp-tool-card-read_file_excerpt')).toBeVisible()
    await expect(page.getByTestId('mcp-tool-card-read_spreadsheet_rows')).toBeVisible()
    await expect(page.getByTestId('mcp-tool-card-get_document_outline')).toBeVisible()
    await expect(page.getByTestId('mcp-tool-card-read_files_batch')).toBeVisible()
    await expect(page.getByTestId('mcp-tool-card-list_recent_files')).toBeVisible()
    await page.getByTestId('mcp-fw-tab-python').click()
    await expect(page.getByTestId('mcp-page')).toContainText('from filo_mcp import FiloMcpClient')

    // Navigate to Help page: no top pill, no removed troubleshooting cards, platform tabs & downloads present
    await page.getByTestId('nav-help').click()
    await expect(page.getByTestId('help-page')).toBeVisible()
    await expect(page.getByText('Why “No results found” appears cleanly')).toHaveCount(0)
    await expect(page.getByText('Strict Read-Only Promise')).toHaveCount(0)
    await expect(page.getByText('Platform Setup & Everyday Onboarding Guide')).toHaveCount(0)
    await page.getByTestId('help-tab-windows').click()
    await expect(page.getByTestId('help-download-windows')).toHaveAttribute(
      'href',
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_x64-setup.exe',
    )
    await page.getByTestId('help-tab-linux').click()
    await expect(page.getByTestId('help-download-linux')).toHaveAttribute(
      'href',
      'https://github.com/Practical-APM/filo/releases/download/v0.5.0/Filo_0.5.0_amd64.AppImage',
    )
    await expect(page.getByTestId('help-tab-extension')).toBeVisible()
    await page.getByTestId('help-tab-macos').click()
    await expect(page.getByTestId('help-page')).toContainText('⌘ K · /pdf')
    await expect(page.getByTestId('help-page')).toContainText('⌘ ⇧ ↵')
    await page.getByTestId('help-tab-extension').click()
    await expect(page.getByTestId('help-download-extension')).toBeVisible()

    // Navigate to Roadmap page & verify interactive flowchart + progress state (plain English copy)
    await page.getByTestId('nav-roadmap').click()
    await expect(page.getByTestId('roadmap-page')).toBeVisible()
    await expect(page.getByTestId('roadmap-page')).toContainText('4 of 5 phases shipped')
    await expect(page.getByTestId('roadmap-page')).not.toContainText('AXUIElement')
    await page.getByTestId('roadmap-step-4').click()
    await expect(page.getByTestId('roadmap-phase-detail')).toContainText(
      'Quick In-Place Actions & Safe Context',
    )

    // Navigate to Performance page & verify versioned + platform logs and open test suite
    await page.getByTestId('nav-performance').click()
    await expect(page.getByTestId('performance-page')).toBeVisible()
    const perfTable = page.getByTestId('performance-metrics-table')
    await expect(perfTable).toBeVisible()
    await expect(page.getByTestId('perf-version-v0.5.0')).toBeVisible()
    await expect(perfTable).toContainText('0.34 ms p50')
    await expect(perfTable).toContainText('220.8 ms warm')
    await page.getByTestId('perf-version-v0.4.4').click()
    await expect(perfTable).toContainText('1.77 MB extra')
    await expect(perfTable).toContainText('0.33 ms')
    await expect(page.getByTestId('perf-version-v0.4.3')).toBeVisible()
    await page.getByTestId('perf-version-v0.4.3').click()
    await expect(perfTable).toContainText('1.84 MB extra')
    await expect(perfTable).toContainText('0.32 ms')
    await expect(page.getByTestId('perf-version-v0.4.1')).toBeVisible()
    await page.getByTestId('perf-version-v0.4.1').click()
    await expect(perfTable).toContainText('98.95% words')
    await expect(perfTable).toContainText('0.33 ms')
    await expect(page.getByTestId('perf-compare-section')).toBeVisible()
    await page.getByTestId('perf-compare-from').selectOption('v0.3.6')
    await page.getByTestId('perf-compare-to').selectOption('v0.4.1')
    await expect(page.getByTestId('perf-compare-card-voice-acc')).toContainText('+1.06% accuracy')
    await expect(page.getByTestId('perf-compare-card-peak-ram')).toContainText('40.5 MB lighter')
    await page.getByTestId('perf-compare-from').selectOption('v0.4')
    await expect(page.getByTestId('perf-compare-section')).toContainText('55 ms faster')
    await page.getByTestId('perf-version-v0.4').click()
    await expect(perfTable).toContainText('0.32 ms')
    await expect(perfTable).toContainText('0.29 ms Docs→PDF')
    await expect(perfTable).toContainText('10.17 ms WebP')
    await expect(perfTable).toContainText('49.96 ms receipts→PDF')
    await page.getByTestId('perf-version-v0.3.6').click()
    await expect(perfTable).toContainText('0.31 ms')
    await expect(perfTable).toContainText('0.27 ms')
    await expect(perfTable).toContainText('67.2 MB')
    await expect(perfTable).toContainText('97.89%')
    await expect(perfTable).toContainText('Why it matters')
    await expect(perfTable).not.toContainText('Why we track it')
    await page.getByTestId('perf-platform-windows').click()
    await expect(perfTable).toContainText('Pending')
    await expect(page.getByTestId('perf-download-suite-btn')).toBeVisible()
    const suiteResp = await request.head(`${BASE}/downloads/Filo_Public_Benchmark_Suite_v0.5.0.zip`)
    expect(suiteResp.status()).toBe(200)

    // Test uploading JSON & CSV rig benchmark reports directly on Performance page
    const sampleJson = JSON.stringify({
      schemaVersion: '1.0',
      platform: 'windows',
      os: 'Windows 11 (AMD64)',
      cpu: 'AMD Ryzen 7 7840U',
      ramGb: 32,
      timestampUtc: '2026-12-22T03:00:00Z',
      metrics: [
        {
          area: 'Keyword & spreadsheet search (60k cells)',
          measured: '0.38 ms p50 · 0.61 ms p95',
          target: 'Under 2 ms',
          status: 'Measured',
        },
        {
          area: 'Local MCP 7-tool & scope enforcement',
          measured: '0.45 ms p50 · 0.72 ms p95',
          target: 'Under 3 ms',
          status: 'Measured',
        },
      ],
    })
    await page.getByTestId('perf-upload-input').setInputFiles({
      name: 'filo-rig-benchmark.json',
      mimeType: 'application/json',
      buffer: Buffer.from(sampleJson),
    })
    const uploadedCard = page.getByTestId('perf-uploaded-report')
    await expect(uploadedCard).toBeVisible()
    await expect(uploadedCard).toContainText('AMD Ryzen 7 7840U')
    await expect(uploadedCard).toContainText('0.38 ms p50')

    const sampleCsv = [
      'Platform,OS,CPU,RAM_GB,Timestamp_UTC,Area,Measured,Target,Status',
      'linux,"Ubuntu 24.04 (x86_64)","Intel Core Ultra 7",32,2026-12-22T03:05:00Z,"Fuzzy Typo Recall","2.9 ms p50 · 100% recall","Under 6 ms",Measured',
    ].join('\n')
    await page.getByTestId('perf-upload-input').setInputFiles({
      name: 'filo-rig-benchmark.csv',
      mimeType: 'text/csv',
      buffer: Buffer.from(sampleCsv),
    })
    await expect(uploadedCard).toContainText('Ubuntu 24.04')
    await expect(uploadedCard).toContainText('Intel Core Ultra 7')
    await expect(uploadedCard).toContainText('2.9 ms p50')
    await page.getByTestId('perf-clear-uploaded-btn').click()
    await expect(uploadedCard).toHaveCount(0)

    // Navigate to Release Notes page & verify plain-English PM entries + live interactive prototypes
    await page.getByTestId('nav-releases').click()
    await expect(page.getByTestId('releases-page')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.5.0')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.5.0')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.4.4')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.4.4')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.4.3')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.4.3')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.4.1')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.4.1')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.4.0')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.3.6')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.3.2')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.3.1')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.3.0')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.1.0')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.4.0')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.3.6')).toBeVisible()
    await expect(page.getByTestId('release-demo-v0.3.2')).toBeVisible()
    await expect(page.getByTestId('releases-page')).not.toContainText('/admin')
    await expect(page.getByTestId('releases-page')).not.toContainText('internal metrics')
    await page.getByTestId('release-filter-v0.2.0').click()
    await expect(page.getByTestId('release-card-v0.2.0')).toBeVisible()
    await expect(page.getByTestId('release-card-v0.3.2')).toHaveCount(0)

    // Hidden /admin must never appear anywhere on landing header/footer links
    await expect(page.locator('a[href*="admin"], button:has-text("Admin")')).toHaveCount(0)

    // Non-tech Quick Feedback Modal submits directly to /api/feedback
    await page.getByTestId('footer-report-feedback').click()
    await expect(page.getByTestId('feedback-modal')).toBeVisible()
    await page.getByTestId('web-symptom-voice').click()
    await page.getByTestId('web-feedback-note').fill('Voice stopped early in quiet room')
    await page.getByTestId('web-feedback-submit').click()
    await expect(page.getByTestId('web-feedback-status')).toContainText('FILO-')
    await page.getByTestId('feedback-modal-close').click()
    await expect(page.getByTestId('feedback-modal')).toHaveCount(0)

    expect(errors).toEqual([])
  })

  test('internal /admin requires login, tracks telemetry & complaints, and blocks prohibited PII fields', async ({
    page,
    request,
  }) => {
    const uniqueNote = `Automated E2E check note ${Date.now()}`

    // Compliance shield must strictly reject disallowed PII/content & malformed JSON
    const badTelemetry = await request.post(`${BASE}/api/telemetry`, {
      data: {
        installId: 'rot-test-compliance',
        appVersion: '0.3.2',
        os: 'macos',
        events: [{ kind: 'search_session', filename: 'secret_payroll.xlsx' }],
      },
    })
    expect(badTelemetry.status()).toBe(400)

    const malformedTelemetry = await request.post(`${BASE}/api/telemetry`, {
      headers: { 'Content-Type': 'application/json' },
      data: '{bad-json',
    })
    expect(malformedTelemetry.status()).toBe(400)

    const emptyBench = await request.post(`${BASE}/api/benchmarks`, {
      data: { platform: 'macos', metrics: [] },
    })
    expect(emptyBench.status()).toBe(400)

    // Safe telemetry ping succeeds cleanly
    const goodTelemetry = await request.post(`${BASE}/api/telemetry`, {
      data: {
        installId: 'rot-test-e2e01',
        appVersion: '0.3.2',
        os: 'macos',
        osMajor: '15',
        arch: 'aarch64',
        events: [
          {
            kind: 'search_session',
            trigger: 'hotkey_search',
            micKind: 'builtin',
            noiseMode: 'auto',
            wakeBucket: 'lt_15ms',
            searchBucket: 'lt_2ms',
            durationBucket: 'lt_1s',
            resultBucket: '2_3',
            selectedRank: 1,
            exitAction: 'auto_paste',
            stagedCount: 1,
          },
        ],
      },
    })
    expect(goodTelemetry.status()).toBe(200)

    // Submit complaint via /api/feedback
    const fbResp = await request.post(`${BASE}/api/feedback`, {
      data: {
        source: 'desktop_app',
        symptomId: 'search_miss',
        categoryLabel: "Couldn't find a file I know exists",
        note: uniqueNote,
        platform: 'macos',
        appVersion: '0.5.0',
        page: 'Settings',
        safeDiagnostics: { indexedFiles: 412, voiceEngine: 'offline_neural' },
      },
    })
    expect(fbResp.status()).toBe(200)

    // Direct navigation to /admin shows Login screen (never on public nav)
    await page.goto(`${BASE}/admin`)
    await expect(page.getByTestId('admin-login-page')).toBeVisible()
    await page.getByTestId('admin-login-email').fill('duskiflake@gmail.com')
    await page.getByTestId('admin-login-password').fill('filo-dev-admin')
    await page.getByTestId('admin-login-submit').click()

    await expect(page.getByTestId('admin-dashboard-page')).toBeVisible()
    await expect(page.getByTestId('admin-complaints-section')).toContainText(uniqueNote)

    // Verify status update & PM note persistence + Sign Out
    const firstSelect = page.locator('[data-testid^="admin-complaint-status-"]').first()
    await firstSelect.selectOption('resolved')
    await page.reload()
    await expect(page.getByTestId('admin-dashboard-page')).toBeVisible()
    await expect(firstSelect).toHaveValue('resolved')

    await page.getByTestId('admin-logout-btn').click()
    await expect(page.getByTestId('admin-login-page')).toBeVisible()
  })

  test('renders cleanly on mobile devices with zero horizontal overflow and responsive navigation', async ({
    page,
  }) => {
    const errors: string[] = []
    page.on('pageerror', (err) => errors.push(err.message))
    page.on('console', (msg) => {
      if (msg.type() === 'error') errors.push(msg.text())
    })

    await page.setViewportSize({ width: 390, height: 844 })
    await page.goto(BASE)

    const assertNoHorizontalOverflow = async () => {
      const overflow = await page.evaluate(
        () => document.documentElement.scrollWidth - window.innerWidth,
      )
      expect(overflow).toBeLessThanOrEqual(1)
    }

    await assertNoHorizontalOverflow()
    await expect(page.getByTestId('mobile-menu-toggle')).toBeVisible()
    await page.getByTestId('mobile-menu-toggle').click()
    await expect(page.getByTestId('mobile-nav-drawer')).toBeVisible()

    const mobileRoutes = ['releases', 'performance', 'mcp', 'roadmap', 'help'] as const
    for (const route of mobileRoutes) {
      await page.getByTestId(`mobile-nav-${route}`).click()
      await assertNoHorizontalOverflow()
      if (route === 'performance') {
        await expect(page.getByTestId('performance-metrics-cards')).toBeVisible()
      }
      if (route === 'releases') {
        await expect(page.getByTestId('release-demo-v0.3.0')).toBeVisible()
      }
      await page.getByTestId('mobile-menu-toggle').click()
      await expect(page.getByTestId('mobile-nav-drawer')).toBeVisible()
    }

    expect(errors).toEqual([])
  })

  test('retired referrals and licenses endpoints return HTTP 410 cleanly', async ({ request }) => {
    const refRes = await request.post(`${BASE}/api/referrals`, {
      data: {
        referralCode: 'FILO-EARLY26',
        inviteeInstallId: 'pw-install-check',
        grabsProgress: 10,
      },
    })
    expect(refRes.status()).toBe(410)

    const licRes = await request.post(`${BASE}/api/licenses`, {
      data: { licenseKey: 'FILO-PRO-FAKE-9999' },
    })
    expect(licRes.status()).toBe(410)
  })
})
