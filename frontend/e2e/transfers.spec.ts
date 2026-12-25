import { expect, test } from '@playwright/test';

test('review and reverse both legs without hiding a gross change', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-transfer`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const imported = await page.request.post('/api/imports/commit', {
    headers,
    data: {
      csv: 'date,description,amount,external_id\n2026-12-01,Move out,-150,aa\n2026-12-02,Move in,150,bb\n',
    },
  });
  expect(imported.ok()).toBeTruthy();
  await page.goto('/entries?start=2026-12-01&end=2026-12-31');
  const all = page.getByLabel('Select displayed entries', { exact: true });
  const dialog = page.getByRole('dialog');
  for (const mark of [true, false]) {
    await all.check();
    const trigger = page.getByRole('button', {
      name: mark ? 'Mark as internal transfer' : 'Remove transfer status',
      exact: true,
    });
    if (info.project.name === 'phone') await trigger.tap();
    else await trigger.press('Enter');
    await expect(dialog).toContainText('2 transfer changes');
    await expect(dialog.getByText(/150\.00/)).toHaveCount(2);
    await dialog.getByRole('button', { name: 'Confirm 2 changes' }).click();
    for (const total of ['income', 'spending'])
      await expect(page.getByTestId(total)).toHaveText(mark ? '€0.00' : '€150.00');
    await expect(page.locator('.entry-row')).toHaveCount(2);
    await expect(all).not.toBeChecked();
  }
});
