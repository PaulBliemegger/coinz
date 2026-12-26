import { expect, test } from '@playwright/test';

test('CSV import classifies suggested groups and offers editable rule drafts', async ({
  page,
}, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();

  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const categoryResponse = await page.request.post('/api/classification', {
    headers,
    data: { kind: 'category', name: 'Draft journey dining', color: 'blue' },
  });
  expect(categoryResponse.ok()).toBeTruthy();
  const category = await categoryResponse.json();
  const profile = await page.request.post('/api/imports/profiles', {
    headers,
    data: {
      name: 'Rule draft journey',
      layout: {
        date: 'Draft date',
        amount: 'Draft amount',
        description: 'Draft description',
        delimiter: ',',
        date_format: 'YYYY-MM-DD',
        decimal: '.',
        grouping: '',
      },
    },
  });
  expect(profile.ok()).toBeTruthy();

  if (info.project.name === 'phone') {
    await page.goto('/imports/new');
  } else {
    await page.reload();
    await page
      .getByRole('navigation', { name: 'Main navigation' })
      .getByRole('link', { name: 'Ledger', exact: true })
      .click();
    await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  }
  const upload = page.getByRole('region', { name: 'Import CSV', exact: true });
  await upload.getByLabel('CSV file').setInputFiles({
    name: 'rule-draft-fixture.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from(
      [
        'Draft date,Draft description,Draft amount',
        '2026-11-01,Draft journey cafe,-1.00',
        '2026-11-02,Draft journey cafe,-2.00',
        '2026-11-03,Draft journey bakery,-3.00',
        '2026-11-04,Draft journey bakery,-4.00',
        '2026-11-05,Draft journey single,-5.00',
      ].join('\n'),
    ),
  });
  await upload.getByRole('button', { name: 'Review entries', exact: true }).click();
  await upload.getByRole('button', { name: 'Set category', exact: true }).click();
  await upload.getByLabel('Category for selected additions').selectOption(category.id);
  await upload.getByRole('button', { name: 'Apply to 5 additions', exact: true }).click();
  await upload.getByRole('button', { name: /^Import 5 transactions/ }).click();

  const drafts = page.getByRole('region', { name: 'Suggested rule drafts' });
  await expect(drafts.getByRole('listitem')).toHaveCount(2);
  const cafe = drafts.getByRole('listitem').filter({ hasText: 'Draft journey cafe' });
  await expect(cafe).toContainText('Set category to Draft journey dining');
  await cafe.getByText('2 matching imported entries', { exact: true }).click();
  await expect(cafe.getByText('Draft journey cafe · 02.11.2026')).toBeVisible();
  await page.screenshot({ path: info.outputPath('import-rule-drafts.png'), fullPage: true });

  const previousRules = await (await page.request.get('/api/rules')).json();
  await drafts.getByRole('button', { name: 'Dismiss draft for Draft journey bakery' }).click();
  await expect(drafts.getByRole('listitem')).toHaveCount(1);
  expect(await (await page.request.get('/api/rules')).json()).toEqual(previousRules);

  const edit = drafts.getByRole('button', { name: 'Edit draft for Draft journey cafe' });
  await edit.click();
  const editor = page.getByRole('dialog', { name: 'Create labeling rule' });
  await expect(editor.getByLabel('Match condition')).toHaveValue('equals');
  await expect(editor.getByLabel('Description text to match')).toHaveValue('Draft journey cafe');
  await editor.getByRole('button', { name: 'Cancel' }).click();
  await expect(edit).toBeFocused();
  await edit.click();
  await editor.getByLabel('Rule name').fill('Future café classification');
  await editor.getByRole('button', { name: 'Preview matching entries' }).click();
  await expect(editor.getByRole('region', { name: 'Matching entries' })).toContainText(
    '2 matching entries',
  );
  await editor.getByRole('button', { name: 'Save rule', exact: true }).click();
  await expect(page.getByText('Rule saved.', { exact: true })).toBeFocused();
  await expect(drafts).toHaveCount(0);

  const preview = await page.request.post('/api/imports/preview', {
    headers,
    data: {
      csv: 'date,description,amount,external_id\n2026-11-06,Draft journey cafe,-6.00,next\n',
    },
  });
  expect(preview.ok()).toBeTruthy();
  expect((await preview.json()).rows[0].rule_suggestions).toMatchObject({
    category_id: category.id,
    matched_rules: [{ name: 'Future café classification' }],
  });

  await page.getByRole('link', { name: 'View imported entries', exact: true }).click();
  await expect(page.getByText('Showing entries added by this import.')).toBeVisible();
  await expect(page.getByText('5 matching', { exact: true })).toBeVisible();

  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await upload.getByLabel('CSV file').setInputFiles({
    name: 'rule-pattern-fixture.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from(
      [
        'Draft date,Draft description,Draft amount',
        '2026-11-07,MARKET NORTH 201,-1.00',
        '2026-11-08,Market North 202,-2.00',
        '2026-11-09,POS MARKET NORTH,-3.00',
        '2026-11-10,Other one-off,-4.00',
      ].join('\n'),
    ),
  });
  await upload.getByRole('button', { name: 'Review entries', exact: true }).click();
  const patterns = upload.getByRole('region', { name: 'Suggested groups' });
  await patterns.getByText('“MARKET NORTH” · 3 entries', { exact: true }).click();
  await expect(patterns.getByText('POS MARKET NORTH · 09.11.2026')).toBeVisible();
  await patterns.getByRole('button', { name: /Change category for entries matching/ }).click();
  await patterns.getByLabel('Find or create a category').fill('Pattern journey groceries');
  await page.screenshot({ path: info.outputPath('import-patterns.png'), fullPage: true });
  await patterns.getByRole('button', { name: 'Create “Pattern journey groceries”' }).click();
  await expect(
    upload.getByText('Category applied to 3 entries matching “MARKET NORTH”.'),
  ).toBeFocused();
  await expect(
    upload.getByRole('button', { name: /Change category.*Pattern journey groceries/ }),
  ).toHaveCount(3);
  await expect(
    upload.getByRole('button', { name: /Change category for Other one-off/ }),
  ).toHaveAccessibleName(/Uncategorized/);
  await upload.getByRole('button', { name: /^Import 4 transactions/ }).click();

  await expect(drafts).toContainText(/contains/i);
  await drafts.getByRole('button', { name: 'Edit draft for MARKET NORTH' }).click();
  await expect(editor.getByLabel('Match condition')).toHaveValue('contains');
  await expect(editor.getByLabel('Description text to match')).toHaveValue('MARKET NORTH');
  await editor.getByRole('button', { name: 'Save rule', exact: true }).click();
  await expect(page.getByText('Rule saved.', { exact: true })).toBeVisible();
  const next = await page.request.post('/api/imports/preview', {
    headers,
    data: {
      csv: 'date,description,amount,external_id\n2026-11-11,CARD Market North 203,-8.00,market-next\n',
    },
  });
  expect(next.ok()).toBeTruthy();
  expect((await next.json()).rows[0].rule_suggestions.matched_rules).toMatchObject([
    { operator: 'contains', pattern: 'MARKET NORTH' },
  ]);
});
