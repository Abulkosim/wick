import { expect, test } from '@playwright/test'

test('empty card explains triggers', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await expect(page.getByText('An app or command is running, like Xcode or claude.')).toBeVisible()
})

test('adds a running app and a command', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('combobox', { name: 'Running app' }).click()
  await page.getByRole('option', { name: 'Xcode' }).click()
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/Xcode is running/])
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Command' }).click()
  await page.getByRole('button', { name: 'claude' }).click()
  await expect(page.getByLabel('Command name')).toHaveValue('claude')
  await page.getByLabel('Command name').press('Enter')
  await expect(page.locator('.trigger-row')).toHaveText([/Xcode is running/, /claude is running/])
})

test('rejects a path as a command', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Command' }).click()
  await page.getByLabel('Command name').fill('/usr/bin/ffmpeg')
  await expect(page.getByRole('alert')).toHaveText('Type a command name, like ffmpeg.')
  await expect(page.locator('.trigger-form').getByRole('button', { name: 'Add' })).toBeDisabled()
})

test('a running trigger holds the Mac awake; Stop pauses until it quits', async ({ page }) => {
  await page.goto('/?demo=1&state=held')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Awake')
  await expect(page.locator('.hero-copy')).toContainText('While Xcode is running')
  await expect(page.locator('.trigger-row').first()).toContainText('Running')
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.locator('.hero-copy')).toContainText('Paused until Xcode quits')
  await page.getByRole('button', { name: 'Resume' }).click()
  await expect(page.locator('.hero-copy')).toContainText('While Xcode is running')
})

test('turning a trigger off or removing it', async ({ page }) => {
  await page.goto('/?demo=1&state=held')
  await page.getByRole('switch', { name: 'Stay awake while Xcode is running' }).click()
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
  await page.locator('.trigger-row').first().hover()
  await page.getByRole('button', { name: 'Remove Xcode' }).click()
  await expect(page.locator('.trigger-row')).toHaveCount(2)
})

for (const theme of ['light', 'dark'] as const) {
  for (const state of ['held', 'paused', 'triggers']) {
    test(`screenshot ${state} ${theme}`, async ({ page }, testInfo) => {
      await page.goto(`/?demo=1&state=${state}&theme=${theme}`)
      await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`${state}-${theme}.png`) })
    })
  }
}

test('adds power and display conditions once each', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'On power' }).click()
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/On power/])
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await expect(page.getByRole('radio', { name: 'On power' })).toHaveCount(0)
  await page.getByRole('radio', { name: 'External display connected' }).click()
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/On power/, /External display connected/])
})

test('a condition holds the Mac awake and pauses until it ends', async ({ page }) => {
  await page.goto('/?demo=1&state=conditions')
  await expect(page.locator('.hero-copy')).toContainText('While on power')
  await expect(page.locator('.trigger-row').first()).toContainText('Plugged in')
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.locator('.hero-copy')).toContainText('Paused until you unplug')
})

test('adds network and CPU activity with a threshold', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'Network busy' }).click()
  await expect(page.getByRole('radio', { name: '1 MB/s' })).toHaveAttribute('aria-checked', 'true')
  await page.getByRole('radio', { name: '10 MB/s' }).click()
  await expect(page.getByText('Stays awake until it’s quiet for 2 minutes.')).toBeVisible()
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await expect(page.getByRole('radio', { name: 'Network busy' })).toHaveCount(0)
  await page.getByRole('radio', { name: 'CPU busy' }).click()
  await expect(page.getByRole('radio', { name: '25%' })).toHaveAttribute('aria-checked', 'true')
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/Network above 10 MB\/s.*Quiet/, /CPU above 25%.*Quiet/])
  await expect(page.getByRole('switch', { name: 'Stay awake while the CPU is busy' })).toBeChecked()
})

test('busy activity holds the Mac awake and pauses until it is quiet', async ({ page }) => {
  await page.goto('/?demo=1&state=activity')
  await expect(page.locator('.hero-copy')).toContainText('While the network is busy')
  await expect(page.locator('.trigger-row').first()).toContainText('Busy')
  await page.getByRole('button', { name: 'Stop' }).click()
  await expect(page.locator('.hero-copy')).toContainText('Paused until the network is quiet')
  await page.getByRole('button', { name: 'Resume' }).click()
  await expect(page.locator('.hero-copy')).toContainText('While the network is busy')
})

for (const theme of ['light', 'dark'] as const) {
  test(`screenshot activity ${theme}`, async ({ page }, testInfo) => {
    await page.goto(`/?demo=1&state=activity&theme=${theme}`)
    await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`activity-${theme}.png`) })
    await page.goto(`/?demo=1&state=off&theme=${theme}`)
    await page.getByRole('button', { name: 'Add', exact: true }).click()
    await page.getByRole('radio', { name: 'Condition' }).click()
    await page.getByRole('radio', { name: 'CPU busy' }).click()
    await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`activity-form-${theme}.png`) })
  })
}

