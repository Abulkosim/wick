import { expect, test } from '@playwright/test'

test('lists other apps keeping the Mac awake while Wick is on', async ({ page }) => {
  await page.goto('/?demo=1&state=others')
  const card = page.getByRole('region', { name: 'Also keeping your Mac awake' })
  await expect(card.locator('.other-row')).toHaveText([/caffeinate\s*Started by claude$/, /Google Chrome\s*Playing audio.*Display on$/, /zoom\.us\s*Zoom meeting\s*Display on$/])
})

test('says who holds the Mac when Wick is off', async ({ page }) => {
  await page.goto('/?demo=1&state=others-off')
  await expect(page.locator('.hero-copy')).toContainText('claude is keeping your Mac awake.')
  await expect(page.getByRole('region', { name: 'Keeping your Mac awake' })).toBeVisible()
})

test('no card when nothing else holds the Mac', async ({ page }) => {
  await page.goto('/?demo=1&state=off')
  await expect(page.getByText(/keeping your Mac awake/i)).toHaveCount(0)
})

for (const theme of ['light', 'dark'] as const) {
  test(`screenshot others ${theme}`, async ({ page }, testInfo) => {
    await page.goto(`/?demo=1&state=others&theme=${theme}`)
    await page.locator('.app-shell').screenshot({ path: testInfo.outputPath(`others-${theme}.png`) })
  })
}

test('long reasons stay on one line inside the card', async ({ page }) => {
  await page.goto('/?demo=1&state=others')
  for (const row of await page.locator('.other-row .other-reason').all()) {
    const box = await row.evaluate(element => ({ scroll: element.scrollHeight, client: element.clientHeight, right: element.getBoundingClientRect().right, card: element.closest('.group')!.getBoundingClientRect().right }))
    expect(box.scroll).toBeLessThanOrEqual(box.client + 1)
    expect(box.right).toBeLessThanOrEqual(box.card)
  }
})

test('a cut-off reason keeps its display marker and opens in full from the keyboard', async ({ page }) => {
  await page.goto('/?demo=1&state=others')
  const rows = page.locator('.other-row')
  await expect(rows.nth(1).getByText('Display on')).toBeVisible()
  await expect(page.locator('.other-copy[tabindex="0"]')).toHaveCount(1)
  await page.getByRole('button', { name: 'Stop' }).focus()
  for (let press = 0; press < 12 && !await rows.nth(1).locator('.other-copy').evaluate(element => element === document.activeElement); press += 1) await page.keyboard.press('Tab')
  await expect(rows.nth(1).locator('.other-copy')).toBeFocused()
  await expect(page.getByRole('tooltip')).toHaveText('Google Chrome: Playing audio in a background tab with a very long title')
})
