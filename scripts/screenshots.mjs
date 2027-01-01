// Retakes the README and site screenshots from the demo bridge, then the social image:
// node scripts/screenshots.mjs [preview-url]
// Without a URL it starts its own dev server (WICK_SHOTS_PORT, 1438 by default).
import { chromium } from '@playwright/test'
import { spawn, spawnSync } from 'node:child_process'
import { copyFileSync } from 'node:fs'
import { join } from 'node:path'
import { fileURLToPath } from 'node:url'

const root = fileURLToPath(new URL('..', import.meta.url))
const images = join(root, 'docs', 'images')
const site = join(root, 'site')
const port = Number(process.env.WICK_SHOTS_PORT ?? 1438)
const given = process.argv[2]?.replace(/\/$/, '')
const base = given ?? `http://127.0.0.1:${port}`

const shots = [
  { name: 'popover', query: 'state=activity', to: [images, site] },
  { name: 'others', query: 'state=others', to: [images] },
  { name: 'settings', query: 'state=off&page=settings', to: [images], until: '.agent-settings' },
]

// The native window is 372px wide and casts the shadow itself, so the popover keeps only a hairline
// (as .desktop-stage draws it) and the stage is transparent.
const frame = `
  html, body, .preview-stage { background: transparent !important }
  .popover { background: var(--surface); box-shadow: inset 0 0 0 1px var(--line); backdrop-filter: none; -webkit-backdrop-filter: none }
`

const server = given ? null : spawn('pnpm', ['exec', 'vite', '--host', '127.0.0.1', '--port', String(port), '--strictPort'], { cwd: root, stdio: 'ignore', detached: true })
const stopServer = () => { if (server?.pid) try { process.kill(-server.pid) } catch {} }
process.on('exit', stopServer)
for (let tries = 0; ; tries++) {
  try { if ((await fetch(`${base}/?demo=1`)).ok) break } catch {}
  if (tries > 100) throw new Error(`The preview did not answer at ${base}.`)
  await new Promise(resolve => setTimeout(resolve, 200))
}

const browser = await chromium.launch()
for (const { name, query, to, until } of shots) {
  for (const theme of ['light', 'dark']) {
    const context = await browser.newContext({ viewport: { width: 372, height: 800 }, deviceScaleFactor: 2, colorScheme: theme, reducedMotion: 'reduce', timezoneId: 'UTC', locale: 'en-GB' })
    const page = await context.newPage()
    await page.clock.setFixedTime(new Date('2027-01-01T10:18:00Z'))
    await page.goto(`${base}/?demo=1&${query}&theme=${theme}`)
    await page.addStyleTag({ content: frame })
    await page.evaluate(() => document.fonts.ready)
    const shell = page.locator('.app-shell')
    await shell.locator('.popover').waitFor()
    // Settings scroll, so the shot ends a gutter below a section instead of halfway through a row.
    if (until) await shell.evaluate((shell, until) => {
      const end = document.querySelector(until).getBoundingClientRect().bottom
      const gutter = parseFloat(getComputedStyle(shell).getPropertyValue('--gutter'))
      shell.style.height = `${Math.ceil(end - shell.getBoundingClientRect().top + gutter + parseFloat(getComputedStyle(shell).paddingBottom))}px`
    }, until)
    const [first, ...rest] = to
    const file = join(first, `${name}-${theme}.png`)
    const box = await shell.boundingBox()
    const clip = { x: box.x, y: box.y, width: box.width, height: Math.ceil(box.height) }
    await page.screenshot({ path: file, clip, omitBackground: true })
    for (const folder of rest) copyFileSync(file, join(folder, `${name}-${theme}.png`))
    console.log(`${name}-${theme}.png ${clip.width * 2}×${clip.height * 2}`)
    await context.close()
  }
}
await browser.close()
stopServer()

const og = spawnSync(process.execPath, [join(root, 'scripts', 'og-image.mjs'), join(site, 'index.html'), join(site, 'og.png')], { stdio: 'inherit' })
if (og.status !== 0) throw new Error('The social image did not render.')
copyFileSync(join(site, 'og.png'), join(images, 'social-preview.png'))
console.log('site/og.png and docs/images/social-preview.png 1280×640')
