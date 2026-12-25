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
  await page.getByRole('link', { name: 'Organise', exact: true }).click();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  await page.getByRole('button', { name: '+ New rule', exact: true }).click();
  const editor = page.getByRole('region', { name: 'New rule', exact: true });
  await editor.getByLabel('Rule name', { exact: true }).fill('Owned space');
  await editor.getByLabel('Match condition').selectOption('contains');
  await editor.getByLabel('Description text to match').fill('Move');
  await editor.getByLabel('Suggest internal transfer').check();
  await editor.getByRole('button', { name: 'Save rule' }).click();
  await page.getByRole('button', { name: 'Preview history Owned space' }).click();
  const history = page.getByRole('region', { name: 'Apply rule to history' });
  await expect(history).toContainText('2 transfer changes');
  await history.getByRole('button', { name: 'Apply to 2 existing entries' }).click();
  await expect(history).not.toBeVisible();
  const profile = await page.request.post('/api/imports/profiles', {
    headers,
    data: {
      name: 'Monthly',
      layout: {
        date: 'date',
        description: 'description',
        amount: 'amount',
        external_id: 'external_id',
        delimiter: ',',
        date_format: 'YYYY-MM-DD',
        decimal: '.',
        grouping: '',
      },
    },
  });
  expect(profile.ok()).toBeTruthy();
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  const review = page.getByRole('region', { name: 'Import CSV', exact: true });
  await review.getByLabel('CSV file').setInputFiles({
    name: 'second.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from(
      'date,description,amount,external_id\n2027-01-02,Move to savings,-150,cc\n2027-01-03,Move supplies,-150,dd\n',
    ),
  });
  await review.getByRole('button', { name: 'Review entries', exact: true }).click();
  const offers = review.getByLabel(/Internal transfer · exclude/);
  await expect(offers).toHaveCount(2);
  await expect(offers.first()).not.toBeChecked();
  await offers.first().check();
  await offers.last().check();
  await offers.last().uncheck();
  await expect(review.locator('.selected-totals')).toContainText('€150.00');
  await review.getByRole('button', { name: /^Import 2 / }).click();
  await expect(review).not.toBeVisible();
  await page.goto('/entries?all=true');
  await expect(page.getByTestId('spending')).toHaveText('€150.00');
  await expect(page.locator('.entry-row').filter({ hasText: 'Internal transfer' })).toHaveCount(3);
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await review.getByLabel('CSV file').setInputFiles({
    name: 'overlap.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from('date,description,amount,external_id\n2027-01-03,Move supplies,-150,\n'),
  });
  await review.getByRole('button', { name: 'Review entries', exact: true }).click();
  const decision = review.getByRole('combobox', { name: /Duplicate decision/ });
  await decision.selectOption('keep');
  await offers.check();
  await decision.selectOption('');
  await decision.selectOption('keep');
  await expect(offers).toBeChecked();
  await expect(review.locator('.selected-totals')).not.toContainText('€150.00');
  await review.getByRole('button', { name: 'Move supplies', exact: true }).click();
  await review.getByLabel('Description', { exact: true }).fill('Supplies');
  await review.getByRole('button', { name: 'Save description' }).click();
  await expect(offers).toHaveCount(0);
  const existing = await decision.locator('option[value^="match:"]').first().getAttribute('value');
  await decision.selectOption(existing!);
  await review.getByRole('button', { name: 'Discard draft & match' }).click();
  await decision.selectOption('keep');
  await expect(offers).not.toBeChecked();
  await expect(review.locator('.selected-totals')).toContainText('€150.00');
});
