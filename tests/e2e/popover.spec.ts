import { expect, test } from '@playwright/test'

test('off: one click starts indefinitely, one click stops', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
  await expect(page.getByText('Your Mac sleeps as usual.')).toBeVisible()
  await page.getByRole('button', { name: 'Start', exact: true }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake')
  await expect(page.locator('.hero-copy').getByText('Until you stop it')).toBeVisible()
  await expect(page.getByRole('button', { name: 'Indefinitely' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('a preset starts a timed session in one click', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: '1 hour' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 00m left')
  await expect(page.getByRole('button', { name: '1 hour' })).toHaveAttribute('aria-pressed', 'true')
})

test('timed demo counts down with the end time', async ({ page }) => {
  await page.goto('/?demo=1&state=timed')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText(/^Awake · 4[12]m left$/)
  await expect(page.locator('.hero-copy').getByText(/^Until (\w{3} )?\d/)).toBeVisible()
  await expect(page.getByRole('button', { name: 'Stop' })).toBeVisible()
})

test('until and custom take typed values', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Until…' }).click()
  await page.getByLabel('Until').fill('23:59')
  await page.locator('#duration-editor').getByRole('button', { name: 'Start' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText(/^Awake until /)
  await expect(page.getByRole('button', { name: 'Until…' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Custom…' }).click()
  await page.getByLabel('Hours').fill('0')
  await page.getByLabel('Minutes').fill('0')
  await expect(page.locator('#duration-editor').getByRole('button', { name: 'Start' })).toBeDisabled()
  await page.getByLabel('Minutes').fill('45')
  await page.getByLabel('Minutes').press('Enter')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 45m left')
  await expect(page.getByRole('button', { name: 'Custom…' })).toHaveAttribute('aria-pressed', 'true')
})

test('display switch shows in the status', async ({ page }) => {
  await page.goto('/?demo=1&state=indefinite')
  await page.getByRole('switch', { name: 'Keep display on' }).click()
  await expect(page.getByRole('switch', { name: 'Keep display on' })).toBeChecked()
  await expect(page.getByText('Until you stop it · Display on')).toBeVisible()
})

test('error state explains what failed', async ({ page }) => {
  await page.goto('/?demo=1&state=error')
  await expect(page.getByRole('alert')).toContainText('Could not keep your Mac awake.')
})

test('keyboard reaches every control in order', async ({ page, browserName }) => {
  test.skip(browserName === 'webkit', 'WebKit on macOS tabs only to text fields by default')
  await page.goto('/?demo=1&state=off')
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: 'Start', exact: true })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('button', { name: '15 min' })).toBeFocused()
})

for (const theme of ['light', 'dark'] as const) {
  for (const state of ['off', 'timed', 'until', 'indefinite', 'error']) {
    test(`screenshot ${state} ${theme}`, async ({ page }, testInfo) => {
      await page.goto(`/?demo=1&state=${state}&theme=${theme}`)
      await expect(page.locator('.hero-title')).toBeVisible()
      await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`${state}-${theme}.png`) })
    })
  }
}

test('a locked screen pauses the session', async ({ page }) => {
  await page.goto('/?demo=1&state=locked')
  await expect(page.locator('.hero-copy')).toContainText('Paused while the screen is locked')
  await page.getByRole('button', { name: 'Open settings' }).click()
  await expect(page.getByRole('switch', { name: 'Pause while the screen is locked' })).toBeChecked()
})

test('a timed session can be extended in place', async ({ page }) => {
  await page.goto('/?demo=1&state=timed')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText(/^Awake · 4[12]m left$/)
  await page.getByRole('button', { name: 'Add 15 min' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText(/^Awake · 5[67]m left$/)
  await page.goto('/?demo=1&state=indefinite')
  await expect(page.getByRole('button', { name: 'Add 15 min' })).toHaveCount(0)
})

test('single keys start, extend and stop', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.keyboard.press('2')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 00m left')
  await page.keyboard.press('+')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 15m left')
  await page.keyboard.press('s')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
  await page.getByRole('button', { name: 'Custom…' }).click()
  await page.getByLabel('Hours').fill('2')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('the live region announces changes without the countdown', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  const live = page.locator('[role="status"][aria-live="polite"]')
  await expect(live).toHaveText('Off')
  await page.keyboard.press('2')
  await expect(live).toHaveText(/^Awake until (\w{3} )?\d/)
  await expect(live).not.toContainText('left')
})

test('Escape closes the time editor and keeps the popover open', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Until…' }).click()
  await expect(page.getByLabel('Until')).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.getByLabel('Until')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Until…' })).toBeFocused()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('after Add 15 min no duration button stays selected', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: '1 hour' }).click()
  await expect(page.getByRole('button', { name: '1 hour' })).toHaveAttribute('aria-pressed', 'true')
  await page.getByRole('button', { name: 'Add 15 min' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 15m left')
  await expect(page.locator('.duration-option[aria-pressed="true"]')).toHaveCount(0)
})

test('arrow keys move between the duration cells', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: '15 min' }).focus()
  await page.keyboard.press('ArrowRight')
  await expect(page.getByRole('button', { name: '1 hour' })).toBeFocused()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('button', { name: 'Custom…' })).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(page.getByRole('button', { name: 'Until…' })).toBeFocused()
  await page.keyboard.press('ArrowLeft')
  await expect(page.getByRole('button', { name: 'Until…' })).toBeFocused()
  await page.keyboard.press('ArrowUp')
  await expect(page.getByRole('button', { name: '15 min' })).toBeFocused()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('the custom editor says why a length cannot start, and Cancel closes it', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Custom…' }).click()
  const editor = page.locator('#duration-editor')
  await expect(editor.locator('#custom-error')).toBeHidden()
  await page.getByLabel('Hours').fill('0')
  await page.getByLabel('Minutes').fill('0')
  await expect(editor.locator('#custom-error')).toHaveText('Enter at least 1 minute.')
  await page.getByLabel('Hours').fill('200')
  await expect(editor.locator('#custom-error')).toHaveText('The longest session is 7 days.')
  await expect(editor.getByRole('button', { name: 'Start' })).toBeDisabled()
  await editor.getByRole('button', { name: 'Cancel' }).click()
  await expect(editor).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Custom…' })).toBeFocused()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('the Until editor shows how long that is', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Until…' }).click()
  await page.getByLabel('Until').fill('23:59')
  await expect(page.locator('#until-length')).toHaveText(/^(\d+h \d{2}m|\d+m)$/)
  await page.getByLabel('Until').fill('')
  await expect(page.locator('#until-length')).toHaveText('')
  await expect(page.locator('#duration-editor').getByRole('button', { name: 'Start' })).toBeDisabled()
})

