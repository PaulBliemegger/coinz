import { transactionAction, transactionTrigger, openAccount, openSettings } from './navigation';
import { expect, test, type Locator, type Page } from '@playwright/test';

const overview = (page: Page) => page.getByRole('heading', { name: 'The bigger picture.' });

async function login(page: Page, username: string) {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(username);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
}

async function continueToSettings(page: Page) {
  await page.getByRole('button', { name: 'Continue with Sage / Chalk' }).click();
  await expect(page.getByRole('heading', { name: 'Restore settings', exact: true })).toBeFocused();
}

async function logout(page: Page) {
  await openAccount(page);
  await page.getByRole('button', { name: 'Log out', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Log in', exact: true })).toBeVisible();
}

test('setup defers to Overview, resumes at the next step, and applies selected starter items', async ({
  page,
}, info) => {
  const username = `${info.project.name}-setup-starters`;
  await login(page, username);
  const firstStep = page.getByRole('heading', { name: 'Choose your appearance', exact: true });
  await expect(firstStep).toBeFocused();
  await page.keyboard.press('Tab');
  await expect(page.getByRole('combobox', { name: 'Color palette', exact: true })).toBeFocused();
  await continueToSettings(page);
  await page.getByRole('button', { name: 'Finish later', exact: true }).click();
  await expect(overview(page)).toBeVisible();
  await expect(transactionTrigger(page, 'Add transaction').first()).toBeEnabled();
  await logout(page);
  await login(page, username);
  await expect(overview(page)).toBeVisible();
  await page.reload();
  await page.getByRole('button', { name: 'Resume setup', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'Restore settings', exact: true })).toBeFocused();
  const starterStep = page.getByRole('heading', {
    name: 'Choose categories and labels',
    exact: true,
  });
  await page.getByRole('button', { name: 'Start fresh', exact: true }).click();
  await expect(starterStep).toBeFocused();
  await page.reload();
  await expect(starterStep).toBeFocused();
  const categories = page.getByRole('group', { name: 'Categories · choose any', exact: true });
  const groceries = categories.getByRole('checkbox', { name: 'Groceries', exact: true });
  await expect(groceries).toBeChecked();
  for (const checkbox of await categories.getByRole('checkbox').all()) await checkbox.uncheck();
  await groceries.check();
  await page.getByRole('checkbox', { name: 'Essential', exact: true }).check();
  const before = await (await page.request.get('/api/classification')).json();
  expect(before).toEqual({ categories: [], labels: [], setup_complete: false });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth)).toBe(true);
  await page.screenshot({ path: info.outputPath('setup-starters.png'), fullPage: true });
  await page.getByRole('button', { name: 'Use selected items and finish', exact: true }).click();
  await expect(overview(page)).toBeVisible();
  const catalog = await (await page.request.get('/api/classification')).json();
  expect(catalog.categories.map((category: { name: string }) => category.name)).toEqual([
    'Groceries',
  ]);
  expect(catalog.labels.map((label: { name: string }) => label.name)).toEqual(['Essential']);
  await logout(page);
  await login(page, username);
  await expect(overview(page)).toBeVisible();
  await expect(page.getByRole('button', { name: 'Resume setup', exact: true })).toHaveCount(0);
});

const snapshot = {
  format: 'coinz-settings',
  version: 1,
  setup_complete: false,
  classifications: [],
  sources: [],
  profiles: [],
  rules: [],
  budgets: [],
};

for (const destination of ['entry', 'overview'] as const) {
  test(`onboarding restores settings before opening ${destination}`, async ({ page }, info) => {
    await login(page, `${info.project.name}-setup-restore-${destination}`);
    await continueToSettings(page);
    const step = page.getByRole('region', { name: 'Restore settings', exact: true });
    const file = step.getByLabel('Settings JSON file', { exact: true });
    const previewButton = step.getByRole('button', { name: 'Preview settings', exact: true });
    const preview = step.getByRole('region', { name: 'Settings restore preview', exact: true });
    if (destination === 'entry') {
      await file.setInputFiles({
        name: 'invalid.json',
        mimeType: 'application/json',
        buffer: Buffer.from('{'),
      });
      await previewButton.click();
      await expect(page.getByRole('alert')).toContainText('Choose a valid Settings JSON file');
    }
    const data =
      destination === 'entry'
        ? {
            ...snapshot,
            sources: [{ id: '3d7e0230-fbad-4039-b5e6-183e553b4970', name: 'Setup fixture source' }],
          }
        : snapshot;
    await file.setInputFiles({
      name: 'coinz-settings.json',
      mimeType: 'application/json',
      buffer: Buffer.from(JSON.stringify(data)),
    });
    await previewButton.click();
    await expect(preview).toBeVisible();
    if (destination === 'entry') {
      await preview.getByRole('button', { name: 'Cancel restore', exact: true }).click();
      await expect(preview).toBeHidden();
      expect(await (await page.request.get('/api/sources')).json()).toEqual([]);
      await previewButton.click();
    }
    await preview.getByRole('button', { name: 'Restore settings', exact: true }).click();
    const restored = page.getByRole('heading', { name: 'Settings restored', exact: true });
    await expect(restored).toBeFocused();
    await page.reload();
    await expect(restored).toBeFocused();
    await expect(file).toHaveCount(0);
    await expect(page.getByRole('button', { name: 'Start fresh', exact: true })).toHaveCount(0);
    if (destination === 'entry') {
      await page.screenshot({
        path: info.outputPath('setup-settings-restored.png'),
        fullPage: true,
      });
      await page.getByRole('button', { name: 'Restore entries', exact: true }).click();
      await expect(
        page.getByRole('region', { name: 'Restore Entry CSV', exact: true }),
      ).toBeVisible();
      const sources = await (await page.request.get('/api/sources')).json();
      expect(sources.map((source: { name: string }) => source.name)).toEqual([
        'Setup fixture source',
      ]);
    } else {
      await page.getByRole('button', { name: 'Go to Overview', exact: true }).click();
      await expect(overview(page)).toBeVisible();
    }
    expect((await (await page.request.get('/api/onboarding')).json()).step).toBe('complete');
  });
}

