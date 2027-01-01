import { expect, test, type Page } from '@playwright/test'
import { createDemoState, demoConnections } from '../../src/lib/demo.ts'

declare global { interface Window { __SETTINGS_TEST__?: { failConnections: boolean } } }

async function desktop(page: Page, failConnections = false): Promise<void> {
  await page.addInitScript(({ state, connections, failConnections }) => {
    window.__SETTINGS_TEST__ = { failConnections }
    window.__TAURI__ = {
      core: { async invoke(command, args) {
        if (command === 'get_state') return state
        if (command === 'get_popover_placement') return { revision: 0, arrowX: null }
        if (command === 'get_update_status') return { revision: 0, state: { kind: 'idle' } }
        if (command === 'agent_connections') {
          if (window.__SETTINGS_TEST__?.failConnections) throw new Error('Wick couldn’t read the agent settings.')
          return connections
        }
        if (command === 'save_settings') {
          const settings = (args as { settings: { shortcut: string | null } }).settings
          if (settings.shortcut === 'Super+Space') throw 'That shortcut is taken by macOS or another app. Try another.'
          return { ...state, settings, revision: 1 }
        }
        return undefined
      } },
      event: { async listen() { return () => {} } },
    }
  }, { state: createDemoState(null), connections: demoConnections(null), failConnections })
}

test('settings open from the footer and close with Back or Escape', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Open settings' }).click()
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible()
  await expect(page.getByText('Saves automatically')).toBeVisible()
  await page.keyboard.press('Escape')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
  await page.keyboard.press('ControlOrMeta+,')
  await page.getByRole('button', { name: 'Back to overview' }).click()
  await expect(page.getByRole('button', { name: 'Start', exact: true })).toBeVisible()
})

test('Start uses the chosen start duration', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  await page.getByRole('combobox', { name: 'Start keeps awake' }).click()
  await page.getByRole('option', { name: '1 hour' }).click()
  await expect(page.getByRole('combobox', { name: 'Start keeps awake' })).toHaveText(/1 hour/)
  await page.getByRole('button', { name: 'Back to overview' }).click()
  await page.getByRole('button', { name: 'Start', exact: true }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 00m left')
})

test('theme follows the choice', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings&theme=light')
  await page.getByRole('button', { name: 'Dark' }).click()
  await expect(page.locator('html')).toHaveAttribute('data-theme', 'dark')
  await expect(page.getByRole('button', { name: 'Dark' })).toHaveAttribute('aria-pressed', 'true')
})

test('damaged settings explain and reset with a backup', async ({ page }) => {
  await page.goto('/?demo=1&state=recovery')
  await expect(page.getByRole('alert')).toContainText('Settings could not be read.')
  await page.getByRole('button', { name: 'Review in Settings' }).click()
  await expect(page.getByText('Not saving')).toBeVisible()
  await page.getByRole('button', { name: 'Back up and reset' }).click()
  await expect(page.getByText('Settings reset. The old file was kept as a backup.')).toBeVisible()
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(page.getByText('Saves automatically')).toBeVisible()
})

test('recovered fields are listed once', async ({ page }) => {
  await page.goto('/?demo=1&state=recovered&page=settings')
  await expect(page.getByText('Theme was reset to its default.')).toBeVisible()
})

for (const theme of ['light', 'dark'] as const) {
  for (const state of ['off', 'recovery']) {
    test(`screenshot settings ${state} ${theme}`, async ({ page }, testInfo) => {
      await page.goto(`/?demo=1&state=${state}&theme=${theme}&page=settings`)
      await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible()
      await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`settings-${state}-${theme}.png`) })
    })
  }
}

test('records, rejects and removes a shortcut', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  const field = page.getByRole('button', { name: 'Shortcut', exact: true })
  await field.click()
  await expect(field).toHaveText('Type shortcut…')
  await page.keyboard.press('Shift+KeyA')
  await expect(page.getByRole('alert')).toHaveText('Include Command, Control or Option.')
  await page.keyboard.press('Alt+Meta+KeyW')
  await expect(field).toHaveText('⌥⌘W')
  await page.getByRole('button', { name: 'Remove shortcut' }).click()
  await expect(field).toHaveText('Record shortcut')
})