test('only a timed session shows the time-left line', async ({ page }) => {
  await page.goto('/?demo=1&state=timed')
  const line = page.locator('.time-left > span')
  await expect(line).toBeVisible()
  const share = await line.evaluate(element => element.getBoundingClientRect().width / element.parentElement!.getBoundingClientRect().width)
  expect(share).toBeGreaterThan(0.65)
  expect(share).toBeLessThan(0.75)
  await page.goto('/?demo=1&state=indefinite')
  await expect(page.locator('.hero-title')).toHaveText('Awake')
  await expect(page.locator('.time-left > span')).toHaveCount(0)
})

test('starting and stopping leave the controls where they are', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  const cell = page.getByRole('button', { name: '1 hour' })
  const top = () => cell.evaluate(element => element.getBoundingClientRect().top)
  const before = await top()
  await cell.click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake · 1h 00m left')
  expect(await top()).toBe(before)
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
  expect(await top()).toBe(before)
})

test('the status and its action stay in view while the list scrolls', async ({ page }) => {
  await page.setViewportSize({ width: 420, height: 460 })
  await page.goto('/?demo=1&state=agents-many')
  const body = page.locator('.popover-body')
  await expect.poll(() => body.evaluate(element => element.scrollHeight > element.clientHeight)).toBe(true)
  await body.evaluate(element => { element.scrollTop = element.scrollHeight })
  await expect(page.locator('.hero')).toHaveClass(/is-scrolled/)
  await expect(page.locator('.hero-title')).toBeInViewport()
  await expect(page.getByRole('button', { name: 'Stop' })).toBeInViewport()
})

test('Start shows the global shortcut once one is set', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  const start = page.getByRole('button', { name: 'Start', exact: true })
  await expect(start).toHaveAttribute('aria-keyshortcuts', 'S')
  await start.hover()
  await expect(page.locator('.app-tooltip-content')).toContainText('Keep awake until you stop it')
  await expect(page.locator('.app-tooltip-content > .app-tooltip-keys')).toHaveCount(0)
  await page.mouse.move(0, 0)
  await page.evaluate(() => {
    const demo = (window as unknown as { wickDemo: { state: () => { settings: object }; patch: (change: object) => void } }).wickDemo
    demo.patch({ settings: { ...demo.state().settings, shortcut: 'Alt+Super+KeyW' } })
  })
  await start.hover()
  await expect(page.locator('.app-tooltip-content > .app-tooltip-keys .kbd')).toHaveText(['⌥', '⌘', 'W'])
})

test('the recovery note opens Settings', async ({ page }) => {
  await page.goto('/?demo=1&state=recovery')
  const note = page.getByRole('alert')
  await expect(note).toContainText('Settings could not be read.')
  await note.getByRole('button', { name: 'Review in Settings' }).click()
  await expect(page.getByRole('button', { name: 'Back to overview' })).toBeVisible()
})

test('a message can be dismissed', async ({ page }) => {
  await page.goto('/?demo=1&state=battery')
  await page.getByRole('button', { name: 'Start', exact: true }).click()
  const toast = page.getByRole('alert')
  await expect(toast).toContainText('Not started: battery below 20%.')
  const box = await toast.boundingBox()
  const footer = await page.locator('.app-footer').boundingBox()
  expect(box!.y + box!.height).toBeLessThanOrEqual(footer!.y)
  await toast.getByRole('button', { name: 'Dismiss message' }).click()
  await expect(toast).toHaveCount(0)
})
