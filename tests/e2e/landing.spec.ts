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
    await expect(
      page.getByText('A faster way to search and drop files straight into your workflow.'),
    ).toBeVisible()
    await expect(page.getByText(/Right-click Filo in Applications/i)).toHaveCount(0)

    // Simple primary Download CTA linking real .dmg
    const downloadBtn = page.getByTestId('landing-download-btn')
    await expect(downloadBtn).toBeVisible()
    await expect(downloadBtn).toHaveText(/Download/)
    await expect(downloadBtn).toHaveAttribute('href', '/downloads/Filo_0.2.0_aarch64.dmg')

    const dmgResp = await request.head(`${BASE}/downloads/Filo_0.2.0_aarch64.dmg`)
    expect(dmgResp.status()).toBe(200)
    const dmgSize = Number(dmgResp.headers()['content-length'] ?? 0)
    expect(dmgSize).toBeGreaterThan(1_000_000)

    // Header platform dropdown: macOS downloads .dmg, Windows & Linux are Coming soon & never link .dmg
    await page.getByTestId('header-download-dropdown').click()
    const macOption = page.getByTestId('platform-option-macos')
    await expect(macOption).toHaveAttribute('href', '/downloads/Filo_0.2.0_aarch64.dmg')
    const winOption = page.getByTestId('platform-option-windows')
    await expect(winOption).toBeDisabled()
    await expect(winOption).toContainText('Coming soon')
    await expect(winOption).not.toHaveAttribute('href', /dmg/)
    const linuxOption = page.getByTestId('platform-option-linux')
    await expect(linuxOption).toBeDisabled()
    await expect(linuxOption).toContainText('Coming soon')
    await expect(linuxOption).not.toHaveAttribute('href', /dmg/)
    await page.keyboard.press('Escape')

    // Showcase videos/tabs
    await expect(page.getByTestId('video-showcase')).toBeVisible()
    await expect(page.getByTestId('macos-dock-bar').first()).toBeVisible()

    const cases = [
      { id: 'gmail', headline: 'Attach any file without leaving your draft.' },
      { id: 'excel', headline: 'Pull one invoice out of a thousand-row sheet.' },
      { id: 'ocr', headline: 'Find photos by the words inside them.' },
      { id: 'mcp', headline: 'Hand your AI the right file from memory.' },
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
    await expect(page.getByTestId('mcp-tool-card-list_recent_files')).toBeVisible()

    // Navigate to Roadmap page & verify interactive flowchart + progress state
    await page.getByTestId('nav-roadmap').click()
    await expect(page.getByTestId('roadmap-page')).toBeVisible()
    await expect(page.getByTestId('roadmap-page')).toContainText('2 of 5 phases shipped')
    await page.getByTestId('roadmap-step-4').click()
    await expect(page.getByTestId('roadmap-phase-detail')).toContainText('Quick In-Place Actions')

    // Navigate to Performance page & verify simplified plain-English table
    await page.getByTestId('nav-performance').click()
    await expect(page.getByTestId('performance-page')).toBeVisible()
    const perfTable = page.getByTestId('performance-metrics-table')
    await expect(perfTable).toBeVisible()
    await expect(perfTable).toContainText('67.2 MB')
    await expect(perfTable).toContainText('97.89%')
    await expect(perfTable).toContainText('Why it matters')
    await expect(perfTable).not.toContainText('Why we track it')

    expect(errors).toEqual([])
  })
})
