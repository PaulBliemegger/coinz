import { expect, test, type Page } from '@playwright/test';

test.use({ storageState: { cookies: [], origins: [] } });

async function login(page: Page, username: string) {
  await page.goto('/entries');
  await page.getByLabel('Username', { exact: true }).fill(username);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
}

test('first choice, Settings, reload and independent System and Dark modes', async ({
  page,
}, info) => {
  const username = `${info.project.name}-setup-palette`;
  await page.emulateMedia({ colorScheme: 'light' });
  await login(page, username);
  const html = page.locator('html');
  const firstLaunch = page.getByRole('region', { name: 'Choose your appearance' });
  await firstLaunch.getByLabel('Color palette').selectOption('clay');
  await expect(html).toHaveAttribute('data-palette', 'clay');
  await expect(html).toHaveAttribute('data-appearance', 'system');
  await firstLaunch.getByRole('button', { name: 'Use this palette' }).click();
  await expect(firstLaunch).toBeHidden();
  await page.getByRole('button', { name: 'Start fresh', exact: true }).click();
  await page.getByRole('button', { name: 'Start empty', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  await page.reload();
  await expect(html).toHaveAttribute('data-palette', 'clay');
  await expect(html).toHaveCSS('background-color', 'rgb(243, 239, 237)');
  await page.emulateMedia({ colorScheme: 'dark' });
  await expect(html).toHaveCSS('background-color', 'rgb(42, 34, 32)');
  await expect(firstLaunch).toBeHidden();

  const profile = page.locator('summary').filter({ hasText: username });
  await profile.click();
  await page.getByLabel('Appearance', { exact: true }).selectOption('dark');
  await page.getByRole('button', { name: 'Settings', exact: true }).click();
  const settings = page.getByRole('dialog', { name: 'Settings' });
  await settings.getByLabel('Color palette').selectOption('lavender');
  await expect(html).toHaveAttribute('data-appearance', 'dark');
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(html).toHaveCSS('background-color', 'rgb(37, 33, 44)');
  await settings.getByRole('button', { name: 'Close settings' }).click();
  await page.reload();
  await expect(html).toHaveAttribute('data-palette', 'lavender');
  await expect(html).toHaveAttribute('data-appearance', 'dark');
});

test('invalid saved palette falls back and continuing saves the default', async ({
  page,
}, info) => {
  await page.addInitScript(() => {
    if (!localStorage.getItem('coinz.palette')) localStorage.setItem('coinz.palette', 'invalid');
  });
  await login(page, `${info.project.name}-setup-empty`);
  const picker = page.getByRole('region', { name: 'Choose your appearance' });
  await expect(picker.getByLabel('Color palette')).toHaveValue('sage');
  await picker.getByLabel('Color palette').selectOption('sand');
  await picker.getByRole('button', { name: 'Continue with Sage / Chalk' }).click();
  await page.getByRole('button', { name: 'Start fresh', exact: true }).click();
  await page.getByRole('button', { name: 'Start empty', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const catalog = await (await page.request.get('/api/classification')).json();
  expect(catalog).toEqual({ categories: [], labels: [], setup_complete: true });
  await page.reload();
  await expect(page.locator('html')).toHaveAttribute('data-palette', 'sage');
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  await expect(picker).toBeHidden();
});

test('unavailable storage leaves defaults usable', async ({ page }, info) => {
  await page.addInitScript(() => {
    Object.defineProperty(window, 'localStorage', {
      get() {
        throw new DOMException('Storage unavailable', 'SecurityError');
      },
    });
  });
  await login(page, `${info.project.name}-user`);
  await expect(page.getByRole('heading', { name: 'Ledger', exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Choose your appearance' })).toBeHidden();
  await expect(page.locator('html')).toHaveAttribute('data-palette', 'sage');
});
