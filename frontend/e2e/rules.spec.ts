import { revisionHeaders } from './revisions.ts';
import { expect, test, type Page } from '@playwright/test';

async function clearTransactions(page: Page, headers: Record<string, string>) {
  for (;;) {
    const data = await (await page.request.get('/api/entries?page_size=100')).json();
    if (!data.entries.length) break;
    expect(
      (
        await page.request.post('/api/transactions/bulk-delete', {
          headers: { ...headers, ...(await revisionHeaders(page, '/transactions/bulk-delete')) },
          data: { ids: data.entries.map((e: { id: string }) => e.id) },
        })
      ).ok(),
    ).toBeTruthy();
  }
}

test('history suggestions keep draft, save and historical application separate', async ({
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
  await clearTransactions(page, headers);
  const route = '**/api/rules/history-suggestions';
  await page.route(route, (request) => request.fulfill({ status: 503 }), { times: 1 });
  await page.route(route, (request) => request.fulfill({ json: [] }), { times: 1 });
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await page.getByRole('link', { name: 'Organise', exact: true }).click();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  const find = page.getByRole('button', { name: 'Find rule suggestions', exact: true });
  const suggestions = page.getByRole('region', { name: 'Rule suggestions from history' });
  await expect(suggestions).toHaveCount(0);
  await find.click();
  await expect(suggestions).toContainText('No repeated descriptions or shared phrases');
  await find.click();
  const retry = page.getByRole('button', { name: 'Retry rule suggestions', exact: true });
  await expect(retry).toBeVisible();
  const post = async (path: string, data: object) => {
    const response = await page.request.post(path, {
      headers: { ...headers, ...(await revisionHeaders(page, path)) },
      data,
    });
    expect(response.ok(), await response.text()).toBe(true);
    return response.status() === 204 ? undefined : await response.json();
  };
  const category = await post('/api/classification', {
    kind: 'category',
    name: 'History scan groceries',
    color: 'sage',
  });
  const otherCategory = await post('/api/classification', {
    kind: 'category',
    name: 'History scan existing',
    color: 'blue',
  });
  await post('/api/imports/commit', {
    csv: 'date,description,amount,external_id\n2026-03-01,West Ring Market 771,-4,scan-fixture\n',
  });
  for (const [description, date] of [
    ['POS West Ring Market 115', '2026-03-06'],
    ['West Ring Market 222', '2026-03-07'],
    ['Birch Lane Supermarket', '2026-03-08'],
    ['Birch Lane Supermarket', '2026-03-09'],
    ['Birch Lane Supermarket', '2026-03-10'],
  ]) {
    const entry = await post('/api/transactions', {
      description,
      date,
      kind: 'expense',
      amount: '7',
    });
    if (date === '2026-03-07') {
      await post('/api/transactions/classify', {
        ids: [entry.id],
        action: 'set_category',
        category_id: category.id,
      });
    }
    if (date === '2026-03-10') {
      await post('/api/transactions/classify', {
        ids: [entry.id],
        action: 'set_category',
        category_id: otherCategory.id,
      });
    }
  }
  await post('/api/rules', {
    name: 'Birch Lane fixture',
    operator: 'equals',
    pattern: 'Birch Lane Supermarket',
    category_id: category.id,
    enabled: true,
  });
  await page.reload();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  let finishScan!: () => void;
  const release = new Promise<void>((resolve) => (finishScan = resolve));
  await page.route(
    route,
    async (request) => {
      await release;
      await request.continue();
    },
    { times: 1 },
  );
  await find.click();
  await expect(page.getByText('Finding rule suggestions…')).toBeVisible();
  finishScan();
  const market = suggestions
    .getByRole('listitem')
    .filter({ has: page.getByRole('heading', { name: /^WEST RING MARKET/ }) });
  const draft = market.getByRole('button', {
    name: 'Edit draft for west ring market',
    exact: true,
  });
  const covered = suggestions.getByRole('button', {
    name: 'Preview history for birch lane supermarket',
    exact: true,
  });
  await expect(market).toContainText('2 uncategorized entries');
  await expect(market).toContainText('3 matches in total');
  await expect(market).toContainText('History scan groceries');
  await expect(covered).toBeVisible();
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await suggestions.screenshot({ path: info.outputPath('history-rule-suggestions.png') });

  const countRules = async () => (await (await page.request.get('/api/rules')).json()).rules.length;
  const originalCount = await countRules();
  const editor = page.getByRole('region', { name: 'New rule', exact: true });
  await draft.click();
  await expect(covered).toBeDisabled();
  await editor.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(draft).toBeFocused();
  expect(await countRules()).toBe(originalCount);
  await draft.click();
  await expect(editor.getByLabel('Description text to match')).toHaveValue('west ring market');
  await editor.getByRole('button', { name: 'Preview matching entries', exact: true }).click();
  const matching = editor.getByRole('region', { name: 'Matching entries' });
  await expect(matching).toContainText('3 matching entries');
  await expect(matching).toContainText('2 uncategorized entries');
  await expect(matching).toContainText('West Ring Market 771');
  await expect(matching).toContainText('POS West Ring Market 115');
  await editor.getByRole('button', { name: 'Save rule', exact: true }).click();
  await expect(editor).toBeHidden();
  await expect(find).toBeFocused();
  expect(await countRules()).toBe(originalCount + 1);
  await find.click();
  await expect(market).toContainText('2 uncategorized entries');
  await covered.click();
  const apply = page.getByRole('region', { name: 'Apply rule to history' });
  await expect(apply.getByRole('heading')).toBeFocused();
  await expect(apply).toContainText('2 entries would change');
  await apply.getByRole('button', { name: 'Apply to 2 existing entries', exact: true }).click();
  await expect(apply).toBeHidden();
  await find.click();
  await expect(market).toBeVisible();
  await expect(covered).toHaveCount(0);
  const { entries } = await (
    await page.request.get('/api/entries?q=Birch%20Lane%20Supermarket')
  ).json();
  expect(entries.map((entry: { category: { id: string } }) => entry.category.id)).toEqual([
    otherCategory.id,
    category.id,
    category.id,
  ]);
});

test('local rules preview, suggest, preserve edits and pause after counted deletion', async ({
  page,
}, info) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const token = (await (await page.request.get('/api/session')).json()).csrf_token;
  const headers = { 'X-CSRF-Token': token };
  await clearTransactions(page, headers);
  expect(
    (
      await page.request.post('/api/transactions', {
        headers,
        data: {
          description: 'Coffee fixture',
          date: '2026-11-01',
          kind: 'expense',
          amount: '8.40',
        },
      })
    ).ok(),
  ).toBeTruthy();
  await page.reload();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await page.getByRole('link', { name: 'Organise', exact: true }).click();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  await page.getByRole('button', { name: '+ New rule', exact: true }).click();
  const editor = page.getByRole('region', { name: 'New rule', exact: true });
  await editor.getByLabel('Rule name', { exact: true }).fill('Coffee rule fixture');
  await editor
    .getByRole('combobox', { name: 'Match condition', exact: true })
    .selectOption('contains_word');
  await editor.getByLabel('Description text to match', { exact: true }).fill('coffee');
  await expect(editor.getByRole('button', { name: 'Preview matching entries' })).toBeDisabled();
  const categoryAction = editor.getByRole('button', { name: /Change category for this rule/ });
  await expect(categoryAction).toHaveAccessibleName(/Leave category unchanged/);
  await categoryAction.click();
  await editor.getByLabel('Find or create a category').fill('Rule food fixture');
  await editor.getByRole('button', { name: 'Create “Rule food fixture”', exact: true }).click();
  await expect(categoryAction).toHaveAccessibleName(/Rule food fixture/);
  await editor.getByRole('button', { name: 'Add labels to this rule', exact: true }).click();
  await editor.getByLabel('Find or create a label').fill('Rule optional fixture');
  await editor.getByRole('button', { name: 'Create “Rule optional fixture”', exact: true }).click();
  await expect(
    editor.getByRole('button', { name: 'Remove label Rule optional fixture' }),
  ).toBeVisible();
  await editor.getByRole('button', { name: 'Done', exact: true }).click();
  await editor.getByRole('button', { name: 'Preview matching entries', exact: true }).click();
  await expect(editor.getByRole('region', { name: 'Matching entries' })).toContainText(
    '1 matching entry',
  );
  await editor.screenshot({ path: `test-results/rule-editor-${info.project.name}.png` });
  await editor.getByRole('button', { name: 'Save rule', exact: true }).click();
  await expect(editor).not.toBeVisible();
  await page.getByRole('link', { name: 'Overview', exact: true }).click();
  await page.getByRole('button', { name: 'Add transaction', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  await dialog.getByLabel('Description', { exact: true }).fill('Coffee from rule');
  await expect(dialog.getByRole('region', { name: 'Rule suggestions' })).toBeVisible();
  await dialog
    .getByRole('button', { name: 'Use suggestions for untouched fields', exact: true })
    .click();
  await expect(
    dialog.getByRole('button', { name: /Change category.*Rule food fixture/ }),
  ).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Remove label Rule optional fixture' }),
  ).toBeAttached();
  await dialog.getByRole('button', { name: 'Close transaction', exact: true }).click();
  await dialog.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger', exact: true })
    .click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('radio', { name: 'Custom', exact: true }).check();
  const row = page
    .getByRole('list', { name: 'Recorded entries' })
    .getByRole('listitem')
    .filter({ hasText: 'Coffee fixture' });
  const select = row.getByRole('checkbox', { name: 'Select Coffee fixture', exact: true });
  const createRule = page.getByRole('button', {
    name: 'Create rule from this entry…',
    exact: true,
  });
  const apply = page.getByRole('button', { name: 'Apply to 1 entry', exact: true });
  await select.check();
  await page.getByRole('button', { name: 'Set category', exact: true }).click();
  const setCategory = page.getByRole('dialog', { name: 'Set category', exact: true });
  await expect(setCategory).toHaveAccessibleDescription(
    'Applies to 1 selected entry on this page.',
  );
  await expect(apply).toBeDisabled();
  await setCategory
    .getByRole('combobox', { name: 'Category', exact: true })
    .selectOption({ label: 'Rule food fixture' });
  await apply.click();
  await expect(
    row.getByRole('button', { name: /Change category.*Rule food fixture/ }),
  ).toBeVisible();
  await expect(select).not.toBeChecked();

  await select.check();
  await expect(page.getByRole('button', { name: 'Remove labels', exact: true })).toBeDisabled();
  await page.getByRole('button', { name: 'Add labels', exact: true }).click();
  const addLabels = page.getByRole('dialog', { name: 'Add labels', exact: true });
  await addLabels.getByRole('checkbox', { name: 'Rule optional fixture', exact: true }).check();
  await page.screenshot({ path: info.outputPath('bulk-labels.png') });
  await apply.click();
  await expect(
    row.getByRole('button', { name: 'Remove label Rule optional fixture' }),
  ).toBeAttached();
  await expect(select).not.toBeChecked();

  await select.check();
  await page.getByRole('button', { name: 'Remove labels', exact: true }).click();
  const removeLabels = page.getByRole('dialog', { name: 'Remove labels', exact: true });
  await expect(removeLabels.getByRole('checkbox')).toHaveCount(1);
  await removeLabels.getByRole('checkbox', { name: 'Rule optional fixture', exact: true }).check();
  await apply.click();
  await expect(row.getByRole('button', { name: 'Remove label Rule optional fixture' })).toHaveCount(
    0,
  );
  await expect(select).not.toBeChecked();

  await select.check();
  await page.getByRole('button', { name: 'Create rule from this entry…', exact: true }).click();
  const fromEntry = page.getByRole('dialog', { name: 'Create labeling rule' });
  await expect(fromEntry.getByLabel('Description text to match', { exact: true })).toHaveValue(
    'Coffee fixture',
  );
  await expect(
    fromEntry.getByRole('combobox', { name: 'Match condition', exact: true }),
  ).toHaveValue('equals');
  await expect(
    fromEntry.getByRole('button', { name: /Change category for this rule/ }),
  ).toHaveAccessibleName(/Rule food fixture/);
  await fromEntry.getByRole('button', { name: 'Cancel', exact: true }).click();
  await expect(createRule).toBeFocused();
  await page.getByRole('button', { name: 'Create rule from this entry…', exact: true }).click();
  await fromEntry.getByLabel('Rule name', { exact: true }).fill('Coffee from ledger fixture');
  await fromEntry.getByRole('button', { name: /Change category for this rule/ }).click();
  await fromEntry.getByLabel('Find or create a category').fill('Rule modal category');
  await fromEntry
    .getByRole('button', { name: 'Create “Rule modal category”', exact: true })
    .click();
  await fromEntry.getByRole('button', { name: 'Add labels to this rule', exact: true }).click();
  await fromEntry.getByLabel('Find or create a label').fill('Rule modal label');
  await fromEntry.getByRole('button', { name: 'Create “Rule modal label”', exact: true }).click();
  await fromEntry.getByRole('button', { name: 'Done', exact: true }).click();
  await fromEntry
    .getByRole('combobox', { name: 'Rule status', exact: true })
    .selectOption({ label: 'Paused' });
  await page.screenshot({ path: info.outputPath('new-rule-dialog.png') });
  await fromEntry.getByRole('button', { name: 'Save rule', exact: true }).click();
  await expect(fromEntry).not.toBeVisible();

  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await page.getByRole('link', { name: 'Organise', exact: true }).click();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  const pausedRule = page.getByRole('listitem').filter({ hasText: 'Coffee from ledger fixture' });
  await expect(
    pausedRule.getByRole('checkbox', { name: 'Paused Coffee from ledger fixture' }),
  ).not.toBeChecked();
  await expect(pausedRule).toContainText('Rule modal category');
  await expect(pausedRule).toContainText('Rule modal label');
  await page
    .getByRole('button', { name: 'Preview history Coffee rule fixture', exact: true })
    .click();
  const history = page.getByRole('region', { name: 'Apply rule to history' });
  await expect(history).toContainText('1 entries would change');
  await history.getByRole('button', { name: 'Apply to 1 existing entries', exact: true }).click();
  await expect(history).not.toBeVisible();
  await page.getByRole('button', { name: 'Labels', exact: true }).click();
  await page.getByRole('button', { name: 'Delete Rule optional fixture', exact: true }).click();
  const warning = page.getByRole('alert');
  await expect(warning).toContainText('affects 1 entries');
  await expect(warning).toContainText('1 affected rules');
  await warning.getByRole('button', { name: 'Cancel', exact: true }).click();
  await page.getByRole('button', { name: 'Delete Rule optional fixture', exact: true }).click();
  await page.getByRole('button', { name: 'Delete label', exact: true }).click();
  await page.getByRole('button', { name: 'Rules', exact: true }).click();
  await expect(
    page.getByRole('checkbox', { name: 'Paused Coffee rule fixture', exact: true }),
  ).not.toBeChecked();
  expect((await (await page.request.get('/api/entries')).json()).totals.spending_cents).toBe('840');
  expect(errors).toEqual([]);
});