test('an existing populated account can finish immediately and retain its entries and setup', async ({
  page,
}, info) => {
  const username = `${info.project.name}-setup-existing`;
  await login(page, username);
  await expect(
    page.getByRole('heading', { name: 'Choose your appearance', exact: true }),
  ).toBeFocused();
  await page.getByRole('button', { name: 'Finish setup', exact: true }).click();
  await expect(overview(page)).toBeVisible();
  const catalog = await (await page.request.get('/api/classification')).json();
  expect(catalog.categories.map((category: { name: string }) => category.name)).toEqual([
    'Existing groceries',
  ]);
  const entries = await (
    await page.request.get('/api/entries?q=Existing%20synthetic%20purchase')
  ).json();
  expect(entries.entries).toHaveLength(1);
  await logout(page);
  await login(page, username);
  await expect(overview(page)).toBeVisible();
  await expect(
    page.getByRole('heading', { name: 'Choose your appearance', exact: true }),
  ).toHaveCount(0);
});

test('USD setup and European display persist independently', async ({ page }, info) => {
  const username = info.project.name + '-setup-regional';
  await login(page, username);
  const unit = page.getByRole('combobox', { name: 'Account currency', exact: true });
  await unit.selectOption('USD');
  await expect(unit).toHaveValue('USD');
  await page.getByRole('button', { name: 'Finish later', exact: true }).click();
  async function settings() {
    await openSettings(page);
  }
  await settings();
  await page.getByRole('combobox', { name: 'Number format', exact: true }).selectOption('1.234,56');
  await page.getByRole('combobox', { name: 'Date format', exact: true }).selectOption('DD/MM/YYYY');
  await page.reload();
  await expect(page.getByRole('combobox', { name: 'Number format', exact: true })).toHaveValue(
    '1.234,56',
  );
  await expect(page.getByRole('combobox', { name: 'Date format', exact: true })).toHaveValue(
    'DD/MM/YYYY',
  );
  await page.getByRole('button', { name: '← Back to Overview', exact: true }).click();
  await transactionAction(page, 'Add transaction');
  const form = page.getByRole('dialog', { name: 'Add a transaction' });
  await form.getByLabel('Amount ($)').fill('1234.56');
  await form.getByLabel('Description').fill('Synthetic regional entry');
  const date = form.getByLabel('Date', { exact: true });
  await date.fill('31/02/2026');
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(date).toBeFocused();
  await date.fill('04/03/2026');
  await form.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(form).toBeHidden();
  await page.goto('/entries?start=2026-03-01&end=2026-03-31');
  const row = page.locator('.entry-row').filter({ hasText: 'Synthetic regional entry' });
  await expect(row).toContainText('04/03/2026');
  await expect(row).toContainText('$1.234,56');
  await settings();
  await expect(unit).toHaveValue('USD');
  await expect(unit).toBeDisabled();
  await page.screenshot({ path: info.outputPath('regional.png') });
});

test('large signed CHF figures stay together and marking a transfer clears spending', async ({
  page,
}, info) => {
  await page.setViewportSize({ width: info.project.name === 'phone' ? 320 : 1024, height: 810 });
  await login(page, info.project.name + '-setup-large');
  const unit = page.getByRole('combobox', { name: 'Account currency' });
  await unit.selectOption('CHF');
  await expect(unit).toHaveValue('CHF');
  await page.getByRole('button', { name: 'Finish later' }).click();
  await transactionAction(page, 'Add transaction');
  const dialog = page.getByRole('dialog');
  await dialog.getByLabel('Amount (CHF)').fill('90071992547409.91');
  await dialog.getByLabel('Description').fill('Movement between accounts');
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  async function checkNet(net: Locator) {
    await expect(net).toHaveText('−CHF 90,071,992,547,409.91');
    await expect(async () => {
      const { lines, width } = await net.evaluate((element) => {
        const range = document.createRange();
        range.selectNodeContents(element);
        return {
          lines: Array.from(range.getClientRects(), ({ left, right }) => ({ left, right })),
          width: innerWidth,
        };
      });
      expect(lines).toHaveLength(1);
      expect(lines[0].left).toBeGreaterThanOrEqual(0);
      expect(lines[0].right).toBeLessThanOrEqual(width);
    }).toPass({ timeout: 5000 });
  }
  // Both views show the same amount during navigation.
  await checkNet(page.getByRole('region', { name: 'Recorded activity' }).getByTestId('net'));
  await page.getByRole('link', { name: 'View all' }).click();
  const totals = page.getByLabel('Filtered totals', { exact: true });
  await checkNet(totals.getByTestId('net'));
  await page.getByRole('button', { name: 'Edit transaction: Movement between accounts' }).click();
  await dialog.getByRole('checkbox', { name: 'Internal transfer' }).check();
  await dialog.getByRole('button', { name: 'Save changes' }).click();
  await expect(page.locator('.entry-row')).toContainText('Internal transfer');
  await expect(totals.getByTestId('net')).toHaveText('CHF 0.00');
  await expect(totals.getByTestId('spending')).toHaveText('CHF 0.00');
  await page.screenshot({ path: info.outputPath('transfer.png'), fullPage: true });
});
