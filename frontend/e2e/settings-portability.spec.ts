import { revisionHeaders } from './revisions.ts';
import { expect, test } from '@playwright/test';

test('Settings exports both files and restores settings before entries into a fresh account', async ({
  page,
}, info) => {
  async function login(suffix: string) {
    await page.goto('/');
    await page
      .getByLabel('Username', { exact: true })
      .fill(`${info.project.name}-settings-${suffix}`);
    await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
    await page.getByRole('button', { name: 'Log in', exact: true }).click();
    await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
    if (suffix === 'restore') {
      await page.goto('/budgets?month=2026-11');
      await expect(page.getByText('No saved plan yet')).toBeVisible();
      await page.getByRole('button', { name: 'Edit savings' }).click();
      await page.getByLabel('Savings amount (€)').fill('78');
    }
    await page.locator('.user-menu > summary').click();
    await page.getByRole('button', { name: 'Settings', exact: true }).click();
  }
  await login('source');
  const csrf = (await (await page.request.get('/api/session')).json()).csrf_token;
  const fixture = {
    format: 'coinz-settings',
    version: 1,
    setup_complete: true,
    classifications: [
      {
        id: '1d7e0230-fbad-4039-b5e6-183e553b4970',
        kind: 'category',
        name: 'Portable dining',
        color: 'clay',
        archived: false,
      },
    ],
    sources: [{ id: '3d7e0230-fbad-4039-b5e6-183e553b4970', name: 'Synthetic stream' }],
    profiles: [],
    rules: [],
    budgets: [
      {
        month: '2026-11',
        savings_cents: '12345',
        categories: [{ category_id: '1d7e0230-fbad-4039-b5e6-183e553b4970', amount_cents: '5000' }],
        income: [],
      },
    ],
  };
  const initialized = await page.request.post('/api/settings/restore/commit', {
    headers: { 'X-CSRF-Token': csrf },
    data: fixture,
  });
  expect(initialized.status()).toBe(204);
  const headers = { 'X-CSRF-Token': csrf };
  const setup = await (await page.request.get('/api/exports/settings.json')).json();
  const [source] = await (await page.request.get('/api/sources')).json();
  const entry = await page.request.post('/api/transactions', {
    headers,
    data: {
      source_id: source.id,
      date: '2026-11-03',
      amount: '12.34',
      kind: 'expense',
      description: 'Portable dinner',
    },
  });
  expect(entry.ok()).toBeTruthy();
  const category = setup.classifications[0];
  const classified = await page.request.post('/api/transactions/classify', {
    headers: { ...headers, ...(await revisionHeaders(page, '/transactions/classify')) },
    data: { ids: [(await entry.json()).id], action: 'set_category', category_id: category.id },
  });
  expect(classified.ok()).toBeTruthy();
  const archived = await page.request.put(`/api/classification/${category.id}`, {
    headers,
    data: { name: category.name, color: category.color, archived: true },
  });
  expect(archived.ok()).toBeTruthy();
  const settings = page.getByRole('dialog', { name: 'Settings', exact: true });
  const portability = settings.getByRole('region', { name: 'Export and Restore' });
  async function downloadFile(label: string, filename: string) {
    const downloading = page.waitForEvent('download');
    await portability.getByRole('button', { name: label, exact: true }).click();
    const download = await downloading;
    expect(download.suggestedFilename()).toBe(filename);
    const path = info.outputPath(filename);
    await download.saveAs(path);
    return path;
  }
  const path = await downloadFile('Download Settings JSON', 'coinz-settings.json');
  const entriesPath = await downloadFile('Download Entry CSV', 'coinz-entries.csv');
  await portability.getByRole('heading', { name: 'Export and Restore' }).scrollIntoViewIfNeeded();
  await settings.screenshot({ path: info.outputPath('export-and-restore.png') });
  expect((await page.request.post('/api/logout', { headers })).ok()).toBeTruthy();
  await login('restore');
  await expect(portability).toContainText('Restore Settings JSON first, then Entry CSV.');
  await expect(portability).toContainText('An empty ledger can still contain setup.');
  const file = settings.getByLabel('Settings JSON file', { exact: true });
  await file.setInputFiles({
    name: 'future.json',
    mimeType: 'application/json',
    buffer: Buffer.from(JSON.stringify({ ...fixture, version: 2 })),
  });
  await settings.getByRole('button', { name: 'Preview settings', exact: true }).click();
  await expect(settings.getByRole('alert')).toContainText('Unsupported settings format or version');
  await file.setInputFiles(path);
  await settings.getByRole('button', { name: 'Preview settings', exact: true }).click();
  const preview = settings.getByRole('region', { name: 'Settings restore preview' });
  await expect(preview).toContainText('1 categories');
  await preview.getByRole('button', { name: 'Cancel restore', exact: true }).click();
  expect(
    (await (await page.request.get('/api/exports/settings.json')).json()).classifications,
  ).toEqual([]);
  await settings.getByRole('button', { name: 'Preview settings', exact: true }).click();
  await expect(preview).toBeVisible();
  await settings.screenshot({ path: info.outputPath('settings-restore-preview.png') });
  await preview.getByRole('button', { name: 'Restore settings', exact: true }).click();
  await expect(settings.getByRole('status').filter({ hasText: 'Settings restored' })).toBeVisible();
  await expect(file).toHaveValue('');
  await expect(file).toBeEnabled();
  const restored = await (await page.request.get('/api/exports/settings.json')).json();
  expect(restored.classifications[0]).toMatchObject({
    name: 'Portable dining',
    color: 'clay',
    archived: true,
  });
  expect(restored.budgets[0].savings_cents).toBe('12345');
  await file.setInputFiles(path);
  const retryPreview = settings.getByRole('button', { name: 'Preview settings', exact: true });
  await expect(retryPreview).toBeEnabled();
  await retryPreview.click();
  await expect(settings.getByRole('alert')).toContainText('empty account');
  expect((await (await page.request.get('/api/entries')).json()).entries).toEqual([]);

  await settings.getByRole('button', { name: 'Close settings' }).click();
  await expect(page.getByText(/The saved plan changed/)).toBeVisible();
  await expect(page.getByLabel('Savings amount (€)')).toHaveValue('78');
  await page.getByRole('button', { name: 'Cancel', exact: true }).first().click();
  await page.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await expect(page.getByText('€123.45 reserved')).toBeVisible();
  await page.locator('.user-menu > summary').click();
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await portability.getByRole('button', { name: 'Restore Entry CSV' }).click();
  const csv = page.getByRole('region', { name: 'Restore Entry CSV' });
  const picker = csv.getByLabel('Entry CSV file', { exact: true });
  await expect(picker).toBeFocused();
  await picker.setInputFiles({
    name: 'bank.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from('Date,Amount,Description\n2026-11-03,-12.34,Portable dinner\n'),
  });
  await expect(csv.getByRole('alert')).toContainText('Use Import CSV for a bank file.');
  const review = csv.getByRole('button', { name: 'Review entries', exact: true });
  await expect(review).toBeDisabled();
  await picker.setInputFiles(entriesPath);
  await expect(csv.getByLabel('Import profile', { exact: true })).toHaveCount(0);
  await review.click();
  await expect(csv.getByRole('heading', { name: 'Review 1 entry', exact: true })).toBeVisible();
  await csv.screenshot({ path: info.outputPath('entry-csv-restore-review.png') });
  await csv.getByRole('button', { name: 'Import 1 transaction', exact: true }).click();
  await expect(csv).not.toBeVisible();
  const entries = (await (await page.request.get('/api/entries')).json()).entries;
  expect(entries).toHaveLength(1);
  expect(entries[0]).toMatchObject({
    amount_cents: '-1234',
    description: 'Portable dinner',
    category: { name: 'Portable dining', color: 'clay', archived: true },
    source_name: 'Synthetic stream',
  });
});
