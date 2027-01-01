import { openSettings } from './navigation';
import { expect, test } from '@playwright/test';

test('account replacement requires a fresh preview and explicit consent', async ({
  page,
}, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-backup');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await openSettings(page);
  await expect(page.getByText(/^Coinz v\d+\.\d+\.\d+ · (local build|[a-f0-9]{12})$/)).toBeVisible();
  const region = page.getByRole('region', { name: 'Account backup' });
  const downloading = page.waitForEvent('download');
  await region.getByRole('button', { name: 'Download account backup' }).click();
  const download = await downloading;
  const path = info.outputPath('coinz-backup.json');
  await download.saveAs(path);
  const csrf = (await (await page.request.get('/api/session')).json()).csrf_token;
  const record = () =>
    page.request.post('/api/transactions', {
      headers: { 'X-CSRF-Token': csrf },
      data: {
        amount: '12.34',
        kind: 'expense',
        date: '2026-03-07',
        description: 'Temporary purchase',
      },
    });
  expect((await record()).ok()).toBeTruthy();
  await region.locator('summary').click();
  const picker = region.getByLabel('Account backup JSON');
  const preview = region.getByRole('button', { name: 'Preview backup' });
  const replace = region.getByRole('button', { name: 'Replace account data' });
  const confirm = region.getByRole('checkbox');
  await picker.setInputFiles(path);
  let releasePreview!: () => void;
  const paused = new Promise<void>((resolve) => (releasePreview = resolve));
  await page.route(
    '**/api/backup/preview',
    async (route) => {
      await paused;
      await route.continue();
    },
    { times: 1 },
  );
  await preview.click();
  try {
    await expect(region.getByRole('status')).toContainText('Checking backup');
    await expect(page.getByRole('button', { name: '← Back', exact: true })).toBeDisabled();
    await page.getByRole('link', { name: 'Ledger', exact: true }).click();
    await expect(page).toHaveURL(/\/settings$/);
  } finally {
    releasePreview();
  }
  await expect(replace).toBeDisabled();
  await region.getByRole('button', { name: 'Cancel replacement' }).click();
  await expect(picker).toHaveValue('');
  await picker.setInputFiles(path);
  await preview.click();
  await confirm.check();
  expect((await record()).ok()).toBeTruthy();
  await replace.click();
  await expect(region.getByRole('alert')).toContainText('changed');
  await preview.click();
  await expect(replace).toBeDisabled();
  await expect(region).toContainText('2 current entries');
  await confirm.check();
  await page.screenshot({ path: info.outputPath('replacement.png') });
  await replace.click();
  await expect(page.getByText('Account data restored.')).toBeVisible();
  expect((await (await page.request.get('/api/entries')).json()).entries).toEqual([]);
});
