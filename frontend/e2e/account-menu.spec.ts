import { expect, test } from '@playwright/test';

test('account controls stay anchored and suspend Focus shortcuts', async ({ page }, info) => {
  const desktop = info.project.name === 'desktop';
  if (desktop) await page.setViewportSize({ width: 1200, height: 520 });
  const username = `${info.project.name}-synthetic-household-account-with-a-deliberately-long-display-name`;
  await page.goto('/categorise');
  await page.getByLabel('Username', { exact: true }).fill(username);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Categorise', exact: true })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  expect(
    (
      await page.request.post('/api/classification/setup', {
        headers,
        data: { categories: ['Groceries'], labels: [] },
      })
    ).ok(),
  ).toBeTruthy();
  expect(
    (
      await page.request.post('/api/imports/commit', {
        headers,
        data: {
          csv: 'date,description,amount,external_id\n2026-01-01,Synthetic groceries,-15.00,fixture\n',
          decisions: [],
        },
      })
    ).ok(),
  ).toBeTruthy();
  await page.reload();
  const entry = page.getByRole('region', { name: 'Current entry' });
  await expect(entry).toContainText('Synthetic groceries');
  const more = page.getByRole('button', { name: 'More', exact: true });
  if (!desktop) await more.click();
  const trigger = page.getByRole('button', { name: username, exact: true });
  const panel = page.getByRole('region', { name: 'Account controls' });
  const logout = panel.getByRole('button', { name: 'Log out' });
  const before = await trigger.boundingBox();
  await trigger.focus();
  await page.keyboard.press('Enter');
  await expect(logout).toBeInViewport({ ratio: 1 });
  expect(await trigger.boundingBox()).toEqual(before);
  await page.keyboard.press('Tab');
  await expect(panel.getByLabel('Appearance')).toBeFocused();
  await page.keyboard.press('Escape');
  await expect(panel).toBeHidden();
  await expect(trigger).toBeFocused();
  await trigger.click();
  await page.locator('body').dispatchEvent('keydown', { key: '1' });
  await expect(entry).toContainText('Synthetic groceries');
  await page.getByRole('heading', { name: 'Categorise', exact: true }).click();
  await expect(panel).toBeHidden();
  if (desktop) {
    await page.getByRole('button', { name: 'Collapse sidebar' }).click();
    await trigger.click();
    await expect(logout).toBeInViewport({ ratio: 1 });
    expect((await panel.boundingBox())!.x).toBeGreaterThan((await trigger.boundingBox())!.x);
    await page.setViewportSize({ width: 980, height: 520 });
    await expect(panel).toBeHidden();
    await more.click();
    await trigger.click();
    await expect(logout).toBeInViewport({ ratio: 1 });
  }
});
