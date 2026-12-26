import { revisionHeaders } from './revisions.ts';
import { expect, test, type Page, type Locator } from '@playwright/test';

async function login(page: Page, username: string) {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(username);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
}
async function csrf(page: Page) {
  return (await (await page.request.get('/api/session')).json()).csrf_token as string;
}
async function clean(page: Page) {
  const token = await csrf(page);
  for (;;) {
    const data = await (await page.request.get('/api/entries?page_size=100')).json();
    if (!data.entries.length) break;
    const response = await page.request.post('/api/transactions/bulk-delete', {
      headers: {
        'X-CSRF-Token': token,
        ...(await revisionHeaders(page, '/transactions/bulk-delete')),
      },
      data: { ids: data.entries.map((entry: { id: string }) => entry.id) },
    });
    expect(response.ok()).toBeTruthy();
  }
  await page.reload();
}
async function add(
  page: Page,
  description: string,
  amount: string,
  date: string,
  kind = 'Expense',
) {
  await page.getByRole('button', { name: 'Add transaction', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  await dialog.getByRole('radio', { name: kind, exact: true }).check();
  await dialog.getByLabel('Amount').fill(amount);
  await dialog.getByLabel('Description').fill(description);
  await dialog.getByLabel('Date', { exact: true }).fill(date.split('-').reverse().join('.'));
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).not.toBeVisible();
}
async function reviewExample(dialog: Locator) {
  const picker = dialog.getByLabel('Import profile', { exact: true });
  await expect(picker).toBeEnabled();
  if (
    await picker
      .locator('option')
      .filter({ hasText: /^Browser example$/ })
      .count()
  ) {
    await picker.selectOption({ label: 'Browser example' });
    await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  } else {
    await picker.selectOption('');
    await dialog.getByRole('button', { name: 'Map columns', exact: true }).click();
    for (const field of ['date', 'amount', 'description']) {
      await dialog
        .getByRole('columnheader')
        .filter({ hasText: new RegExp(`^${field}\\b`) })
        .getByRole('button')
        .click();
    }
    await dialog.getByLabel('External transaction ID (optional)').selectOption('external_id');
    await dialog.getByLabel('Profile name', { exact: true }).fill('Browser example');
    await dialog.getByRole('button', { name: 'Save profile & review', exact: true }).click();
  }
  await expect(
    dialog.getByRole('heading', { name: /^Review (?:1 entry|(?:[2-9]|\d{2,}) entries)$/ }),
  ).toBeVisible();
}

async function importFile(page: Page, name: string, csv: string, sourceName: string) {
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  const dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByText('Optional source', { exact: true }).click();
  await dialog.getByRole('button', { name: '+ New source', exact: true }).click();
  await dialog.getByLabel('New source name').fill(sourceName);
  await dialog.getByRole('button', { name: 'Create import source', exact: true }).click();
  await dialog
    .getByLabel('CSV file')
    .setInputFiles({ name, mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await reviewExample(dialog);
  return dialog;
}

test('the login headline stays put while entering credentials', async ({ page }, info) => {
  await page.goto('/');
  const headline = page.getByRole('heading', { level: 1 });
  await expect(headline).toHaveText(/\S/);
  const logo = page.locator('.welcome .coin-mark');
  await expect(logo).toBeVisible();
  await expect
    .poll(() => logo.evaluate((image: HTMLImageElement) => image.naturalWidth))
    .toBeGreaterThan(0);
  const initial = await headline.innerText();
  await page.getByLabel('Username', { exact: true }).fill('sample');
  await expect(headline).toHaveText(initial);
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(
    true,
  );
  await page.screenshot({ path: info.outputPath('login.png'), fullPage: true });
});

test('navigation keeps the signed-in shell mounted while destination data loads', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await expect(page.getByRole('main')).toHaveAttribute('aria-busy', 'false');
  await expect(page.getByTestId('spending')).toBeVisible();
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  const originalNav = await nav.elementHandle();
  const bootstrapPaths = new Set(['/api/session', '/api/sources', '/api/classification']);
  const bootstrapRequests: string[] = [];
  page.on('request', (request) => {
    const path = new URL(request.url()).pathname;
    if (bootstrapPaths.has(path)) bootstrapRequests.push(path);
  });

  let releaseEntries!: () => void;
  const entriesReady = new Promise<void>((resolve) => (releaseEntries = resolve));
  await page.route(
    '**/api/entries?page=**',
    async (route) => {
      await entriesReady;
      await route.continue();
    },
    { times: 1 },
  );
  try {
    await nav.getByRole('link', { name: 'Ledger' }).click();
    await expect(
      page.getByRole('status').filter({ hasText: 'Finding the paper trail' }),
    ).toBeVisible();
    await expect(nav.getByRole('link', { name: 'Ledger' })).toHaveAttribute('aria-current', 'page');
    expect(await originalNav.evaluate((element) => element.isConnected)).toBe(true);
    await page.screenshot({ path: info.outputPath('navigation-loading.png') });
  } finally {
    releaseEntries();
  }

  await expect(page.getByRole('heading', { name: 'The entries' })).toBeVisible();
  await nav.getByRole('link', { name: 'Budget' }).click();
  await expect(page.getByRole('heading', { name: 'Make room for what matters.' })).toBeVisible();
  await page.goBack();
  await expect(page.getByRole('heading', { name: 'Ledger' })).toBeVisible();
  await page.goBack();
  await expect(page.getByTestId('spending')).toBeVisible();
  await page.goForward();
  await expect(page.getByRole('heading', { name: 'Ledger' })).toBeVisible();
  expect(await originalNav.evaluate((element) => element.isConnected)).toBe(true);
  expect(bootstrapRequests).toEqual([]);
});

test('Overview reserves space for the next month’s activity', async ({ page }, info) => {
  await login(page, `${info.project.name}-user`);
  const activity = page.getByRole('region', { name: 'Recorded activity' });
  const spending = activity.getByTestId('spending');
  await expect(page.getByRole('main')).toHaveAttribute('aria-busy', 'false');
  await expect(spending).toBeVisible();

  let releaseReport!: () => void;
  const reportReady = new Promise<void>((resolve) => (releaseReport = resolve));
  await page.route(
    '**/api/dashboard?**',
    async (route) => {
      await reportReady;
      await route.continue();
    },
    { times: 1 },
  );
  let pending;
  try {
    await page.getByRole('button', { name: 'Next month', exact: true }).click();
    await expect(activity).toHaveAttribute('aria-busy', 'true');
    await expect(spending).toHaveCount(0);
    await expect(page.getByText('Loading plan…', { exact: true })).toBeHidden();
    pending = await activity.boundingBox();
    await page.screenshot({ path: info.outputPath('overview-loading.png') });
  } finally {
    releaseReport();
  }
  await expect(activity).toHaveAttribute('aria-busy', 'false');
  await expect(spending).toBeVisible();
  const loaded = await activity.boundingBox();
  expect(pending).not.toBeNull();
  expect(loaded?.y).toBeCloseTo(pending!.y, 0);
  expect(loaded?.height).toBeCloseTo(pending!.height, 0);
  await expect(spending).toHaveCSS('animation-duration', '0.14s');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await expect(spending).toHaveCSS('animation-name', 'none');
  await page.screenshot({ path: info.outputPath('overview-loaded.png') });
});

test('dashboard, entry workspace, exact totals, editing, filters, theme and logout', async ({
  page,
}, info) => {
  const errors: string[] = [];
  page.on('pageerror', (e) => errors.push(e.message));
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await page
    .getByRole('group', { name: 'Overview month', exact: true })
    .locator('.month-trigger')
    .click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2026');
  await page
    .getByRole('group', { name: 'Choose overview month', exact: true })
    .getByRole('button', { name: 'November 2026', exact: true })
    .click();
  const subtitle = page.locator('.page-subtitle');
  const beforeAdd = await subtitle.innerText();
  await add(page, 'Salary', '2000', '2026-11-02', 'Income');
  await add(page, 'A very precise lunch', '12,34', '2026-11-03');
  await expect(subtitle).toHaveText(beforeAdd);
  await expect(page.getByTestId('spending')).toHaveText('€12.34');
  await expect(page.getByTestId('income')).toHaveText('€2,000.00');
  await expect(page.getByRole('heading', { name: 'Latest entries' })).toBeVisible();
  await expect(page.locator('.latest-entries li')).toHaveCount(2);
  await expect(page.locator('.latest-entries li').first()).toHaveCSS(
    'border-bottom-style',
    'solid',
  );
  await page.screenshot({ path: info.outputPath('dashboard-light.png'), fullPage: true });
  await page.getByRole('link', { name: 'View all' }).click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Custom', exact: true })).toBeChecked();
  const salaryRow = page.getByRole('button', { name: 'Edit transaction: Salary', exact: true });
  const salaryPosition = () =>
    salaryRow.evaluate((element) => element.getBoundingClientRect().top + window.scrollY);
  const positionBeforeEditing = await salaryPosition();
  const lunch = page.getByRole('button', {
    name: 'Edit transaction: A very precise lunch',
    exact: true,
  });
  const salaryPencil = await salaryRow.boundingBox();
  const lunchPencil = await lunch.boundingBox();
  if (!salaryPencil || !lunchPencil) throw new Error('Missing ledger pencils');
  expect(salaryPencil.x).toBeCloseTo(lunchPencil.x, 0);
  const editor = page.getByRole('dialog', { name: 'Edit transaction', exact: true });
  await lunch.click();
  await expect(editor).toHaveAccessibleDescription('A very precise lunch');
  await expect(editor.getByRole('heading', { name: 'Edit transaction' })).toBeFocused();
  // Opening the modal makes the ledger inert, so inspect its position directly.
  const row = page.locator('.entry-row').filter({ hasText: 'Salary' });
  expect(
    await row
      .locator('.edit-entry')
      .evaluate((element) => element.getBoundingClientRect().top + window.scrollY),
  ).toBeCloseTo(positionBeforeEditing);
  await page.screenshot({ path: info.outputPath('transaction-editor.png') });
  await editor.getByLabel('Amount (€)', { exact: true }).fill('13.345');
  await editor.getByLabel('Date', { exact: true }).fill('04.11.2026');
  await editor.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(editor.getByRole('alert')).toBeFocused();
  await expect(editor.getByLabel('Date', { exact: true })).toHaveValue('04.11.2026');
  await editor.getByLabel('Amount (€)', { exact: true }).fill('13.34');
  await editor.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(page.getByTestId('spending')).toHaveText('€13.34');
  await expect(lunch).toBeFocused();
  await lunch.click();
  await expect(editor.getByLabel('Date', { exact: true })).toHaveValue('04.11.2026');
  await editor.getByLabel('Amount (€)', { exact: true }).fill('14.00');
  await page.keyboard.press('Escape');
  await expect(editor.getByRole('button', { name: 'Keep editing' })).toBeFocused();
  await editor.getByRole('button', { name: 'Keep editing' }).click();
  await expect(editor.getByLabel('Amount (€)', { exact: true })).toBeFocused();
  await expect(editor.getByLabel('Amount (€)', { exact: true })).toHaveValue('14.00');
  await editor.getByRole('button', { name: 'Close transaction', exact: true }).click();
  await editor.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await expect(lunch).toBeFocused();
  await salaryRow.click();
  await expect(editor).toHaveAccessibleDescription('Salary');
  await expect(editor.getByLabel('Amount (€)', { exact: true })).toHaveValue('2000.00');
  await editor.getByRole('button', { name: 'Close transaction', exact: true }).click();
  await expect(editor).not.toBeVisible();
  await expect(page.getByTestId('spending')).toHaveText('€13.34');
  await page.getByRole('checkbox', { name: 'Select Salary', exact: true }).check();
  await page.getByRole('checkbox', { name: 'Select A very precise lunch', exact: true }).check();
  const deleteBin = page.getByRole('button', { name: 'Delete selected entries', exact: true });
  const rowTop = () =>
    row.evaluate((element) => element.getBoundingClientRect().top + window.scrollY);
  const beforeConfirmation = await rowTop();
  await expect(page.getByRole('button', { name: 'Set category', exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Create rule from this entry…' })).toHaveCount(0);
  expect(await rowTop()).toBeCloseTo(beforeConfirmation);
  await page.screenshot({ path: info.outputPath('bulk-actions.png') });
  await deleteBin.click();
  const bulkConfirmation = page.getByRole('dialog', { name: 'Delete 2 entries?', exact: true });
  await expect(bulkConfirmation.getByRole('button', { name: 'Cancel', exact: true })).toBeFocused();
  expect(await rowTop()).toBeCloseTo(beforeConfirmation);
  await page.screenshot({ path: info.outputPath('bulk-delete-confirmation.png') });
  await page.keyboard.press('Escape');
  await expect(bulkConfirmation).not.toBeVisible();
  await expect(deleteBin).toBeFocused();
  await expect(page.getByText('2 selected', { exact: true })).toBeVisible();
  const currentTab = page
    .getByRole('navigation', { name: 'Transaction views' })
    .locator('a[aria-current=page]');
  await expect(currentTab).toHaveText('Ledger');
  await page.getByLabel('Search descriptions').fill('lunch');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await expect(page.getByTestId('income')).toHaveText('€0.00');
  await page.getByLabel('From', { exact: true }).fill('01.12.2026');
  await expect(page.getByRole('heading', { name: 'No matching descriptions.' })).toBeVisible();
  await expect(currentTab).toHaveText('Ledger');
  await expect(page.getByRole('region', { name: 'Selected entries' })).toHaveCount(0);
  await expect(page.getByText(/Try another search or a wider date range/)).toBeVisible();
  await page.screenshot({ path: info.outputPath('empty-search.png') });
  await page.getByLabel('From', { exact: true }).fill('01.11.2026');
  await page.locator('.user-menu > summary').click();
  await page.getByLabel('Appearance', { exact: true }).selectOption('dark');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  await page.getByLabel('Always show selection controls').check();
  await page.getByRole('button', { name: 'Close settings', exact: true }).click();
  await expect(page.locator('html')).toHaveAttribute('data-appearance', 'dark');
  await page.getByRole('checkbox', { name: 'Select displayed entries', exact: true }).check();
  await deleteBin.click();
  const singleConfirmation = page.getByRole('dialog', { name: 'Delete 1 entry?', exact: true });
  await singleConfirmation.getByRole('button', { name: 'Cancel', exact: true }).click();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  ).toBeTruthy();
  await page.screenshot({ path: info.outputPath('entries-dark.png'), fullPage: true });
  await deleteBin.click();
  await singleConfirmation.getByRole('button', { name: 'Delete 1 entry', exact: true }).click();
  await expect(page.getByTestId('spending')).toHaveText('€0.00');
  await expect(page.getByRole('heading', { name: 'Entries workspace', exact: true })).toBeFocused();
  await page.locator('.user-menu > summary').click();
  await page.getByRole('button', { name: 'Log out', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Log in', exact: true })).toBeVisible();
  expect(errors).toEqual([]);
});

test('overview month picker browses years, supports keys and respects calendar boundaries', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  const navigation = page.getByRole('group', { name: 'Overview month', exact: true });
  const trigger = navigation.locator('.month-trigger');
  const chooser = page.getByRole('group', { name: 'Choose overview month', exact: true });
  await trigger.click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2026');
  await chooser.getByRole('button', { name: 'November 2026', exact: true }).click();
  await expect(trigger).toBeFocused();
  await expect(trigger).toContainText('November 2026');
  await trigger.click();
  await expect(chooser.getByRole('button', { name: 'November 2026', exact: true })).toBeFocused();
  await page.getByRole('button', { name: 'Next year', exact: true }).click();
  await expect(trigger).toContainText('November 2026');
  await expect(
    page
      .getByRole('region', { name: 'Recorded activity' })
      .getByRole('link', { name: /^\d+ entr(?:y|ies)$/ }),
  ).toHaveAttribute('href', '/entries?start=2026-11-01&end=2026-11-30');
  const year = page.getByRole('spinbutton', { name: 'Year', exact: true });
  await year.fill('0');
  await expect(chooser.getByRole('button', { name: 'January', exact: true })).toBeDisabled();
  await expect(chooser.getByRole('status')).toHaveText('Choose a year from 1 to 9999.');
  await year.fill('2026');
  await chooser.getByRole('button', { name: 'November 2026', exact: true }).focus();
  await page.keyboard.press('ArrowRight');
  await expect(chooser.getByRole('button', { name: 'December 2026', exact: true })).toBeFocused();
  await page.keyboard.press('Enter');
  await navigation.getByRole('button', { name: 'Next month', exact: true }).click();
  await expect(trigger).toContainText('January 2027');
  await expect(navigation.getByRole('button', { name: 'Next month', exact: true })).toBeFocused();
  await navigation.getByRole('button', { name: 'Previous month', exact: true }).click();
  await expect(trigger).toContainText('December 2026');
  await trigger.click();
  await page.keyboard.press('Escape');
  await expect(chooser).not.toBeVisible();
  await expect(trigger).toBeFocused();
  await trigger.click();
  await page.getByRole('heading', { name: 'The bigger picture.' }).click();
  await expect(chooser).not.toBeVisible();
  await trigger.click();
  await year.fill('1');
  await expect(chooser.getByRole('button', { name: 'Previous year', exact: true })).toBeDisabled();
  await chooser.getByRole('button', { name: 'January 1', exact: true }).click();
  await expect(
    navigation.getByRole('button', { name: 'Previous month', exact: true }),
  ).toBeDisabled();
  await trigger.click();
  await year.fill('9999');
  await expect(chooser.getByRole('button', { name: 'Next year', exact: true })).toBeDisabled();
  await chooser.getByRole('button', { name: 'December 9999', exact: true }).click();
  await expect(navigation.getByRole('button', { name: 'Next month', exact: true })).toBeDisabled();
  await trigger.click();
  await chooser.getByRole('button', { name: 'This month', exact: true }).click();
  const current = await page.evaluate(() =>
    new Intl.DateTimeFormat('en', { month: 'long', year: 'numeric' }).format(new Date()),
  );
  await expect(trigger).toContainText(current);
  await trigger.click();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  ).toBeTruthy();
  await page.screenshot({ path: info.outputPath('month-picker.png'), fullPage: true });
  await chooser.getByRole('button', { name: 'Close', exact: true }).click();
  await expect(trigger).toBeFocused();
});

test('CSV subset, repeat preview, history removal and protected edits across pages', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  const csv =
    'date,description,amount,external_id\n' +
    Array.from(
      { length: 32 },
      (_, i) =>
        `2026-${i % 2 ? '11' : '10'}-05,Demo purchase ${String(i).padStart(2, '0')},-1,id-${i}\n`,
    ).join('');
  const filename = `synthetic-batch-${info.project.name}.csv`;
  let dialog = await importFile(page, filename, csv, `History ${info.project.name}`);
  await expect(dialog.getByRole('heading', { name: 'Review 32 entries' })).toBeVisible();
  await dialog.getByText('Ready rows · 32 · 32 selected').click();
  const importRow = dialog.locator('.review-row').filter({
    has: page.getByRole('checkbox', { name: 'Include Demo purchase 00', exact: true }),
  });
  const include = importRow.getByRole('checkbox', {
    name: 'Include Demo purchase 00',
    exact: true,
  });
  await expect(importRow).toHaveClass(/selected/);
  await expect(importRow.locator('.selection-circle')).toHaveText('−');
  await importRow.locator('summary').click();
  await expect(include).toBeChecked();
  await importRow.locator('.row-main .muted').click();
  await expect(include).not.toBeChecked();
  await expect(importRow).not.toHaveClass(/\bselected\b/);
  await include.focus();
  await page.keyboard.press('Space');
  await expect(include).toBeChecked();
  await expect(importRow).toHaveClass(/selected/);

  await dialog.getByRole('button', { name: 'Import 32 transactions', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('link', { name: 'View all' }).click();
  await expect(page.getByText('32 matching', { exact: true })).toBeVisible();
  await expect(page.locator('.entry-row')).toHaveCount(25);
  await expect(page.getByTestId('spending')).toHaveText('€32.00');
  await page.getByRole('checkbox', { name: 'Select displayed entries', exact: true }).check();
  await page.getByRole('button', { name: 'Next', exact: true }).click();
  await expect(page.locator('.entry-row')).toHaveCount(7);
  await expect(page.getByRole('button', { name: 'Delete selected entries' })).toHaveCount(0);
  const pagination = page.getByRole('navigation', { name: 'Entries pages' });
  await pagination.getByRole('button', { name: 'First', exact: true }).click();
  await expect(page.locator('.entry-row').first()).toContainText('05.11.2026');
  await pagination.getByRole('button', { name: 'Last', exact: true }).click();
  await expect(page.locator('.entry-row')).toHaveCount(7);
  const sort = page.getByRole('combobox', { name: 'Sort entries' });
  await sort.selectOption('oldest');
  await expect(page.locator('.entry-row').first()).toContainText('05.10.2026');
  await expect(page.getByTestId('spending')).toHaveText('€32.00');
  await sort.selectOption('highest');
  await expect(page.locator('.entry-row').first()).toContainText('05.11.2026');
  await sort.selectOption('newest');
  await expect(page.locator('.entry-row').first()).toContainText('05.11.2026');
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('radio', { name: 'Year', exact: true }).check();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2026');
  await expect(page.getByText('32 matching', { exact: true })).toBeVisible();
  await page
    .getByRole('button', { name: 'Edit transaction: Demo purchase 31', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Edit transaction' })
    .getByLabel('Description', { exact: true })
    .fill('Edited purchase');
  await page.getByRole('button', { name: 'Save changes', exact: true }).click();
  await page
    .getByRole('button', { name: 'Edit transaction: Demo purchase 29', exact: true })
    .click();
  await page
    .getByRole('dialog', { name: 'Edit transaction' })
    .getByLabel('Description', { exact: true })
    .fill('Other edited purchase');
  await page.getByRole('button', { name: 'Save changes', exact: true }).click();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await page.locator('.view-switch').getByRole('link', { name: 'Imports', exact: true }).click();
  await page.getByRole('button', { name: `Review ${filename}`, exact: true }).click();
  await expect(page.getByRole('button', { name: 'Remove 30 entries', exact: true })).toBeVisible();
  await expect(
    page.getByRole('list', { name: 'Entries included in removal' }).locator('li'),
  ).toHaveCount(5);
  await page
    .locator('details')
    .filter({ hasText: 'Edited entries · 2' })
    .locator('summary')
    .click();
  const firstEdited = page.getByRole('checkbox', {
    name: 'Include Edited purchase in removal',
    exact: true,
  });
  const otherEdited = page.getByRole('checkbox', {
    name: 'Include Other edited purchase in removal',
    exact: true,
  });
  await expect(firstEdited).not.toBeChecked();
  await expect(otherEdited).not.toBeChecked();
  const editedRow = page
    .getByRole('list', { name: 'Edited entries', exact: true })
    .locator('li')
    .filter({ has: firstEdited });
  await editedRow.getByText('Edited purchase', { exact: true }).click();
  await expect(firstEdited).toBeChecked();
  await expect(editedRow).toHaveClass(/selected/);
  await expect(editedRow.locator('.selection-circle')).toHaveText('−');
  await expect(page.getByRole('button', { name: 'Remove 31 entries', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Remove 31 entries', exact: true }).click();
  await otherEdited.check();
  await expect(
    page.getByRole('button', { name: 'Confirm removal', exact: true }),
  ).not.toBeVisible();
  await otherEdited.uncheck();
  await page.getByRole('button', { name: 'Remove 31 entries', exact: true }).click();
  await page.screenshot({ path: info.outputPath('import-removal.png'), fullPage: true });
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  ).toBeTruthy();
  await page.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(
    page.getByRole('status').filter({ hasText: /^31 imported entries removed\./ }),
  ).toBeVisible();
  await expect(page.getByRole('button', { name: 'Remove 0 entries', exact: true })).toBeDisabled();
  await page
    .locator('details')
    .filter({ hasText: 'Edited entries · 1' })
    .locator('summary')
    .click();
  await otherEdited.check();
  await page.getByRole('button', { name: 'Remove 1 entry', exact: true }).click();
  await page.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(
    page.getByRole('status').filter({ hasText: /^1 imported entry removed\./ }),
  ).toBeVisible();
  // Deletion releases all evidence so the file can be imported again.
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByText('Optional source', { exact: true }).click();
  await dialog.getByLabel('Import source').selectOption({ label: `History ${info.project.name}` });
  await dialog
    .getByLabel('CSV file')
    .setInputFiles({ name: filename, mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await reviewExample(dialog);
  await expect(
    dialog.getByRole('button', { name: 'Import 32 transactions', exact: true }),
  ).toBeEnabled();
  await dialog
    .getByRole('checkbox', { name: 'Select all eligible additions', exact: true })
    .uncheck();
  await dialog.getByText('Ready rows · 32 · 0 selected').click();
  await dialog.getByRole('checkbox', { name: 'Include Demo purchase 00', exact: true }).check();
  await dialog.getByRole('button', { name: 'Import 1 transaction', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByText('Optional source', { exact: true }).click();
  await dialog.getByLabel('Import source').selectOption({ label: `History ${info.project.name}` });
  await dialog
    .getByLabel('CSV file')
    .setInputFiles({ name: filename, mimeType: 'text/csv', buffer: Buffer.from(csv) });
  await reviewExample(dialog);
  await expect(
    dialog.getByRole('button', { name: 'Import 31 transactions', exact: true }),
  ).toBeEnabled();
  await expect(dialog.getByText('1 already imported · excluded', { exact: true })).toBeVisible();
  await dialog.getByText('1 already imported · excluded', { exact: true }).click();
  const knownRow = dialog.locator('.review-row').filter({
    has: page.getByRole('checkbox', { name: 'Include Demo purchase 00', exact: true }),
  });
  await expect(knownRow.getByRole('checkbox')).toBeDisabled();
  await knownRow.getByRole('heading', { name: 'Demo purchase 00', exact: true }).click();
  await expect(knownRow).not.toHaveClass(/\bselected\b/);
  await expect(
    dialog.getByRole('button', { name: 'Import 31 transactions', exact: true }),
  ).toBeEnabled();

  page.once('dialog', (confirmation) => confirmation.accept());
  await dialog.getByRole('button', { name: 'Close import', exact: true }).click();
});

test('incorrect credentials keep private screens hidden', async ({ page }) => {
  await page.goto('/entries');
  await page.getByLabel('Username', { exact: true }).fill('desktop-user');
  await page.getByLabel('Password', { exact: true }).fill('wrong-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Username or password is incorrect');
  await expect(page.getByRole('navigation', { name: 'Main navigation' })).toHaveCount(0);
});

test('row backgrounds and round selectors toggle without opening the transaction editor', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Selection example', '4.25', '2026-11-03');
  await page.getByRole('link', { name: 'View all' }).click();
  const row = page.locator('.entry-row').filter({
    has: page.getByRole('checkbox', { name: 'Select Selection example', exact: true }),
  });
  const checkbox = row.getByRole('checkbox', { name: 'Select Selection example', exact: true });
  const background = async () => {
    const box = await row.boundingBox();
    if (!box) throw new Error('Missing synthetic entry row');
    await row.click({ position: { x: box.width - 4, y: box.height - 4 } });
  };
  await background();
  await expect(checkbox).toBeChecked();
  await expect(row).toHaveClass(/selected/);
  expect(await row.evaluate((node) => getComputedStyle(node, '::after').content)).toBe('none');
  await expect(row.locator('.selection-circle')).toHaveText('−');
  await expect(page.getByRole('dialog', { name: 'Edit transaction' })).not.toBeVisible();
  await row
    .getByRole('button', { name: 'Edit transaction: Selection example', exact: true })
    .click();
  const editor = page.getByRole('dialog', { name: 'Edit transaction' });
  await expect(editor.getByLabel('Description', { exact: true })).toHaveValue('Selection example');
  await editor.getByRole('button', { name: 'Close transaction', exact: true }).click();
  await expect(checkbox).toBeChecked();
  await checkbox.uncheck();
  await checkbox.focus();
  await page.keyboard.press('Space');
  await expect(checkbox).toBeChecked();
  await page.keyboard.press('Space');
  await expect(checkbox).not.toBeChecked();
  await background();
  await background();
  await background();
  await expect(checkbox).toBeChecked();
  await page.getByRole('button', { name: 'Clear selection', exact: true }).click();
  await expect(checkbox).not.toBeChecked();
  await expect
    .poll(() =>
      row.locator('.selection-highlight').evaluate((node) => getComputedStyle(node).opacity),
    )
    .toBe('0');
  await page.emulateMedia({ reducedMotion: 'reduce' });
  await background();
  await expect(checkbox).toBeChecked();
  expect(
    await row
      .locator('.selection-highlight')
      .evaluate(
        (node) =>
          node
            .getAnimations({ subtree: true })
            .filter((animation) => animation.playState === 'running').length,
      ),
  ).toBe(0);
  const pencil = row.getByRole('button', { name: 'Edit transaction: Selection example' });
  await expect(pencil).toBeVisible();
  const pencilBox = await pencil.boundingBox();
  const amountBox = await row.locator('.amount').boundingBox();
  if (!pencilBox || !amountBox) throw new Error('Missing pencil or amount');
  expect(amountBox.x - (pencilBox.x + pencilBox.width)).toBeGreaterThanOrEqual(6);
  if (info.project.name === 'phone') {
    const classification = await row.locator('.classification-line').boundingBox();
    if (!classification) throw new Error('Missing classification controls');
    expect(pencilBox.y).toBeGreaterThanOrEqual(amountBox.y + amountBox.height);
    expect(pencilBox.height).toBeGreaterThanOrEqual(44);
    expect(pencilBox.width).toBeGreaterThanOrEqual(44);
    expect(pencilBox.y + pencilBox.height / 2).toBeCloseTo(
      classification.y + classification.height / 2,
      0,
    );
    expect(pencilBox.x + pencilBox.width).toBeLessThanOrEqual(classification.x);
  } else
    expect(pencilBox.y + pencilBox.height / 2).toBeCloseTo(amountBox.y + amountBox.height / 2, 0);
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  ).toBeTruthy();
  await page.screenshot({ path: info.outputPath('row-selection.png'), fullPage: true });
});

test('overlapping imports retain one creator and disclose cross-import removals', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  const headers = { 'X-CSRF-Token': await csrf(page) };
  const created = await page.request.post('/api/sources', {
    headers,
    data: { name: 'Overlap browser fixture' },
  });
  expect(created.ok()).toBeTruthy();
  const source = (await created.json()).id;
  const csv =
    'date,description,amount,external_id\n2026-10-01,Overlap one,-1,overlap-one\n2026-11-01,Overlap two,-2,overlap-two\n';
  const first = `creator-${info.project.name}.csv`;
  const second = `later-${info.project.name}.csv`;
  for (const [filename, content] of [
    [first, csv],
    [second, csv + '2026-11-02,Later addition,-3,later-three\n'],
  ]) {
    const response = await page.request.post('/api/imports/commit', {
      headers,
      data: { source_id: source, filename, csv: content },
    });
    expect(response.ok()).toBeTruthy();
  }
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await page.locator('.view-switch').getByRole('link', { name: 'Imports', exact: true }).click();
  await page.getByRole('button', { name: `Review ${first}`, exact: true }).click();
  await expect(page.getByRole('button', { name: 'Remove 2 entries', exact: true })).toBeEnabled();
  await expect(
    page.getByText(
      '2 selected entries also appear in other imports. They will be deleted from your records.',
      { exact: true },
    ),
  ).toBeVisible();
  await expect(page.getByText('Shared entries', { exact: false })).toHaveCount(0);
  await page.getByRole('button', { name: 'Remove 2 entries', exact: true }).click();
  await page.screenshot({ path: info.outputPath('overlap-removal.png'), fullPage: true });
  await page.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(
    page.getByRole('status').filter({ hasText: /^2 imported entries removed\./ }),
  ).toBeVisible();
  await page.getByRole('button', { name: '← All imports', exact: true }).click();
  await page.getByRole('button', { name: `Review ${second}`, exact: true }).click();
  await expect(page.getByRole('button', { name: 'Remove 1 entry', exact: true })).toBeEnabled();
  await expect(page.getByRole('list', { name: 'Entries included in removal' })).toContainText(
    'Later addition',
  );
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger', exact: true })
    .click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('radio', { name: 'Custom', exact: true }).check();
  await expect(page.getByText('1 matching', { exact: true })).toBeVisible();
  await expect(page.getByTestId('spending')).toHaveText('€3.00');
});

for (const view of ['dashboard', 'insights', 'entries', 'imports']) {
  test(`${view} returns to login after logout in another tab`, async ({ page }, info) => {
    await login(page, `${info.project.name}-user`);
    if (view === 'insights')
      await page.locator('.view-switch').getByRole('link', { name: 'Trends', exact: true }).click();
    if (view === 'entries') await page.getByRole('link', { name: 'View all' }).click();
    if (view === 'imports')
      await page.route(
        '**/api/imports/history*',
        (route) => route.fulfill({ status: 503, json: { error: 'Synthetic read failure' } }),
        { times: 1 },
      );
    if (view === 'imports') {
      await page
        .getByRole('navigation', { name: 'Main navigation' })
        .getByRole('link', { name: 'Ledger', exact: true })
        .click();
      await page
        .locator('.view-switch')
        .getByRole('link', { name: 'Imports', exact: true })
        .click();
    }
    if (view !== 'imports')
      await expect(page.getByRole('button', { name: 'Retry', exact: true })).toHaveCount(0);
    const otherTab = await page.context().newPage();
    await otherTab.goto('/');
    await expect(otherTab.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
    const response = await otherTab.request.post('/api/logout', {
      headers: { 'X-CSRF-Token': await csrf(otherTab) },
    });
    expect(response.ok()).toBeTruthy();
    await otherTab.close();
    await page.evaluate(() => window.dispatchEvent(new Event('focus')));
    await expect(page.getByRole('button', { name: 'Log in', exact: true })).toBeVisible();
    await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
    await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
    await page.getByRole('button', { name: 'Log in', exact: true }).click();
    await expect(page.getByRole('navigation', { name: 'Main navigation' })).toBeVisible();
  });
}

test('saving an entry outside its search results focuses the workspace heading', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Focus fixture', '1.00', '2026-11-03');
  await page.getByRole('link', { name: 'View all' }).click();
  await page.getByLabel('Search descriptions').fill('Focus fixture');
  await page.getByRole('button', { name: 'Search', exact: true }).click();
  await page.getByRole('button', { name: 'Edit transaction: Focus fixture', exact: true }).click();
  await page
    .getByRole('dialog', { name: 'Edit transaction' })
    .getByLabel('Description', { exact: true })
    .fill('Renamed fixture');
  await page.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Entries workspace', exact: true })).toBeFocused();
});

test('guided profile mapping, draft descriptions, reuse and original evidence', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  let dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByText('Optional source', { exact: true }).click();
  await dialog.getByRole('button', { name: '+ New source', exact: true }).click();
  const source = `Profile stream ${info.project.name}`;
  await dialog.getByLabel('New source name').fill(source);
  await dialog.getByRole('button', { name: 'Create import source', exact: true }).click();
  const csv =
    'Booking date;Value;Booking detail;Counterparty;ID;Group\n03.11.2026;-1.234,56;Order 123;Example Cafe;a;Unmapped fixture\n04.11.2026;2,01; ; ;b;\n';
  const upload = { name: 'synthetic-profile.csv', mimeType: 'text/csv', buffer: Buffer.from(csv) };
  await dialog.getByLabel('CSV file').setInputFiles(upload);
  await expect(dialog.getByLabel('Import profile', { exact: true })).toBeEnabled();
  await dialog.getByRole('button', { name: 'Map columns', exact: true }).click();
  await dialog.getByText('Reading the values', { exact: true }).click();
  await dialog.getByLabel('Delimiter', { exact: true }).selectOption(';');
  await dialog.getByLabel('Date format', { exact: true }).selectOption('DD.MM.YYYY');
  await dialog.getByLabel('Decimal separator', { exact: true }).selectOption(',');
  await dialog.getByLabel('Grouping separator', { exact: true }).selectOption('.');
  for (const header of ['Booking date', 'Value', 'Counterparty', 'Booking detail']) {
    const button = dialog.getByRole('columnheader').filter({ hasText: header }).getByRole('button');
    await button.focus();
    await page.keyboard.press('Enter');
  }
  await expect(dialog.getByText(/All three fields mapped/)).toBeVisible();
  await expect(dialog.getByText('Example Cafe — Order 123', { exact: true })).toBeVisible();
  await dialog.getByLabel('External transaction ID (optional)').selectOption('ID');
  await dialog.getByLabel('Category column (optional)').selectOption('Group');
  const profileName = `Guided profile ${info.project.name}`;
  await dialog.getByLabel('Profile name', { exact: true }).fill(profileName);
  await expect(
    dialog.getByRole('button', { name: 'Save profile & review', exact: true }),
  ).toBeEnabled();
  await expect(dialog.locator('table')).toContainText('-1.234,56');
  await page.screenshot({ path: info.outputPath('profile-mapping-light.png'), fullPage: true });
  await page.emulateMedia({ colorScheme: 'dark', reducedMotion: 'reduce' });
  // System appearance follows the OS; an earlier journey may have saved an explicit preference.
  await page.evaluate(() => {
    document.documentElement.dataset.appearance = 'dark';
  });
  await page.screenshot({ path: info.outputPath('profile-mapping-dark.png'), fullPage: true });
  await dialog.getByRole('button', { name: 'Save profile & review', exact: true }).click();
  await expect(
    dialog.getByRole('heading', { name: 'Review 2 entries', exact: true }),
  ).toBeVisible();
  await dialog
    .getByRole('region', { name: 'Missing descriptions' })
    .getByRole('button', { name: 'Add description', exact: true })
    .click();
  await dialog.getByLabel('Description', { exact: true }).fill('Draft to cancel');
  await expect(
    dialog.getByRole('button', { name: 'Import 1 transaction', exact: true }),
  ).toBeDisabled();
  await page.keyboard.press('Escape');
  await expect(dialog).toBeVisible();
  await dialog.getByRole('button', { name: 'Add description', exact: true }).click();
  await dialog.getByLabel('Description', { exact: true }).fill('Synthetic reimbursement');
  await dialog.getByRole('button', { name: 'Save description', exact: true }).click();
  await dialog
    .getByRole('checkbox', { name: 'Include Synthetic reimbursement', exact: true })
    .check();
  await expect(dialog.getByText(/Unknown or archived/)).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Import 2 transactions', exact: true }),
  ).toBeDisabled();
  await dialog.getByRole('button', { name: /Change category for Example Cafe/ }).click();
  await dialog.getByRole('button', { name: 'Uncategorized', exact: true }).click();
  await dialog.getByRole('button', { name: 'Example Cafe — Order 123', exact: true }).click();
  await dialog.getByLabel('Description', { exact: true }).fill('Lunch with Sam');
  await dialog.getByRole('button', { name: 'Save description', exact: true }).click();
  const stages = dialog.getByRole('list', { name: 'Import stages' });
  await stages.getByRole('button', { name: 'Map columns', exact: true }).click();
  await expect(dialog.getByRole('heading', { name: 'Map columns', exact: true })).toBeVisible();
  page.once('dialog', (confirmation) => confirmation.dismiss());
  await dialog.getByRole('button', { name: 'Save changes & review', exact: true }).click();
  await expect(dialog.getByRole('heading', { name: 'Map columns', exact: true })).toBeVisible();
  await stages.getByRole('button', { name: 'File & profile', exact: true }).click();
  await expect(dialog.getByLabel('CSV file', { exact: true })).toBeFocused();
  await stages.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(dialog.getByRole('button', { name: 'Lunch with Sam', exact: true })).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Import 2 transactions', exact: true }),
  ).toBeEnabled();
  await page.screenshot({ path: info.outputPath('profile-review-dark.png'), fullPage: true });
  await dialog.getByRole('button', { name: 'Import 2 transactions', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByText('Optional source', { exact: true }).click();
  await dialog.getByLabel('Import source', { exact: true }).selectOption({ label: source });
  await dialog.getByLabel('CSV file').setInputFiles(upload);
  await expect(dialog.getByLabel('Import profile', { exact: true })).toBeEnabled();
  await dialog.getByLabel('Import profile', { exact: true }).selectOption({ label: profileName });
  await dialog.getByRole('button', { name: 'Review entries', exact: true }).click();
  await expect(dialog.getByText('2 already imported · excluded', { exact: true })).toBeVisible();
  await expect(dialog.getByText(/You’re up to date/)).toBeVisible();
  await dialog.getByRole('button', { name: 'Back to file & profile', exact: true }).click();
  await expect(dialog.getByLabel('CSV file', { exact: true })).toBeFocused();
  await dialog.getByRole('button', { name: 'Return to review', exact: true }).click();
  await dialog.getByRole('button', { name: 'Done', exact: true }).click();
  await expect(dialog).not.toBeVisible();

  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  dialog = page.getByRole('region', { name: 'Import CSV' });
  await dialog.getByLabel('CSV file').setInputFiles({
    ...upload,
    buffer: Buffer.from(csv.replace('Booking detail', 'Renamed header')),
  });
  await expect(dialog.getByLabel('Import profile', { exact: true })).toBeEnabled();
  await dialog.getByLabel('Import profile', { exact: true }).selectOption({ label: profileName });
  await expect(dialog.getByRole('alert')).toContainText('This profile does not match the file');
  await expect(dialog.getByRole('button', { name: 'Review entries', exact: true })).toBeDisabled();
  await dialog.getByRole('button', { name: 'Check column mapping', exact: true }).click();
  await dialog.getByRole('button', { name: 'Remove Booking detail from Description' }).click();
  await expect(dialog.getByText('Example Cafe', { exact: true }).last()).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Save changes & review', exact: true }),
  ).toBeEnabled();
  page.once('dialog', (confirmation) => confirmation.accept());
  await dialog.getByRole('button', { name: 'Close import', exact: true }).click();
});

test('Imports manages profile column names without uploading or changing history', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  const views = page.getByRole('navigation', { name: 'Transaction views' });
  const switchPosition = await views.boundingBox();
  const importAction = page.getByRole('button', { name: 'Import CSV', exact: true });
  const actionPosition = await importAction.boundingBox();
  const heading = page.getByRole('heading', { name: 'Ledger', exact: true });
  const titlePosition = await heading.boundingBox();
  expect(switchPosition).not.toBeNull();
  expect(titlePosition).not.toBeNull();
  if (info.project.name === 'desktop') {
    expect(switchPosition!.x).toBeGreaterThan(titlePosition!.x + titlePosition!.width);
    expect(switchPosition!.y).toBeLessThan(titlePosition!.y + titlePosition!.height);
    expect(switchPosition!.y + switchPosition!.height).toBeGreaterThan(titlePosition!.y);
  } else {
    expect(switchPosition!.y).toBeLessThan(110);
    expect(actionPosition!.y).toBeGreaterThanOrEqual(switchPosition!.y + switchPosition!.height);
  }
  await expect(views.getByRole('link', { name: 'Ledger', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  );
  await views.getByRole('link', { name: 'Imports', exact: true }).click();
  await expect(views.getByRole('link', { name: 'Imports', exact: true })).toHaveAttribute(
    'aria-current',
    'page',
  );
  expect(await views.boundingBox()).toEqual(switchPosition);
  expect(await importAction.boundingBox()).toEqual(actionPosition);
  await expect(page.getByRole('button', { name: 'Add transaction', exact: true })).toBeVisible();
  const profiles = page.getByRole('region', { name: 'Import profiles' });
  await expect(
    profiles.getByRole('button', { name: 'Reload profiles', exact: true }),
  ).toBeEnabled();
  const historyBefore = await (await page.request.get('/api/imports/history')).json();
  await profiles.getByRole('button', { name: 'New profile', exact: true }).click();
  const name = `Managed layout ${info.project.name}`;
  await profiles.getByLabel('Profile name', { exact: true }).fill(name);
  await profiles.getByLabel('Date column', { exact: true }).fill('Booking date');
  await profiles.getByLabel('Amount column', { exact: true }).fill('Value');
  await profiles.getByLabel('Description column', { exact: true }).fill('Counterparty');
  await profiles.getByLabel('External ID column (optional)').fill('ID');
  await profiles.getByLabel('Delimiter', { exact: true }).selectOption(';');
  await profiles.getByLabel('Date format', { exact: true }).selectOption('DD.MM.YYYY');
  await profiles.getByLabel('Decimal separator', { exact: true }).selectOption(',');
  await profiles.getByLabel('Grouping separator', { exact: true }).selectOption('.');
  await profiles.getByRole('button', { name: 'Create profile', exact: true }).click();
  await expect(profiles.getByRole('status')).toContainText('Profile saved');
  let catalog = await (await page.request.get('/api/imports/profiles')).json();
  const original = catalog.find((p: { name: string }) => p.name === name);
  expect(original.layout.description).toBe('Counterparty');
  await profiles.getByRole('button', { name: `Edit profile ${name}`, exact: true }).click();
  await profiles.getByLabel('Description column', { exact: true }).fill('Cancelled draft');
  await page.keyboard.press('Escape');
  await expect(
    profiles.getByRole('button', { name: `Edit profile ${name}`, exact: true }),
  ).toBeFocused();
  await profiles.getByRole('button', { name: `Edit profile ${name}`, exact: true }).click();
  await expect(profiles.getByLabel('Description column', { exact: true })).toHaveValue(
    'Counterparty',
  );
  await profiles.getByLabel('Profile name', { exact: true }).fill(`${name} updated`);
  await profiles.getByLabel('Description column', { exact: true }).fill('Reference');
  const addColumn = profiles.getByRole('button', { name: 'Add description column', exact: true });
  await addColumn.click();
  await expect(profiles.getByLabel('Description column 2', { exact: true })).toBeFocused();
  await profiles.getByLabel('Description column 2', { exact: true }).fill('Counterparty');
  await addColumn.click();
  await profiles.getByLabel('Description column 3', { exact: true }).fill('Booking detail');
  await profiles.getByRole('button', { name: 'Remove description column 2', exact: true }).click();
  await expect(profiles.getByLabel('Description column 2', { exact: true })).toHaveValue(
    'Booking detail',
  );
  await addColumn.click();
  await profiles.getByLabel('Description column 3', { exact: true }).fill('Counterparty');
  await page.screenshot({ path: info.outputPath('profile-editor-light.png'), fullPage: true });
  await page.evaluate(() => {
    document.documentElement.dataset.appearance = 'dark';
  });
  await page.screenshot({ path: info.outputPath('profile-editor-dark.png'), fullPage: true });
  await profiles.getByRole('button', { name: 'Save profile changes', exact: true }).click();
  await expect(profiles.getByRole('status')).toContainText('Profile saved');
  catalog = await (await page.request.get('/api/imports/profiles')).json();
  const updated = catalog.find((p: { id: string }) => p.id === original.id);
  expect(updated.name).toBe(`${name} updated`);
  expect(updated.revision).toBe(original.revision + 1);
  expect(updated.layout.description).toBe('Reference');
  expect(updated.layout.description_extra).toEqual(['Booking detail', 'Counterparty']);
  expect(await (await page.request.get('/api/imports/history')).json()).toEqual(historyBefore);
  expect((await (await page.request.get('/api/entries')).json()).entries).toHaveLength(0);
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  const dialog = page.getByRole('region', { name: 'Import CSV' });
  await expect(dialog.getByLabel('Import profile', { exact: true })).toBeEnabled();
  await dialog
    .getByLabel('Import profile', { exact: true })
    .selectOption({ label: `${name} updated` });
  await expect(dialog).toContainText('Description: Reference — Booking detail — Counterparty');
  await dialog.getByRole('button', { name: 'Close import', exact: true }).click();
  const remove = profiles.getByRole('button', {
    name: `Delete profile ${name} updated`,
    exact: true,
  });
  await expect(remove).toBeVisible();
  page.once('dialog', (confirmation) => confirmation.dismiss());
  await remove.click();
  await expect(remove).toBeVisible();
  page.once('dialog', (confirmation) => confirmation.accept());
  await remove.click();
  await expect(remove).toHaveCount(0);
  await expect(profiles.getByRole('status')).toContainText('Profile deleted');
  await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
  await expect(dialog.getByLabel('Import profile', { exact: true })).toBeEnabled();
  await expect(dialog.getByRole('option', { name: `${name} updated`, exact: true })).toHaveCount(0);
});

test('CSV same-file duplicate review points to the other row and can keep both', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  const dialog = await importFile(
    page,
    'same-file-coffee.csv',
    'date,description,amount,external_id\n' +
      '2026-11-03,Synthetic flat white,-3.80,\n' +
      '2026-11-03,Synthetic flat white,-3.80,\n' +
      '2026-11-04,Synthetic flat white,-3.80,\n',
    `Same-file review ${info.project.name}`,
  );
  const duplicates = dialog.getByRole('region', { name: 'Possible duplicates' });
  const row = duplicates.locator('.review-row');
  await expect(row).toHaveCount(1);
  const decision = row.getByRole('combobox', {
    name: 'Duplicate decision for Synthetic flat white',
  });
  await expect(decision).toHaveAccessibleDescription(
    'CSV row 2 has the same date, description, and amount. This row’s mapped transaction ID is blank.',
  );
  await expect(decision).toHaveValue('');
  await expect(row.locator('strong', { hasText: 'Keep as a separate purchase' })).toBeVisible();
  const nextDate = dialog.locator('.review-row').filter({ hasText: '04.11.2026' });
  await expect(
    nextDate.getByRole('checkbox', { name: 'Include Synthetic flat white' }),
  ).toBeChecked();
  await row.getByRole('button', { name: 'Synthetic flat white', exact: true }).focus();
  await page.keyboard.press('Tab');
  await expect(decision).toBeFocused();
  expect(
    await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth),
  ).toBeTruthy();
  await page.screenshot({ path: info.outputPath('same-file-duplicate.png'), fullPage: true });

  await decision.selectOption('keep');
  await dialog.getByRole('button', { name: 'Import 3 transactions', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  const entries = (await (await page.request.get('/api/entries?q=Synthetic%20flat%20white')).json())
    .entries;
  expect(entries).toHaveLength(3);
});

test('draft-to-match confirmation blocks final import until resolved', async ({ page }, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Match fixture', '1.23', '2026-11-03');
  const dialog = await importFile(
    page,
    'draft-match.csv',
    'date,description,amount,external_id\n2026-11-03,Match fixture,-1.23,\n',
    `Draft matching ${info.project.name}`,
  );
  const duplicates = dialog.getByRole('region', { name: 'Possible duplicates' });
  const row = duplicates.locator('.review-row');
  const decision = row.getByRole('combobox', { name: 'Duplicate decision for Match fixture' });
  await expect(row.getByText('Existing entry', { exact: true })).toBeVisible();
  await expect(decision).toHaveAccessibleDescription(
    'This row resembles an entry already in Coinz.',
  );
  await expect(decision).toHaveValue('');
  await expect(
    dialog.getByRole('button', { name: 'Finish without importing', exact: true }),
  ).toBeEnabled();
  await page.screenshot({ path: info.outputPath('possible-duplicate.png'), fullPage: true });
  await decision.selectOption('keep');
  await row.getByRole('button', { name: 'Match fixture', exact: true }).click();
  await row.getByLabel('Description', { exact: true }).fill('Draft wording');
  await row.getByRole('button', { name: 'Save description', exact: true }).click();
  await row.getByRole('button', { name: 'Add labels to Draft wording', exact: true }).click();
  await row.getByRole('button', { name: 'All labels…', exact: true }).click();
  await row.getByLabel('Find or create a label').fill('Discarded import label fixture');
  await row
    .getByRole('button', { name: 'Create “Discarded import label fixture”', exact: true })
    .click();
  await row.getByRole('button', { name: 'Done', exact: true }).click();
  const matchValue = await row.locator('option[value^="match:"]').first().getAttribute('value');
  expect(matchValue).toBeTruthy();
  await row.locator('select').selectOption(matchValue!);
  await expect(
    row.getByRole('button', { name: 'Discard draft & match', exact: true }),
  ).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Import 1 transaction', exact: true }),
  ).toBeDisabled();
  await row.getByRole('button', { name: 'Keep draft', exact: true }).click();
  await expect(row.getByRole('button', { name: 'Draft wording', exact: true })).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Import 1 transaction', exact: true }),
  ).toBeEnabled();
  await row.locator('select').selectOption(matchValue!);
  await row.getByRole('button', { name: 'Discard draft & match', exact: true }).click();
  await expect(row).toContainText('Draft “Draft wording” was discarded.');
  await dialog
    .getByRole('button', { name: 'Import 0 transactions + 1 match', exact: true })
    .click();
  await expect(dialog).not.toBeVisible();
  const entries = (await (await page.request.get('/api/entries')).json()).entries;
  expect(entries).toHaveLength(1);
  expect(entries[0].description).toBe('Match fixture');
  expect(entries[0].origin).toBe('manual');
  expect(entries[0].labels).toEqual([]);
});

test('import category and label drafts support bulk edits and cancel without ledger writes', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  const token = await csrf(page);
  const category = await page.request.post('/api/classification', {
    headers: { 'X-CSRF-Token': token },
    data: { kind: 'category', name: 'Import dining fixture', color: 'sage' },
  });
  expect(category.ok()).toBeTruthy();
  const categoryId = (await category.json()).id;
  const label = await page.request.post('/api/classification', {
    headers: { 'X-CSRF-Token': token },
    data: { kind: 'label', name: 'Import journey fixture', color: 'blue' },
  });
  expect(label.ok()).toBeTruthy();
  const competing = await page.request.post('/api/classification', {
    headers: { 'X-CSRF-Token': token },
    data: { kind: 'category', name: 'Conflicting import fixture', color: 'sage' },
  });
  expect(competing.ok()).toBeTruthy();
  const competingId = (await competing.json()).id;
  for (const [name, target] of [
    ['Dining suggestion fixture', categoryId],
    ['Competing suggestion fixture', competingId],
  ]) {
    expect(
      (
        await page.request.post('/api/rules', {
          headers: { 'X-CSRF-Token': token },
          data: {
            name,
            operator: 'contains',
            pattern: 'Synthetic imported dinner',
            category_id: target,
            label_ids: [],
            enabled: true,
          },
        })
      ).ok(),
    ).toBeTruthy();
  }
  await page.reload();
  const csv =
    'date,description,amount,external_id\n2026-11-01,Synthetic imported dinner,-40,classified-dinner\n2026-11-02,Synthetic imported lunch,-20,classified-lunch\n';
  let dialog = await importFile(
    page,
    'classified-cancel.csv',
    csv,
    `Canceled classification ${info.project.name}`,
  );
  let row = dialog.locator('.review-row').filter({ hasText: 'Synthetic imported dinner' });
  await row.getByRole('button', { name: /Change category for Synthetic imported dinner/ }).click();
  await row.getByRole('button', { name: 'Import dining fixture', exact: true }).click();
  page.once('dialog', (confirmation) => confirmation.accept());
  await dialog.getByRole('button', { name: 'Close import', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  expect((await (await page.request.get('/api/entries')).json()).entries).toHaveLength(0);
  dialog = await importFile(
    page,
    'classified.csv',
    csv,
    `Classified additions ${info.project.name}`,
  );
  await expect(
    dialog.getByRole('button', { name: 'Import 2 transactions', exact: true }),
  ).toBeDisabled();
  await expect(dialog.getByText(/Choose a category for 1 selected entry/)).toBeVisible();
  const bulk = dialog.getByRole('region', { name: 'Classify selected additions' });
  await bulk.getByRole('button', { name: 'Set category', exact: true }).click();
  await bulk
    .getByLabel('Category for selected additions', { exact: true })
    .selectOption(categoryId);
  await bulk.getByRole('button', { name: 'Apply to 2 additions', exact: true }).click();
  await bulk.getByRole('button', { name: 'Add labels', exact: true }).click();
  await bulk.getByLabel('Import journey fixture', { exact: true }).check();
  await bulk.getByRole('button', { name: 'Apply to 2 additions', exact: true }).click();
  row = dialog.locator('.review-row').filter({ hasText: 'Synthetic imported dinner' });
  await expect(
    row.getByRole('button', { name: /Change category.*Import dining fixture/ }),
  ).toBeVisible();
  await expect(
    row.getByRole('button', { name: 'Remove label Import journey fixture', exact: true }),
  ).toBeAttached();
  await row
    .getByRole('button', { name: 'Add labels to Synthetic imported dinner', exact: true })
    .click();
  await row.getByRole('button', { name: 'All labels…', exact: true }).click();
  await row.getByLabel('Find or create a label').fill('Dinner occasion fixture');
  await row.getByRole('button', { name: 'Create “Dinner occasion fixture”', exact: true }).click();
  await row.getByRole('button', { name: 'Done', exact: true }).click();
  await dialog.screenshot({ path: `test-results/import-classification-${info.project.name}.png` });
  await dialog.getByRole('button', { name: 'Import 2 transactions', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  const entries = (await (await page.request.get('/api/entries')).json()).entries;
  expect(entries).toHaveLength(2);
  expect(
    entries.every((e: { category: { id: string } }) => e.category.id === categoryId),
  ).toBeTruthy();
  expect(
    entries.find((e: { description: string }) => e.description === 'Synthetic imported dinner')
      .labels,
  ).toHaveLength(2);
  const batches = await (await page.request.get('/api/imports/history')).json();
  const detail = await (
    await page.request.get(`/api/imports/history/${batches.batches[0].id}`)
  ).json();
  expect(detail.edited).toBe(0);
  expect(detail.removable).toBe(2);
});

test('import confirmation leads to protected removal and a fresh import', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Previously recorded', '3', '2026-11-03');
  const headers = { 'X-CSRF-Token': await csrf(page) };
  const source = await page.request.post('/api/sources', {
    headers,
    data: { name: 'Wrong-file fixture' },
  });
  expect(source.ok()).toBeTruthy();
  const sourceId = (await source.json()).id;
  const file = {
    name: 'wrong-file.csv',
    mimeType: 'text/csv',
    buffer: Buffer.from(
      'date,description,amount,external_id\n' +
        '2026-11-01,Reimportable,-1,wrong-file-one\n' +
        '2026-11-02,Protected,-2,wrong-file-two\n' +
        '2026-11-03,Previously recorded,-3,\n',
    ),
  };
  await page.goto('/imports/new');
  const workspace = page.getByRole('region', { name: 'Import CSV' });
  await workspace.getByText('Optional source', { exact: true }).click();
  await workspace.getByLabel('Import source').selectOption(sourceId);
  await workspace.getByLabel('CSV file').setInputFiles(file);
  await reviewExample(workspace);
  const match = workspace.getByRole('combobox', {
    name: 'Duplicate decision for Previously recorded',
  });
  await match.selectOption({
    value: (await match.locator('option[value^="match:"]').getAttribute('value'))!,
  });
  await workspace
    .getByRole('button', { name: 'Import 2 transactions + 1 match', exact: true })
    .click();
  const view = page.getByRole('link', { name: 'View imported entries', exact: true });
  const firstBatch = new URL((await view.getAttribute('href'))!, page.url()).searchParams.get(
    'import_batch',
  );
  const entries = async (batch?: string) =>
    (
      await (
        await page.request.get(batch ? `/api/entries?import_batch=${batch}` : '/api/entries')
      ).json()
    ).entries as { id: string; description: string }[];
  const batch = async () =>
    (await (await page.request.get(`/api/imports/history/${firstBatch}`)).json()).batch;
  const original = await entries();
  const edited = original.find(({ description }) => description === 'Protected')!;
  const removed = original.find(({ description }) => description === 'Reimportable')!;
  const manual = original.find(({ description }) => description === 'Previously recorded')!;
  async function edit(description: string) {
    const response = await page.request.patch(`/api/transactions/${edited.id}`, {
      headers: { ...headers, ...(await revisionHeaders(page, '/transactions/edit')) },
      data: { field: 'description', value: description },
    });
    expect(response.ok()).toBeTruthy();
  }
  await edit('Protected edit');
  const reviewImport = page.getByRole('link', { name: 'Review import', exact: true });
  await expect(reviewImport).toBeVisible();
  await page.screenshot({ path: info.outputPath('wrong-file-confirmation.png'), fullPage: true });
  await reviewImport.click();
  const review = page.getByRole('region', { name: 'Review import removal' });
  await expect(review).toContainText('Matched existing entries will stay · 1');
  await expect(review).toContainText('1 to remove · 1 edited entry protected');
  await review.getByRole('button', { name: 'Remove 1 entry', exact: true }).click();
  await review.getByRole('button', { name: 'Cancel', exact: true }).click();
  expect(await batch()).toMatchObject({ added: 2, remaining: 2, matched: 1, removed: 0 });
  expect((await entries()).map(({ id }) => id).sort()).toEqual(original.map(({ id }) => id).sort());

  await review.getByRole('button', { name: 'Remove 1 entry', exact: true }).click();
  await edit('Protected edit after review');
  await review.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(page.getByRole('alert')).toContainText('Entries changed since this review');
  expect(await batch()).toMatchObject({ remaining: 2, removed: 0 });
  await page.getByRole('button', { name: 'Reload', exact: true }).click();
  await review.getByRole('button', { name: 'Remove 1 entry', exact: true }).click();
  await page.screenshot({ path: info.outputPath('wrong-file-removal.png'), fullPage: true });
  await review.getByRole('button', { name: 'Confirm removal', exact: true }).click();
  await expect(review).toContainText('1 removed from this import · 1 still recorded');
  expect((await entries()).map(({ id }) => id).sort()).toEqual([edited.id, manual.id].sort());

  async function uploadAgain() {
    await page.getByRole('button', { name: 'Import CSV', exact: true }).click();
    await expect(workspace.getByLabel('CSV file')).toHaveValue('');
    await expect(workspace.getByLabel('Import profile')).toHaveValue('');
    await workspace.getByText('Optional source', { exact: true }).click();
    const sourcePicker = workspace.getByLabel('Import source');
    await expect(sourcePicker).toHaveValue('');
    await sourcePicker.selectOption(sourceId);
    await workspace.getByLabel('CSV file').setInputFiles(file);
    await reviewExample(workspace);
  }
  await expect(page.getByRole('button', { name: 'Import again', exact: true })).toHaveCount(0);
  await uploadAgain();
  await expect(workspace.getByText('2 already imported · excluded', { exact: true })).toBeVisible();
  await expect(
    workspace.getByRole('checkbox', { name: 'Include Reimportable', exact: true }),
  ).toBeChecked();
  await workspace.getByRole('button', { name: 'Import 1 transaction', exact: true }).click();
  await expect(workspace).not.toBeVisible();
  const { batches } = await (await page.request.get('/api/imports/history')).json();
  const second = batches.find(
    (item: { id: string; filename: string }) =>
      item.id !== firstBatch && item.filename === file.name,
  );
  expect(second).toMatchObject({ added: 1, known: 2, remaining: 1 });
  const reimported = await entries(second.id);
  expect(reimported.map(({ description }) => description)).toEqual(['Reimportable']);
  expect(reimported[0].id).not.toBe(removed.id);
  const retained = await entries(firstBatch!);
  expect(retained).toHaveLength(1);
  expect(retained[0]).toMatchObject({ id: edited.id, description: 'Protected edit after review' });
  expect((await entries()).map(({ id }) => id).sort()).toEqual(
    [edited.id, manual.id, reimported[0].id].sort(),
  );

  await page.goto('/imports');
  const firstCard = page
    .locator('.batch-list li')
    .filter({ hasText: '1 removed · 1 still recorded' });
  await firstCard.getByRole('button', { name: 'Review wrong-file.csv', exact: true }).click();
  await expect(review).toContainText('1 removed from this import · 1 still recorded');
  await uploadAgain();
  await expect(
    workspace.getByText('All 3 entries in this file are already imported.', { exact: false }),
  ).toBeVisible();
});

test('a later partial refund produces negative spending without percentage shares', async ({
  page,
}, info) => {
  await login(page, info.project.name + '-refund');
  await add(page, 'Returned winter coat', '80', '2001-01-05');
  await page.getByRole('button', { name: 'Add transaction', exact: true }).click();
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  await dialog.getByRole('radio', { name: 'Income' }).check();
  await dialog.getByLabel('Amount').fill('12.34');
  await dialog.getByLabel('Description').fill('Refund for damaged lining');
  await dialog.getByText('Link as a refund', { exact: true }).click();
  await dialog.getByLabel('Find a purchase').fill('winter coat');
  const purchase = dialog.getByRole('button', { name: /Returned winter coat/ });
  await expect(purchase).toBeVisible();
  await page.screenshot({ path: info.outputPath('purchase-picker.png') });
  await purchase.click();
  await expect(dialog.getByRole('region', { name: 'Linked refund' })).toContainText(
    'Returned winter coat',
  );
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const split = page.getByRole('region', { name: /spending split/ });
  await expect(split).toContainText('−€12.34 spending after refunds');
  await expect(split).toContainText('Percentage shares are unavailable');
  await split.scrollIntoViewIfNeeded();
  await page.screenshot({ path: info.outputPath('signed-spending.png') });
});

test('same-currency login in another tab ends the old session', async ({ page }, info) => {
  await login(page, `${info.project.name}-user`);
  const other = await page.context().newPage();
  await other.goto('/');
  expect(
    (
      await other.request.post('/api/logout', { headers: { 'X-CSRF-Token': await csrf(other) } })
    ).ok(),
  ).toBeTruthy();
  await login(other, `${info.project.name}-backup`);
  await page.bringToFront();
  await page.evaluate(() => window.dispatchEvent(new Event('focus')));
  await expect(page.getByRole('button', { name: 'Log in', exact: true })).toBeVisible();
  await expect(page.getByRole('navigation', { name: 'Main navigation' })).toHaveCount(0);
});

test('one manual purchase can be chosen for only one stable bank ID', async ({ page }, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Twin coffee', '5', '2026-11-03');
  const dialog = await importFile(
    page,
    'two.csv',
    'date,description,amount,external_id\n2026-11-03,Twin coffee,-5,A\n2026-11-03,Twin coffee,-5,B\n',
    `Two coffees ${info.project.name}`,
  );
  await dialog.getByText('Show 1 more possible duplicates', { exact: true }).click();
  const decisions = dialog.getByRole('combobox', { name: 'Duplicate decision for Twin coffee' });
  await expect(decisions).toHaveCount(2);
  const candidates = decisions.locator('option[value^="match:"]');
  await decisions.first().selectOption((await candidates.first().getAttribute('value'))!);
  await expect(candidates.last()).toBeDisabled();
  await expect(candidates.last()).toContainText('Matched to another bank ID');
  await decisions.first().selectOption('keep');
  await expect(candidates.last()).toBeEnabled();
});

test('a stale editor keeps the draft after another tab corrects the amount', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  await add(page, 'Concurrent purchase', '20', '2026-11-03');
  await page.getByRole('link', { name: 'View all' }).click();
  await page.getByRole('button', { name: 'Edit transaction: Concurrent purchase' }).click();
  const dialog = page.getByRole('dialog', { name: 'Edit transaction' });
  const amount = dialog.getByLabel('Amount (€)', { exact: true });
  await amount.fill('22');
  const { entries } = await (await page.request.get('/api/entries')).json();
  const { id, revision } = entries[0];
  const edit = await page.request.patch(`/api/transactions/${id}`, {
    headers: {
      'X-CSRF-Token': await csrf(page),
      'X-Coinz-Revisions': JSON.stringify({ [id]: revision }),
    },
    data: { field: 'amount', kind: 'expense', value: '25' },
  });
  expect(edit.ok()).toBeTruthy();
  await dialog.getByRole('button', { name: 'Save changes' }).click();
  await expect(dialog.getByRole('alert')).toContainText('reload the ledger');
  await expect(amount).toHaveValue('22');
});

test('monthly review keeps 112 ready rows separate from duplicates and missing descriptions', async ({
  page,
}, info) => {
  await login(page, `${info.project.name}-user`);
  await clean(page);
  const lines = Array.from({ length: 112 }, (_, i) => `2026-03-05,Purchase ${i},-1,`);
  const missing = Array.from({ length: 4 }, (_, i) => `2026-03-06,,-${i + 1},`);
  const csv =
    ['date,description,amount,external_id', ...lines, ...lines.slice(0, 8), ...missing].join('\n') +
    '\n';
  const dialog = await importFile(page, 'month.csv', csv, `Month ${info.project.name}`);
  await expect(dialog.getByRole('heading', { name: 'Possible duplicates · 8' })).toBeVisible();
  await expect(dialog.getByRole('heading', { name: 'Missing descriptions · 4' })).toBeVisible();
  await expect(
    dialog.getByRole('button', { name: 'Import 112 transactions', exact: true }),
  ).toBeEnabled();
  const group = dialog.getByText(/^Ready rows · 112/);
  await group.click();
  const last = dialog.getByRole('checkbox', { name: 'Include Purchase 111', exact: true });
  await last.uncheck();
  await group.click();
  await expect(
    dialog.getByRole('button', { name: 'Import 111 transactions', exact: true }),
  ).toBeEnabled();
  await group.click();
  await expect(last).not.toBeChecked();
  page.once('dialog', (d) => d.accept());
  await dialog.getByRole('button', { name: 'Close import', exact: true }).click();
  await expect(dialog).toBeHidden();
});
