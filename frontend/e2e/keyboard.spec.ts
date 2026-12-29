import { transactionAction, transactionTrigger } from './navigation';
import { expect, test, type Locator } from '@playwright/test';

test('keyboard entry retains only the date and separates saves from refresh failures', async ({
  page,
}, info) => {
  const key = (name: string) => page.keyboard.press(name);
  async function tabTo(target: Locator) {
    for (let i = 0; i < 50; i++) {
      if (await target.evaluate((el) => el === document.activeElement)) return;
      await key('Tab');
    }
    await expect(target).toBeFocused();
  }
  if (info.project.name === 'phone')
    await page.addInitScript(() =>
      Object.defineProperty(crypto, 'randomUUID', { value: undefined }),
    );
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-keyboard');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByLabel('Password', { exact: true }).press('Enter');
  const add = transactionTrigger(page, 'Add transaction');
  await expect(add).toBeVisible();
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  const amount = dialog.getByLabel('Amount (€)');
  const description = dialog.getByLabel('Description');
  const date = dialog.getByLabel('Date', { exact: true });
  if (info.project.name === 'desktop') await expect(add.locator('kbd')).toHaveText('+');
  await key('Control+Shift+Equal');
  await key('Meta+Shift+Equal');
  await expect(dialog).toBeHidden();
  await key('Shift+Equal');
  await expect(amount).toBeFocused();
  await expect(dialog.locator('kbd')).toBeVisible();
  await key('Control+Enter');
  await expect(amount).toBeFocused();
  await page.keyboard.type('0');
  await key('Tab');
  await expect(description).toBeFocused();
  await page.keyboard.type('Market');
  await key('Escape');
  await expect(dialog.getByText('Keep editing')).toBeFocused();
  await key('Shift+F2');
  await expect(dialog.getByText('Keep editing')).toBeFocused();
  await key('Enter');
  await expect(description).toBeFocused();
  await key('Control+Enter');
  await expect(dialog.getByRole('alert')).toBeFocused();
  await expect(description).toHaveValue('Market');
  await tabTo(amount);
  await key('Control+a');
  await page.keyboard.type('12,34');
  await tabTo(date);
  await key('Control+a');
  await page.keyboard.type('28022024');
  const today = await date.inputValue();
  expect(today).toEqual('28.02.2024');
  await key('ArrowUp');
  const chosen = await date.inputValue();
  expect(chosen).toEqual('29.02.2024');
  const category = dialog.getByRole('button', { name: /Change category/ });
  await tabTo(category);
  await key('Enter');
  await page.keyboard.type('Food');
  await tabTo(dialog.getByRole('button', { name: 'Food', exact: true }));
  await key('Enter');
  await expect(category).toBeFocused();
  await key('Tab');
  await key('Enter');
  await tabTo(dialog.getByRole('button', { name: '+ Trip' }));
  await key('Enter');
  await expect(dialog.getByRole('button', { name: 'Remove label Trip' })).toBeAttached();
  await key('Escape');
  await tabTo(dialog.locator('summary'));
  await key('Enter');
  await key('Tab');
  await key('ArrowDown');
  await tabTo(dialog.getByText('Save and add another'));
  await page.screenshot({ path: info.outputPath('keyboard.png') });
  await page.route('**/api/dashboard?**', (route) => route.abort(), { times: 1 });
  await key('Enter');
  await expect(amount).toBeFocused();
  await expect(dialog.getByRole('alert')).toContainText('Saved, but');
  await expect(
    dialog.getByRole('status').filter({ hasText: 'Transaction recorded' }),
  ).toBeVisible();
  await expect(date).toHaveValue(chosen);
  await expect(amount).toHaveValue('');
  await expect(description).toHaveValue('');
  await expect(dialog.getByLabel('Expense')).toBeChecked();
  await expect(category).toContainText('Uncategorized');
  await expect(dialog.locator('select')).toHaveValue('');
  await expect(dialog.locator('.label-chip')).toHaveCount(0);
  await page.keyboard.type('5');
  await key('Tab');
  await page.keyboard.type('Tea');
  await tabTo(category);
  await key('Enter');
  await page.keyboard.type('Uncommitted choice');
  await key('Meta+Enter');
  await expect(dialog).toBeHidden();
  await expect(add).toBeFocused();
  const { entries } = await (await page.request.get('/api/entries')).json();
  expect(entries).toHaveLength(2);
  expect(entries).toEqual(
    expect.arrayContaining([
      expect.objectContaining({
        description: 'Market',
        date: '2024-02-29',
        amount_cents: '-1234',
        source_name: 'Wallet',
        category: expect.objectContaining({ name: 'Food' }),
        labels: [expect.objectContaining({ name: 'Trip' })],
      }),
      expect.objectContaining({
        description: 'Tea',
        date: '2024-02-29',
        amount_cents: '-500',
        source_id: null,
        category: null,
        labels: [],
      }),
    ]),
  );
  await page.goto('/entries');
  const search = page.getByLabel('Search descriptions');
  await search.focus();
  await key('Shift+F2');
  await key('Shift+Equal');
  await expect(search).toHaveValue('+');
  await expect(search).toBeFocused();
  await key('Backspace');
  await key('Tab');
  await key('NumpadAdd');
  await expect(amount).toBeFocused();
  await key('Escape');
  await expect(add).toBeFocused();
  await key('Shift+F2');
  await expect(amount).toBeFocused();
  await key('Escape');
  await expect(add).toBeFocused();
});

test('lost creation response retries once and preserves a second identical purchase', async ({
  page,
}, info) => {
  if (info.project.name === 'phone')
    await page.addInitScript(() =>
      Object.defineProperty(crypto, 'randomUUID', { value: undefined }),
    );
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-keyboard');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await transactionAction(page, 'Add transaction');
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  if (info.project.name === 'phone') await expect(dialog.locator('kbd')).toBeHidden();
  const fill = async () => {
    await dialog.getByLabel('Amount (€)').fill('5');
    await dialog.getByLabel('Description').fill('Recovery coffee');
  };
  await fill();
  await page.route(
    '**/api/transactions',
    async (route) => {
      expect((await route.fetch()).status()).toBe(201);
      await route.abort();
    },
    { times: 1 },
  );
  await dialog.getByText('Save and add another').click();
  await expect(dialog.getByRole('alert')).toContainText('Save not confirmed');
  await page.screenshot({ path: info.outputPath('uncertain-save.png') });
  await dialog.getByText('Retry save and add another').click();
  await expect(dialog.getByLabel('Description')).toHaveValue('');
  await fill();
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).toBeHidden();
  const { entries } = await (await page.request.get('/api/entries')).json();
  expect(
    entries.filter((e: { description: string }) => e.description === 'Recovery coffee'),
  ).toHaveLength(2);
});