test('adds a weekday schedule and an overnight one', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'Schedule', exact: true }).click()
  await expect(page.getByRole('button', { name: 'Monday' })).toHaveAttribute('aria-pressed', 'true')
  await expect(page.getByRole('button', { name: 'Saturday' })).toHaveAttribute('aria-pressed', 'false')
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/Weekdays 09:00–18:00/])
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'Schedule', exact: true }).click()
  for (const day of ['Monday', 'Tuesday', 'Wednesday', 'Thursday']) await page.getByRole('button', { name: day }).click()
  await page.getByLabel('From').fill('22:00')
  await page.getByLabel('to', { exact: true }).fill('06:00')
  await expect(page.getByText('Runs overnight into the next day.')).toBeVisible()
  await page.locator('.trigger-form').getByRole('button', { name: 'Add' }).click()
  await expect(page.locator('.trigger-row')).toHaveText([/Weekdays 09:00–18:00/, /Fri 22:00–06:00/])
})

test('a schedule with no days cannot be added', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'Schedule', exact: true }).click()
  for (const day of ['Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday']) await page.getByRole('button', { name: day }).click()
  await expect(page.getByRole('alert')).toHaveText('Choose at least one day.')
  await expect(page.locator('.trigger-form').getByRole('button', { name: 'Add' })).toBeDisabled()
})

test('typing in the app picker never fires single-key shortcuts', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  await page.getByRole('combobox', { name: 'Running app' }).focus()
  await page.keyboard.press('s')
  await page.keyboard.press('2')
  await expect(page.locator('.hero-copy').getByRole('heading')).toHaveText('Off')
})

test('arrow keys move through a radio group with one tab stop', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).click()
  const group = page.getByRole('radiogroup', { name: 'Trigger type' })
  await expect(group.locator('[role="radio"][tabindex="0"]')).toHaveCount(1)
  await group.getByRole('radio', { name: 'App' }).focus()
  await page.keyboard.press('ArrowRight')
  await expect(group.getByRole('radio', { name: 'Command' })).toBeFocused()
  await expect(group.getByRole('radio', { name: 'Command' })).toHaveAttribute('aria-checked', 'true')
  await page.getByRole('radio', { name: 'Condition' }).click()
  await page.getByRole('radio', { name: 'On power' }).focus()
  await page.keyboard.press('ArrowDown')
  await expect(page.getByRole('radio', { name: 'External display connected' })).toHaveAttribute('aria-checked', 'true')
})

test('a condition that holds the Mac is styled as running', async ({ page }) => {
  await page.goto('/?demo=1&state=conditions')
  await expect(page.locator('.trigger-row.running')).not.toHaveCount(0)
  await expect(page.locator('.trigger-row.running').first()).not.toContainText('Not running')
})

test('Add opens on the trigger type, and Escape returns to Add', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).focus()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('radio', { name: 'App' })).toBeFocused()
  await page.keyboard.press('Tab')
  await expect(page.getByRole('combobox', { name: 'Running app' })).toBeFocused()
  await page.keyboard.press('Escape')
  await expect(page.locator('.trigger-form')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Add', exact: true })).toBeFocused()
})

test('removing from the keyboard keeps focus in the list', async ({ page }) => {
  await page.goto('/?demo=1&state=held')
  await page.getByRole('button', { name: 'Remove ffmpeg' }).focus()
  await expect(page.getByRole('button', { name: 'Remove ffmpeg' })).toBeVisible()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: 'Remove claude' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.getByRole('button', { name: 'Remove Xcode' })).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('.trigger-row')).toHaveCount(0)
  await expect(page.getByRole('button', { name: 'Add', exact: true })).toBeFocused()
})

test('a trigger row says its state in words beside the dot', async ({ page }) => {
  await page.goto('/?demo=1&state=held')
  const rows = page.locator('.trigger-row')
  await expect(rows.nth(0).locator('.trigger-status')).toHaveText('Running')
  await expect(rows.nth(0).locator('.dot-accent')).toHaveCount(1)
  await expect(rows.nth(1).locator('.trigger-status')).toHaveText('Not running')
  await expect(rows.nth(1).locator('.dot-hollow')).toHaveCount(1)
  await expect(rows.nth(2).locator('.trigger-status')).toHaveText('Off')
  await expect(rows.nth(2).locator('.dot')).toHaveCount(0)
})

test('an app is added from the keyboard without leaving the form', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await page.getByRole('button', { name: 'Add', exact: true }).focus()
  await page.keyboard.press('Enter')
  await page.keyboard.press('Tab')
  await page.keyboard.press('Enter')
  await expect(page.getByRole('listbox')).toBeVisible()
  await page.getByRole('option', { name: 'Xcode' }).focus()
  await page.keyboard.press('Enter')
  const add = page.locator('.trigger-form').getByRole('button', { name: 'Add' })
  await expect(add).toBeFocused()
  await page.keyboard.press('Enter')
  await expect(page.locator('.trigger-row')).toHaveText([/Xcode is running/])
  await expect(page.getByRole('button', { name: 'Add', exact: true })).toBeFocused()
})
