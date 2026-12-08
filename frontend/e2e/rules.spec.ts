import { expect, test } from '@playwright/test';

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
  for (;;) {
    const data = await (await page.request.get('/api/entries?page_size=100')).json();
    if (!data.entries.length) break;
    expect(
      (
        await page.request.post('/api/transactions/bulk-delete', {
          headers,
          data: { ids: data.entries.map((e: { id: string }) => e.id) },
        })
      ).ok(),
    ).toBeTruthy();
  }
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
    .getByRole('link', { name: 'Transactions' })
    .click();
  await page.getByRole('link', { name: 'Categories, labels & rules', exact: true }).click();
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
  await page.getByRole('button', { name: '+ Add transaction', exact: true }).click();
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
  await page.getByRole('link', { name: 'Transactions', exact: true }).click();
  await page.getByRole('radio', { name: 'Custom', exact: true }).check();
  const row = page
    .getByRole('list', { name: 'Recorded entries' })
    .getByRole('listitem')
    .filter({ hasText: 'Coffee fixture' });
  const select = row.getByRole('checkbox', { name: 'Select Coffee fixture', exact: true });
  const actions = page.locator('summary').filter({ hasText: /^Actions/ });
  const apply = page.getByRole('button', { name: 'Apply to 1 entry', exact: true });
  await select.check();
  await actions.click();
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
  await actions.click();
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
  await actions.click();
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
  await actions.click();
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
  await expect(actions).toBeFocused();
  await actions.click();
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
    .getByRole('link', { name: 'Transactions' })
    .click();
  await page.getByRole('link', { name: 'Categories, labels & rules', exact: true }).click();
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
