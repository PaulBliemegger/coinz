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