test('leaving the recorder clears its error', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  const field = page.getByRole('button', { name: 'Shortcut', exact: true })
  await field.click()
  await expect(page.getByText('Esc cancels, ⌫ removes.')).toBeVisible()
  await page.keyboard.press('Shift+KeyA')
  await expect(page.getByRole('alert')).toHaveText('Include Command, Control or Option.')
  await expect(field).toHaveAttribute('aria-invalid', 'true')
  await page.keyboard.press('Escape')
  await expect(page.getByRole('alert')).toHaveCount(0)
  await expect(field).toHaveText('Record shortcut')
  await expect(field).toBeFocused()
  await expect(page.getByRole('heading', { name: 'Settings' })).toBeVisible()
})

test('a shortcut the system refuses is marked on the field', async ({ page }) => {
  await desktop(page)
  await page.goto('/')
  await page.getByRole('button', { name: 'Open settings' }).click()
  const field = page.getByRole('button', { name: 'Shortcut', exact: true })
  await field.click()
  await page.keyboard.press('Meta+Space')
  await expect(page.getByRole('alert')).toContainText('That shortcut is taken by macOS or another app. Try another.')
  await expect(field).toHaveAttribute('aria-invalid', 'true')
  await expect(field).toHaveText('Record shortcut')
  await expect(page.locator('#shortcut-error')).toHaveText(/^Couldn’t set .+\. Try another\.$/)
  await field.click()
  await page.keyboard.press('Alt+Meta+KeyW')
  await expect(page.locator('#shortcut-error')).toHaveCount(0)
  await expect(field).not.toHaveAttribute('aria-invalid')
  await expect(field.locator('.kbd').last()).toHaveText('W')
})

test('agent connections that fail to load can be tried again', async ({ page }) => {
  await desktop(page, true)
  await page.goto('/')
  await page.getByRole('button', { name: 'Open settings' }).click()
  const agents = page.getByRole('region', { name: 'Agents' })
  await expect(agents.getByRole('alert')).toContainText('Wick couldn’t read the agent settings.')
  await page.evaluate(() => { window.__SETTINGS_TEST__!.failConnections = false })
  await agents.getByRole('button', { name: 'Try again' }).click()
  await expect(agents.getByRole('list', { name: 'Agent connections' }).getByRole('listitem')).toHaveCount(2)
})

test('the battery threshold and theme are single choices', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings&theme=light')
  const thresholds = page.getByRole('group', { name: 'Stop below' })
  await expect(thresholds.getByRole('button', { pressed: true })).toHaveText('20%')
  await thresholds.getByRole('button', { name: '30%' }).click()
  await expect(thresholds.getByRole('button', { pressed: true })).toHaveText('30%')
  const themes = page.getByRole('group', { name: 'Theme' })
  await expect(themes.getByRole('button', { pressed: true })).toHaveText('Light')
})

test('settings rows fit a narrow window in every section', async ({ page }) => {
  await page.setViewportSize({ width: 340, height: 720 })
  await page.goto('/?demo=1&state=history&page=settings&platform=linux')
  const field = page.getByRole('button', { name: 'Shortcut', exact: true })
  await field.click()
  await page.keyboard.press('Control+Alt+Shift+KeyW')
  await expect(field).toHaveText('Ctrl+Alt+Shift+W')
  const overflow = await page.locator('.settings-content').evaluate(element => [element, ...element.querySelectorAll('.group, .row')].filter(node => node.scrollWidth > node.clientWidth + 1).length)
  expect(overflow).toBe(0)
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true)
})

test('trigger notifications are off until turned on', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  const toggle = page.getByRole('switch', { name: 'When a trigger or agent ends' })
  await expect(toggle).not.toBeChecked()
  await toggle.click()
  await expect(toggle).toBeChecked()
})

test('launch at login toggles', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  const toggle = page.getByRole('switch', { name: 'Launch at login' })
  await expect(toggle).not.toBeChecked()
  await toggle.click()
  await expect(toggle).toBeChecked()
})

test('session notifications can be turned off', async ({ page }) => {
  await page.goto('/?demo=1&state=off&page=settings')
  const toggle = page.getByRole('switch', { name: 'When a session ends' })
  await expect(toggle).toBeChecked()
  await toggle.click()
  await expect(toggle).not.toBeChecked()
})

test('time left in the menu bar is off until turned on', async ({ page }) => {
  await page.goto('/?demo=1&state=timed&page=settings')
  const toggle = page.getByRole('switch', { name: 'Show time left in the menu bar' })
  await expect(toggle).not.toBeChecked()
  await toggle.click()
  await expect(toggle).toBeChecked()
})
