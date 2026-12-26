import { expect, test } from '@playwright/test';
test('CSV import works without creating or choosing a source', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const token = (await (await page.request.get('/api/session')).json()).csrf_token;
  const saveProfile = (name: string) =>
    page.request.post('/api/imports/profiles', {
      headers: { 'X-CSRF-Token': token },
      data: {
        name,
        layout: {
          date: 'Fixture date',
          amount: 'Fixture amount',
          description: 'Fixture details',
          external_id: 'Fixture reference',
          delimiter: ',',
          date_format: 'YYYY-MM-DD',
          decimal: '.',
          grouping: '',
        },
      },
    });
  const profile = await saveProfile('No source fixture');
  expect(profile.ok()).toBeTruthy();
  const profileId = (await profile.json()).id;
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  const dialog = page.getByRole('region', { name: 'Import CSV', exact: true });
  await expect(page).toHaveURL(/\/imports\/new$/);
  await expect(dialog.getByLabel('Import source', { exact: true })).not.toBeVisible();
  const picker = dialog.getByLabel('Import profile', { exact: true });
  const file = {
    name: 'source-less-synthetic.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from(
      'Fixture date,Fixture details,Fixture amount,Fixture reference\n2026-11-09,Standalone source-less fixture,-9.87,source-less-1\n2026-11-10,Invalid amount fixture,invalid,source-less-2\ninvalid,Invalid date fixture,-2.00,source-less-3\n',
    ),
  };
  await dialog.getByLabel('CSV file').setInputFiles(file);
  await expect(picker).toHaveValue(profileId);
  await page.route('**/api/imports/preview', (route) => route.abort(), { times: 1 });
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(dialog.getByRole('alert')).toContainText('Could not reach coinz');
  await expect(picker).toHaveValue(profileId);
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(
    dialog.getByRole('heading', { name: 'Review 3 entries', exact: true }),
  ).toBeVisible();
  await expect(dialog).toContainText('No source');
  const excluded = dialog.getByRole('region', { name: 'Excluded CSV rows' });
  await expect(excluded.getByText('Invalid amount fixture', { exact: false })).toBeVisible();
  await expect(excluded.getByRole('checkbox')).toHaveCount(0);
  await excluded.getByText('Show 1 more excluded rows').click();
  await expect(excluded.getByText('Invalid date fixture', { exact: false })).toBeVisible();
  await page.screenshot({ path: info.outputPath('import-without-source.png'), fullPage: true });
  const commit = dialog.getByRole('button', { name: 'Import 1 transaction', exact: true });
  await page.route('**/api/imports/commit', (route) => route.abort(), { times: 1 });
  await commit.click();
  await expect(dialog.getByRole('alert')).toContainText('Check import history');
  await expect(commit).toBeDisabled();
  await expect(
    dialog.getByRole('checkbox', { name: 'Include Standalone source-less fixture' }),
  ).toBeChecked();
  await dialog.getByRole('button', { name: 'Continue reviewing' }).click();
  await commit.click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('link', { name: 'View imported entries', exact: true }).click();
  await expect(page).toHaveURL(/\/entries\?import_batch=/);
  await expect(page.getByText('Showing entries added by this import.')).toBeVisible();
  await expect(page.getByText('1 matching', { exact: true })).toBeVisible();
  const entries = await (
    await page.request.get('/api/entries?q=Standalone%20source-less%20fixture')
  ).json();
  expect(entries.entries).toHaveLength(1);
  expect(entries.entries[0].source_id).toBeNull();

  expect((await saveProfile('Another compatible fixture')).ok()).toBeTruthy();
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await dialog.getByLabel('CSV file').setInputFiles(file);
  await expect(dialog.getByText(/^Matching profiles: /)).toContainText(
    'Another compatible fixture',
  );
  await expect(picker).toHaveValue('');
  await expect(dialog.getByRole('button', { name: 'Map columns', exact: true })).toBeEnabled();
  await picker.selectOption(profileId);
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(dialog.getByText('1 already imported · excluded', { exact: true })).toBeVisible();
  const historyBefore = await (await page.request.get('/api/imports/history')).json();
  await dialog.getByRole('button', { name: 'Finish without importing', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  expect(await (await page.request.get('/api/imports/history')).json()).toEqual(historyBefore);

  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await dialog.getByLabel('CSV file', { exact: true }).setInputFiles({
    ...file,
    buffer: Buffer.from(
      file.buffer
        .toString()
        .split('\n')
        .filter((_, i) => i !== 1)
        .join('\n'),
    ),
  });
  await expect(dialog.getByText(/^Matching profiles: /)).toBeVisible();
  await picker.selectOption(profileId);
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(
    dialog.getByText('None of the 2 CSV rows can be imported.', { exact: false }),
  ).toBeVisible();
  await page.screenshot({ path: info.outputPath('all-excluded-review.png'), fullPage: true });
  await dialog.getByRole('button', { name: 'Done', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  expect(await (await page.request.get('/api/imports/history')).json()).toEqual(historyBefore);

  await page.locator('.view-switch').getByRole('link', { name: 'Imports', exact: true }).click();
  await page
    .getByRole('link', { name: 'View entries from source-less-synthetic.csv', exact: true })
    .click();
  await expect(page).toHaveURL(/\/entries\?import_batch=/);
  await expect(page.getByText('1 matching', { exact: true })).toBeVisible();

  const firstBatch = new URL(page.url()).searchParams.get('import_batch');
  await page.getByRole('checkbox', { name: 'Select displayed entries', exact: true }).check();
  await page.getByRole('button', { name: 'Delete selected entries', exact: true }).click();
  await page.getByRole('button', { name: 'Delete 1 entry', exact: true }).click();
  await expect(page.getByText('0 matching', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await dialog.getByLabel('CSV file').setInputFiles(file);
  await picker.selectOption(profileId);
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(commit).toBeEnabled();
  await page.route(
    '**/api/imports/commit',
    async (route) => {
      const response = await route.fetch();
      expect(response.ok()).toBeTruthy();
      const { rule_drafts, ...legacyReceipt } = await response.json();
      expect(rule_drafts).toEqual([]);
      await route.fulfill({ response, json: legacyReceipt });
    },
    { times: 1 },
  );
  await commit.click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('link', { name: 'View imported entries', exact: true }).click();
  await expect(page.getByText('1 matching', { exact: true })).toBeVisible();
  expect(new URL(page.url()).searchParams.get('import_batch')).not.toBe(firstBatch);
  const reimported = await (
    await page.request.get('/api/entries?q=Standalone%20source-less%20fixture')
  ).json();
  expect(reimported.entries).toHaveLength(1);
  expect(reimported.entries[0].id).not.toBe(entries.entries[0].id);
});
