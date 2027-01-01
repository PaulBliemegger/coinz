import { expect, type Page } from '@playwright/test';

export async function navigate(page: Page, name: string) {
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  await expect(nav).toBeVisible();
  const more = nav.getByRole('button', { name: 'More', exact: true });
  const link = nav.getByRole('link', { name, exact: true });
  if ((await more.isVisible()) && !(await link.isVisible())) await more.click();
  await link.click();
  await expect(nav.locator('a[aria-current="page"]')).toHaveAttribute('aria-label', name);
}

export function transactionTrigger(page: Page, name: 'Add transaction' | 'Import CSV') {
  return page.getByRole('button', { name: new RegExp(`^(${name}|Transaction actions)$`) });
}

export async function transactionAction(page: Page, name: 'Add transaction' | 'Import CSV') {
  const mobile = page.getByRole('button', { name: 'Transaction actions', exact: true });
  const action = page.getByRole('button', { name, exact: true });
  // Some journeys call this immediately after submitting the login form.
  await expect(mobile.or(action).filter({ visible: true }).first()).toBeVisible();
  if (await mobile.isVisible()) await mobile.click();
  await action.click();
}

async function revealMore(page: Page, control: ReturnType<Page['locator']>) {
  const more = page.getByRole('button', { name: 'More', exact: true });
  await expect(more.or(control).filter({ visible: true }).first()).toBeVisible();
  if (!(await control.isVisible())) await more.click();
}

export async function openAccount(page: Page) {
  const profile = page.locator('#account-trigger');
  await revealMore(page, profile);
  await profile.click();
}

export async function openSettings(page: Page) {
  await openAccount(page);
  await page
    .getByRole('region', { name: 'Account controls' })
    .getByRole('button', { name: 'Settings', exact: true })
    .click();
  await expect(
    page.getByRole('heading', { name: 'Settings', exact: true, level: 1 }),
  ).toBeVisible();
}
