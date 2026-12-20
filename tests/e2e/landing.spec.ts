import { expect, test } from '@playwright/test'

const BASE = 'http://localhost:5173'

test.describe('Fi/o Landing Page', () => {
  test('renders simple hero, valid .dmg download, all 4 MacBook showcase workflows, and MCP guide', async ({
    page,
    request,
  }) => {
    const errors: string[] = []
    page.on('pageerror', (err) => errors.push(err.message))
    page.on('console', (msg) => {
      if (msg.type() === 'error') errors.push(msg.text())
    })

    await page.goto(BASE)

    await expect(page.getByRole('heading', { level: 1 })).toContainText('Press a key')

    const downloadBtn = page.getByTestId('landing-download-btn')
    await expect(downloadBtn).toBeVisible()
    await expect(downloadBtn).toHaveAttribute('href', '/downloads/Filo_0.2.0_aarch64.dmg')

    const dmgResp = await request.head(`${BASE}/downloads/Filo_0.2.0_aarch64.dmg`)
    expect(dmgResp.status()).toBe(200)
    const dmgSize = Number(dmgResp.headers()['content-length'] ?? 0)
    expect(dmgSize).toBeGreaterThan(1_000_000)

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

    const mcpSection = page.getByTestId('landing-mcp-section')
    await expect(mcpSection).toBeVisible()
    await expect(mcpSection).toContainText('Claude Code')
    await expect(mcpSection).toContainText('Antigravity')

    expect(errors).toEqual([])
  })
})
