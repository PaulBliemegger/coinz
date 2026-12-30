import { expect, test } from '@playwright/test';
import type { Transaction } from '../src/lib/api';

test('Focus sorts 20 imported entries by keyboard, including correction, revisit and undo', async ({
  page,
}, info) => {
  test.slow();
  const key = (name: string) => page.keyboard.press(name);
  const type = (text: string) => page.keyboard.type(text);
  await page.emulateMedia({ colorScheme: info.project.name === 'phone' ? 'dark' : 'light' });
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-focus-run');
  const password = page.getByLabel('Password', { exact: true });
  await password.fill('synthetic-browser-password');
  await password.press('Enter');
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const read = async (): Promise<Transaction[]> =>
    (await (await page.request.get('/api/entries?page_size=100')).json()).entries;
  const setup = await page.request.post('/api/classification/setup', {
    headers,
    data: {
      categories: [
        'Groceries',
        'Transport',
        'Eating out',
        'Housing',
        'Household',
        'Leisure',
        'Utility 2',
      ],
      labels: ['Birthday', 'Essential', 'Family', 'Local', 'Summer', 'Tax', 'Weekend', 'Work'],
    },
  });
  expect(setup.ok()).toBeTruthy();
  const merchants = [
    'Bakery',
    'Utility bill',
    'Cinema',
    'Station kiosk',
    'Bus pass',
    'Rent',
    'Bistro',
    'Market',
    'Cafe',
    'Hardware store',
    'Tram',
    'Museum',
    'Lunch',
    'Farm stand',
    'Library',
    'Airport shuttle',
    'Supermarket',
    'Takeaway',
    'Furniture',
    'Concert',
  ];
  const csv =
    'date,description,amount,external_id\n' +
    merchants
      .map(
        (name, i) => `2026-03-${String(20 - i).padStart(2, '0')},${name},-${i + 1}.50,focus-${i}\n`,
      )
      .join('');
  const batch = await page.request.post('/api/imports/commit', {
    headers,
    data: { csv, decisions: [] },
  });
  expect(batch.ok()).toBeTruthy();
  const before = await read();
  expect(before.map((row) => row.description)).toEqual(merchants);
  const fourth = before[3];
  const catalog = await (await page.request.get('/api/classification')).json();
  const seed = await page.request.post('/api/transactions/classify', {
    headers: { ...headers, 'X-Coinz-Revisions': JSON.stringify({ [fourth.id]: fourth.revision }) },
    data: { ids: [fourth.id], action: 'add_labels', label_ids: [catalog.labels[0].id] },
  });
  expect(seed.ok()).toBeTruthy();
  const receipt = page.getByRole('region', { name: 'Current entry' });
  const categories = page.getByRole('combobox', { name: 'Search categories' });
  const labels = page.getByRole('combobox', { name: 'Search labels' });
  const hints = page.locator('.queue .keyboard-hint');
  const count = (n: number) =>
    expect(page.getByText(n + ' remaining', { exact: true })).toBeVisible();
  const at = async (i: number) => {
    await expect(receipt.locator('h3')).toHaveText(merchants[i]);
    await expect(receipt).toBeFocused();
  };
  await page.goto('/categorise?import_batch=' + (await batch.json()).batch_id);
  await at(0);
  await expect(page.getByText('Entry 1 of 20', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Shortcuts', exact: true })).toContainText('?');
  await key('?');
  const shortcuts = page.getByRole('dialog', { name: /shortcuts/i });
  await expect(shortcuts).toBeVisible();
  await expect(shortcuts.locator('kbd').filter({ hasText: /^Tab$/ })).toBeVisible();
  await page.screenshot({ path: info.outputPath('focus-shortcuts.png') });
  await key('Escape');
  await at(0);
  await expect(hints).toContainText(/skip/i);
  await expect(hints).not.toContainText(/undo/i);
  await page.keyboard.down('1');
  await at(1);
  await page.keyboard.down('1');
  await page.keyboard.up('1');
  await expect(hints).toContainText(/undo/i);
  await type('lei');
  await expect(categories).toHaveValue('lei');
  await key('Control+z');
  await expect(categories).not.toHaveValue('lei');
  await count(19);
  await key('Escape');
  await type('lei');
  await expect(hints).toContainText(/enter/i);
  await key('Escape');
  await type('ho');
  await key('ArrowDown');
  await expect(page.getByRole('option', { name: 'Housing', exact: true })).toHaveAttribute(
    'aria-selected',
    'true',
  );
  await key('ArrowUp');
  await key('Escape');
  await type('utility 2');
  await expect(categories).toHaveValue('utility 2');
  await key('Enter');
  await at(2);
  await key('@');
  await expect(labels).toBeFocused();
  await type('wee');
  await key('Enter');
  await at(2);
  await type('l');
  await expect(categories).toHaveValue('l');
  await key('Backspace');
  await expect(categories).toBeFocused();
  await key('6');
  await at(3);
  await key('Tab');
  await expect(page.getByRole('button', { name: 'Skip', exact: true })).toBeFocused();
  await key('Tab');
  await key('Tab');
  await expect(page.getByRole('button', { name: 'Category + label', exact: true })).toBeFocused();
  await key('Enter');
  await at(3);
  await key('2');
  await expect(labels).toBeVisible();
  await expect(hints).toContainText(/backspace/i);
  await expect(hints).toContainText('0');
  await page.screenshot({ path: info.outputPath('label-step.png'), fullPage: true });
  // German Shift+2 produces a double quote. The physical key still selects slot two.
  await receipt.dispatchEvent('keydown', { key: '"', code: 'Digit2', shiftKey: true });
  await type('wor');
  await expect(labels).toHaveValue('wor');
  const editor = page.getByRole('dialog', { name: 'Edit transaction' });
  const amount = editor.getByLabel('Amount (€)');
  await key('Shift+Enter');
  await expect(amount).toBeFocused();
  await key('Escape');
  await expect(labels).toBeFocused();
  await expect(labels).toHaveValue('wor');
  await key('Shift+Enter');
  await expect(amount).toBeFocused();
  await key('Tab');
  await expect(editor.getByLabel('Description')).toBeFocused();
  await key('Control+a');
  merchants[3] = 'Station ticket';
  await type(merchants[3]);
  await key('Control+Enter');
  await expect(receipt.locator('h3')).toHaveText(merchants[3]);
  await expect(labels).toBeFocused();
  await expect(labels).toHaveValue('wor');
  const corrected = (await read()).find((row) => row.id === fourth.id)!;
  expect(corrected.category).toBeNull();
  expect(corrected.labels.map((item) => item.name)).toEqual(['Birthday']);
  await key('Enter');
  await at(4);
  const saved = (await read()).find((row) => row.id === fourth.id)!;
  expect(saved.labels.map((item) => item.name)).toEqual(['Birthday', 'Family', 'Work']);
  await key('Control+z');
  await at(3);
  await key('1');
  await key('Shift+1');
  await key('Backspace');
  await expect(categories).toBeVisible();
  await key('Tab');
  await expect(page.getByRole('button', { name: 'Skip', exact: true })).toBeFocused();
  await key('Enter');
  await at(4);
  await expect(page.getByText('Entry 5 of 20', { exact: true })).toBeVisible();
  await expect(page.getByText('3 / 20 done', { exact: true })).toBeVisible();
  await expect(page.getByRole('button', { name: 'Review skipped' })).toBeVisible();
  const slots = ['Groceries', 'Transport', 'Eating out', 'Housing', 'Household', 'Leisure'];
  const expected = ['Groceries', 'Utility 2', 'Leisure', 'Transport'];
  const decisions = [2, 4, 3, 1, 3, 5, 2, 6, 3, 1, 6, 2, 1, 3, 5, 6];
  for (const [index, slot] of decisions.entries()) {
    await at(index + 4);
    await key(String(slot));
    await expect(labels).toBeVisible();
    await key(index % 2 ? '0' : '1');
    expected.push(slots[slot - 1]);
  }
  await expect(page.getByText('Only skipped entries remain.')).toBeFocused();
  await key('Tab');
  await expect(page.getByRole('button', { name: 'Review skipped' })).toBeFocused();
  await key('Enter');
  await at(3);
  await count(1);
  await key('2');
  await key('Shift+2');
  await page.route(
    '**/api/transactions/categorise',
    (route) => route.fulfill({ status: 409, json: { error: 'Retry this selection' } }),
    { times: 1 },
  );
  await key('1');
  await expect(page.getByRole('alert')).toContainText('Retry this selection');
  await expect(receipt).toBeFocused();
  await key('0');
  const done = page.getByText('All sorted in this scope.');
  await expect(done).toBeFocused();
  expect((await read())[3].labels.map((item) => item.name)).toEqual([
    'Birthday',
    'Essential',
    'Family',
  ]);
  await key('Control+z');
  await at(3);
  const undone = (await read()).find((row) => row.id === fourth.id)!;
  expect(undone.category).toBeNull();
  expect(undone.labels.map((item) => item.name)).toEqual(['Birthday']);
  await key('2');
  await key('0');
  await expect(done).toBeFocused();
  await count(0);
  const after = await read();
  expect(after.map((row) => row.description)).toEqual(merchants);
  expect(after.map((row) => row.amount_cents)).toEqual(before.map((row) => row.amount_cents));
  expect(after.map((row) => row.category?.name)).toEqual(expected);
  expect(after.map((row) => row.labels.map((item) => item.name))).toEqual([
    [],
    [],
    ['Weekend'],
    ['Birthday'],
    ...decisions.map((_, i) => (i % 2 ? [] : ['Birthday'])),
  ]);
});
