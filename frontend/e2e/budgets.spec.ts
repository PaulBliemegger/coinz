import { revisionHeaders } from './revisions.ts';
import { expect, test, type Page } from '@playwright/test';
async function chooseMonth(page: Page, month: string) {
  await page
    .getByRole('group', { name: 'Budget month', exact: true })
    .locator('.month-trigger')
    .click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2026');
  await page
    .getByRole('group', { name: 'Choose budget month', exact: true })
    .getByRole('button', { name: `${month} 2026`, exact: true })
    .click();
}
async function editPlan(page: Page) {
  const income = page.getByRole('button', { name: 'Edit income', exact: true });
  const categories = page.getByRole('button', { name: 'Edit categories', exact: true });
  await income.click();
  await categories.click();
  await expect(page.getByLabel('Savings amount (€)')).toHaveCount(0);
  await page.getByRole('button', { name: 'Edit savings', exact: true }).click();
}
test('budget plans reserve savings, fulfill income once and copy only planning assumptions', async ({
  page,
}, info) => {
  const errors: string[] = [];
  await page.addInitScript(() => Object.defineProperty(crypto, 'randomUUID', { value: undefined }));
  page.on('pageerror', (e) => errors.push(e.message));
  await page.clock.setFixedTime(new Date(2026, 11, 12, 12));
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const r = await page.request.post(`/api${path}`, {
      headers: { ...headers, ...(await revisionHeaders(page, path)) },
      data,
    });
    expect(r.ok()).toBeTruthy();
    return r.status() === 204 ? undefined : r.json();
  }
  for (;;) {
    const rows = await (await page.request.get('/api/entries?page_size=100')).json();
    if (!rows.entries.length) break;
    await post('/transactions/bulk-delete', { ids: rows.entries.map((r: { id: string }) => r.id) });
  }
  const food = await post('/classification', {
    kind: 'category',
    name: 'Budget food fixture',
    color: 'sage',
  });
  const zero = await post('/classification', {
    kind: 'category',
    name: 'Budget zero fixture',
    color: 'blue',
  });
  const salary = await post('/transactions', {
    date: '2026-11-10',
    kind: 'income',
    amount: '1000',
    description: 'Budget salary fixture',
  });
  for (const [amount, category] of [
    ['100', food.id],
    ['10', zero.id],
    ['50', null],
  ]) {
    const e = await post('/transactions', {
      date: '2026-11-11',
      kind: 'expense',
      amount,
      description: 'Budget expense fixture',
    });
    if (category)
      await post('/transactions/classify', {
        ids: [e.id],
        action: 'set_category',
        category_id: category,
      });
  }
  await page.getByRole('link', { name: 'Budget', exact: true }).click();
  await chooseMonth(page, 'November');
  await expect(page.getByRole('heading', { name: 'November 2026 plan' })).toBeVisible();
  const bar = page.locator('.plan-bar');
  const save = bar.getByRole('button', { name: 'Save plan', exact: true });
  const cancel = bar.getByRole('button', { name: 'Cancel', exact: true });
  const keep = page.getByRole('button', { name: 'Keep editing', exact: true });
  const discard = page.getByRole('button', { name: 'Discard changes', exact: true });
  const foodTarget = page.getByLabel('Budget food fixture budget (€)', { exact: true });
  await page.getByRole('button', { name: 'Edit income', exact: true }).click();
  await expect(foodTarget).toHaveCount(0);
  await page.getByRole('button', { name: 'Edit categories', exact: true }).click();
  await expect(save).toBeDisabled();
  await page.getByLabel('Recorded through', { exact: true }).fill('24.11.2026');
  await page.getByLabel('Recorded through', { exact: true }).press('Tab');
  await editPlan(page);
  await expect(page.getByLabel('Budget food fixture budget (€)', { exact: true })).toHaveValue('');
  await page.getByLabel('Savings amount (€)', { exact: true }).fill('300');
  await page.getByLabel('Budget food fixture budget (€)', { exact: true }).fill('300');
  await page.getByLabel('Budget zero fixture budget (€)', { exact: true }).fill('0');
  await page.getByRole('button', { name: 'Add expected income', exact: true }).click();
  const income = page.locator('.expected-income-item');
  await expect(income.nth(0).getByLabel('Income name', { exact: true })).toBeFocused();
  await income.nth(0).getByLabel('Income name', { exact: true }).fill('Salary');
  await income.nth(0).getByLabel('Expected amount (€)', { exact: true }).fill('2400');
  await income.nth(0).getByText('Choose recorded income (0 linked)', { exact: true }).click();
  await income
    .nth(0)
    .getByRole('checkbox', { name: /Budget salary fixture/ })
    .check();
  await page.getByRole('button', { name: 'Add expected income', exact: true }).click();
  await expect(income.nth(1).getByLabel('Income name', { exact: true })).toBeFocused();
  await income.nth(1).getByLabel('Income name', { exact: true }).fill('Freelance');
  await income.nth(1).getByLabel('Expected amount (€)', { exact: true }).fill('200');
  await income.nth(1).getByText('Choose recorded income (0 linked)', { exact: true }).click();
  await expect(
    income.nth(1).getByRole('checkbox', { name: /Budget salary fixture/ }),
  ).toBeDisabled();
  await save.click();
  await expect(page.getByRole('status').filter({ hasText: 'Budget saved.' })).toBeVisible();
  await expect(page.getByText('€2,000.00 left to allocate', { exact: true })).toBeVisible();
  const sectionOrder = await page
    .locator('.budget-form > section')
    .evaluateAll((sections) => sections.map((section) => section.getAttribute('aria-labelledby')));
  expect(sectionOrder).toEqual([
    'budget-income-heading',
    'budget-savings-heading',
    'budget-categories-heading',
  ]);
  await page.screenshot({ path: info.outputPath('budget-saved.png'), fullPage: true });
  await editPlan(page);
  await expect(income.nth(0).locator('.receipt-totals')).toHaveText(
    '€1,000.00 received · €1,400.00 still expected',
  );
  await expect(income.nth(0).getByRole('list', { name: 'Linked receipts' })).toContainText(
    'Budget salary fixture',
  );
  await expect(page.locator('.budget-cards').getByText('€540.00', { exact: true })).toBeVisible();
  await expect(page.locator('.budget-cards').getByText('€2,140.00', { exact: true })).toBeVisible();
  await expect(page.getByLabel('Budget zero fixture budget (€)', { exact: true })).toHaveValue(
    '0.00',
  );
  await page.screenshot({ path: info.outputPath('budget-month.png'), fullPage: true });
  await page.emulateMedia({ colorScheme: 'dark' });
  const paper = await page.evaluate(
    () =>
      getComputedStyle(document.querySelector('nav[aria-label="Main navigation"]')!)
        .backgroundColor,
  );
  for (const selector of ['.savings-section', '.saved-summary', '.budget-category-list']) {
    await expect(page.locator(selector)).toHaveCSS('background-color', paper);
  }
  await expect(income.first()).toHaveCSS('background-color', paper);
  await page.screenshot({ path: info.outputPath('budget-month-dark.png'), fullPage: true });
  await page.emulateMedia({ colorScheme: 'light' });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(
    true,
  );

  await foodTarget.fill('333');
  await income.nth(0).getByLabel('Expected amount (€)').fill('2500');
  await income.nth(0).getByRole('button', { name: 'Unlink Budget salary fixture' }).click();
  await expect(bar.getByRole('status')).toHaveText('Unsaved changes');
  await expect(income.nth(0).getByRole('list', { name: 'Linked receipts' })).toHaveCount(0);
  await page.getByRole('link', { name: 'Overview', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  await page.getByRole('link', { name: 'Budget', exact: true }).click();
  await expect(foodTarget).toHaveValue('333');
  await page.screenshot({ path: info.outputPath('budget-resumed-draft.png'), fullPage: true });
  await expect(income.nth(0).getByLabel('Expected amount (€)')).toHaveValue('2500');
  await expect(save).toBeEnabled();
  await expect(cancel).toBeEnabled();
  await save.click();
  await expect(page.getByRole('status').filter({ hasText: 'Budget saved.' })).toBeVisible();
  await editPlan(page);
  await foodTarget.fill('350');
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger', exact: true })
    .click();
  await page.getByRole('link', { name: 'Budget', exact: true }).click();
  await expect(foodTarget).toHaveValue('350');
  await cancel.click();
  await discard.click();
  await editPlan(page);
  await expect(foodTarget).toHaveValue('333.00');
  // Return to the original assumptions for the remaining receipt and copy cases.
  await foodTarget.fill('300');
  await income.nth(0).getByLabel('Expected amount (€)').fill('2400');
  await income.nth(0).getByText('Choose recorded income (0 linked)', { exact: true }).click();
  await income
    .nth(0)
    .getByRole('checkbox', { name: /Budget salary fixture/ })
    .check();
  await save.click();
  await expect(page.getByRole('status').filter({ hasText: 'Budget saved.' })).toBeVisible();
  await editPlan(page);
  await foodTarget.fill('333');
  await chooseMonth(page, 'December');
  const discardDialog = page.getByRole('dialog', { name: 'Discard unsaved changes?' });
  await expect(discardDialog).toContainText('November 2026');
  await expect(keep).toBeFocused();
  await discardDialog.screenshot({ path: info.outputPath('budget-discard.png') });
  await keep.click();
  await expect(foodTarget).toHaveValue('333');
  await cancel.click();
  await discard.click();
  await editPlan(page);
  await expect(foodTarget).toHaveValue('300.00');
  await expect(income.nth(0).getByLabel('Expected amount (€)')).toHaveValue('2400.00');
  await expect(income.nth(0).getByRole('list', { name: 'Linked receipts' })).toContainText(
    'Budget salary fixture',
  );
  await expect(save).toBeDisabled();

  await income.nth(0).getByLabel('Nothing more expected for this item').check();
  await save.click();
  await editPlan(page);
  await expect(save).toBeDisabled();
  await expect(page.locator('.budget-cards').getByText('€740.00', { exact: true })).toBeVisible();

  const moved = await page.request.patch(`/api/transactions/${salary.id}`, {
    headers: { ...headers, ...(await revisionHeaders(page, '/transactions/edit')) },
    data: { field: 'date', value: '2026-12-10' },
  });
  expect(moved.ok(), await moved.text()).toBeTruthy();
  await page.goto('/budgets?month=2026-11');
  await expect(income.nth(0)).toContainText('A linked entry changed');
  await editPlan(page);
  await foodTarget.fill('305');
  await save.click();
  await expect(page.getByRole('alert')).toContainText(
    'Choose an owned income entry from this calendar month',
  );
  await expect(foodTarget).toHaveValue('305');
  await income.nth(0).getByRole('button', { name: 'Unlink unavailable receipt' }).click();
  await save.click();
  await expect(page.getByRole('status').filter({ hasText: 'Budget saved.' })).toBeVisible();
  await editPlan(page);
  const november = await (await page.request.get('/api/budgets/2026-11?as_of=2026-12-12')).json();
  expect(november.income[0].transaction_ids).toEqual([]);
  expect(november.recorded_income_cents).toBe('0');

  await foodTarget.fill('400');
  await chooseMonth(page, 'December');
  await discard.click();
  await expect(page.getByRole('heading', { name: 'December 2026 plan' })).toBeVisible();
  await editPlan(page);
  await foodTarget.fill('999');
  await page.getByText("Copy another month's plan", { exact: true }).click();
  await expect(page.getByRole('group', { name: 'Copy from month', exact: true })).toContainText(
    'November 2026',
  );
  await page
    .getByRole('group', { name: 'Copy from month', exact: true })
    .locator('.month-trigger')
    .click();
  await page
    .getByRole('group', { name: 'Choose copy from month', exact: true })
    .getByRole('button', { name: 'October 2026', exact: true })
    .click();
  await page
    .getByRole('group', { name: 'Copy from month', exact: true })
    .locator('.month-trigger')
    .click();
  await page
    .getByRole('group', { name: 'Choose copy from month', exact: true })
    .getByRole('button', { name: 'November 2026', exact: true })
    .click();
  const copy = page.getByRole('button', { name: 'Copy plan', exact: true });
  await copy.click();
  await keep.click();
  await expect(foodTarget).toHaveValue('999');
  await copy.click();
  await discard.click();
  await expect(income.nth(0).getByLabel('Nothing more expected for this item')).not.toBeChecked();
  await expect(income.nth(0)).toContainText('0 linked');
  await expect(page.getByLabel('Budget food fixture budget (€)', { exact: true })).toHaveValue(
    '305.00',
  );
  await save.click();
  await expect(page.getByRole('status').filter({ hasText: 'Budget saved.' })).toBeVisible();
  await editPlan(page);
  const copied = await (await page.request.get('/api/budgets/2026-12?as_of=2026-11-24')).json();
  expect(copied.income[0].transaction_ids).toEqual([]);
  expect(copied.income[0].received_cents).toBe('0');
  expect(copied.pending_income_cents).toBe('260000');
  expect(
    copied.categories.find((row: { category: { id: string } }) => row.category.id === food.id)
      .budget_cents,
  ).toBe('30500');
  expect(errors).toEqual([]);
});

test('allocation precedes 40 targets and keeps the saved basis while editing', async ({
  page,
}, info) => {
  await page.goto('/');
  const username = info.project.name + '-long-plan';
  await page.getByLabel('Username', { exact: true }).fill(username);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  await page.goto('/budgets?month=2026-03');
  const allocation = page.getByRole('region', { name: 'Monthly allocation' });
  await expect(allocation).toContainText('Expected income not set');
  await expect(page.locator('.budget-category-row')).toHaveCount(40);
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const saved = await page.request.put('/api/budgets/2026-03', {
    headers,
    data: {
      revision: 0,
      savings: '100',
      categories: [{ category_id: username + '1', amount: '600' }],
      income: [{ name: 'Salary', amount: '500', complete: false, transaction_ids: [] }],
    },
  });
  expect(saved.ok()).toBeTruthy();
  await page.reload();
  await expect(allocation).toContainText('€200.00 more allocated');
  expect((await allocation.boundingBox())!.y).toBeLessThan(
    (await page.locator('.budget-category-row').first().boundingBox())!.y,
  );
  await page.screenshot({ path: info.outputPath('allocation.png') });
  await page.getByRole('button', { name: 'Edit savings' }).click();
  await page.getByLabel('Savings amount (€)').fill('10');
  await expect(allocation).toContainText('Draft changes excluded');
  await expect(allocation).toContainText('€100.00');
});
