import { expect, test } from '@playwright/test';

test('Focus keeps failures, skips and undo distinct across 101 entries', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-queue');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const response = await page.request.post('/api/' + path, { headers, data });
    expect(response.ok()).toBeTruthy();
  }
  await post('classification/setup', {
    categories: ['Groceries', 'Transport', 'Utilities & communication'],
    labels: ['Trip'],
  });
  const csv =
    'date,description,amount,external_id\n' +
    Array.from({ length: 101 }, (_, i) => `2026-01-01,Local vendor ${i},-${i + 1}.00,x${i}\n`).join(
      '',
    );
  await post('imports/commit', { csv, decisions: [] });
  await page.goto('/categorise');
  const receipt = page.getByRole('region', { name: 'Current entry' });
  const count = (n: number) =>
    expect(page.getByText(n + ' remaining', { exact: true })).toBeVisible();
  await count(101);
  const first = await receipt.innerText();
  const quick = page.locator('.choices button').first();
  const box = await quick.boundingBox();
  await page.route(
    '**/api/transactions/categorise',
    (route) => route.fulfill({ status: 409, json: { error: 'Fixture save failed' } }),
    { times: 1 },
  );
  await page.keyboard.press('1');
  await expect(page.getByRole('alert')).toContainText('Fixture save failed');
  expect(await receipt.innerText()).toBe(first);
  if (info.project.name === 'phone') await quick.tap();
  else await page.keyboard.press('1');
  await count(100);
  expect(await quick.boundingBox()).toEqual(box);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await count(101);
  expect(await receipt.innerText()).toBe(first);
  await page.keyboard.press('t');
  const field = page.getByLabel('Search categories');
  await expect(field).toHaveValue('t');
  await field.press('1');
  await count(101);
  await field.fill('Transport');
  await field.press('Enter');
  await count(100);
  await page.reload();
  await count(100);
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await count(100);
  await page.screenshot({ path: info.outputPath('focus.png') });
});

test('navigation and compact category actions stay reachable', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-navigation');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  if (info.project.name === 'phone') await nav.getByRole('button', { name: 'More' }).tap();
  else {
    await nav.getByRole('button', { name: 'Collapse sidebar' }).click();
    await nav.getByRole('button', { name: 'Expand sidebar' }).click();
  }
  await nav.getByRole('link', { name: 'Categories' }).click();
  await page.getByRole('button', { name: 'Add category', exact: true }).click();
  const name = 'Utilities & communication';
  await page.getByLabel('New category', { exact: true }).fill(name);
  await page.getByRole('button', { name: 'Create category' }).click();
  for (const width of info.project.name === 'phone' ? [320, 390] : [1440]) {
    await page.setViewportSize({ width, height: 844 });
    const trigger = page.getByRole('button', { name: 'Actions for ' + name });
    await trigger.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('button', { name: 'Archive', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    );
    await page.screenshot({ path: info.outputPath('categories-' + width + '.png') });
  }
  await page.getByRole('button', { name: 'Edit ' + name }).click();
  await expect(page.locator('.classification-manage-form input').first()).toHaveValue(name);
});
