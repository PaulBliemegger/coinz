import { navigate, transactionAction } from './navigation';
import { expect, test } from '@playwright/test';

test('categories and labels stay distinct through editing, filtering and archiving', async ({
  page,
}, info) => {
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await navigate(page, 'Categories');
  await page.getByRole('button', { name: 'Choose defaults', exact: true }).click();
  await page.getByRole('button', { name: 'Start empty', exact: true }).click();
  await page.getByRole('button', { name: 'Add category', exact: true }).click();
  await page.getByLabel('New category', { exact: true }).fill('Dining fixture');
  await page.getByRole('button', { name: 'Create category', exact: true }).click();
  await expect(
    page.getByRole('button', { name: 'Edit Dining fixture', exact: true }),
  ).toBeVisible();
  await expect(page.getByRole('heading', { name: 'Categories', exact: true })).toBeVisible();
  await navigate(page, 'Labels');
  await expect(page.getByRole('heading', { name: 'Label library', exact: true })).toBeVisible();
  await page.getByRole('button', { name: 'Add label', exact: true }).click();
  await page.getByLabel('New label', { exact: true }).fill('Italy fixture');
  await page.getByRole('radio', { name: /^blue/i }).check();
  const labelSearch = page.getByRole('searchbox', { name: 'Search labels' });
  await labelSearch.fill('nothing matches this');
  await expect(page.getByText('No matching labels.')).toBeVisible();
  await expect(page.getByLabel('New label', { exact: true })).toHaveValue('Italy fixture');
  await expect(page.getByRole('radio', { name: /^blue/i })).toBeChecked();
  await expect(page.locator('.swatches .label-chip')).toHaveAttribute('data-color', 'blue');
  await page.getByRole('button', { name: 'Clear search', exact: true }).click();
  await page.getByRole('button', { name: 'Create label', exact: true }).click();
  await expect(page.getByRole('button', { name: 'Edit Italy fixture', exact: true })).toBeVisible();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger', exact: true })
    .click();
  await transactionAction(page, 'Add transaction');
  const dialog = page.getByRole('dialog', { name: 'Add a transaction' });
  await dialog.getByLabel('Description', { exact: true }).fill('Synthetic holiday dinner');
  await dialog.getByLabel('Amount (€)', { exact: true }).fill('40');
  await dialog.getByLabel('Date', { exact: true }).fill('07.11.2026');
  await dialog.getByRole('button', { name: /Change category for this entry/ }).click();
  await dialog.getByRole('button', { name: 'Dining fixture', exact: true }).click();
  await dialog.getByRole('button', { name: 'Add labels to this entry', exact: true }).click();
  await dialog.getByRole('button', { name: '+ Italy fixture', exact: true }).click();
  await dialog.getByRole('button', { name: 'Done', exact: true }).click();
  await dialog.locator('summary').filter({ hasText: 'Source (optional)' }).click();
  await dialog.getByRole('button', { name: '+ New source', exact: true }).click();
  await dialog.getByLabel('New source name', { exact: true }).fill('Add source fixture');
  await dialog.getByRole('button', { name: 'Create & select', exact: true }).click();
  await expect(
    dialog.getByRole('combobox', { name: 'Source', exact: true }).locator('option:checked'),
  ).toHaveText('Add source fixture');
  await page.screenshot({ path: info.outputPath('add-transaction.png') });
  await dialog.getByRole('button', { name: 'Save', exact: true }).click();
  await expect(dialog).not.toBeVisible();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('radio', { name: 'Custom', exact: true }).check();
  const row = page
    .getByRole('list', { name: 'Recorded entries' })
    .getByRole('listitem')
    .filter({ hasText: 'Synthetic holiday dinner' });
  await expect(row.getByRole('button', { name: /Change category.*Dining fixture/ })).toBeVisible();
  await expect(row).toContainText('Add source fixture');
  const contentBox = await row.locator('.entry-content').boundingBox();
  const classificationBox = await row.locator('.classification-line').boundingBox();
  expect(contentBox).not.toBeNull();
  expect(classificationBox).not.toBeNull();
  if (info.project.name === 'desktop') {
    expect(classificationBox!.x).toBeGreaterThanOrEqual(contentBox!.x + contentBox!.width);
  } else {
    expect(classificationBox!.y).toBeGreaterThanOrEqual(contentBox!.y + contentBox!.height);
  }

  await row
    .getByRole('button', { name: 'Add labels to Synthetic holiday dinner', exact: true })
    .click();
  await row.getByRole('button', { name: 'All labels…', exact: true }).click();
  await row.getByLabel('Find or create a label').fill('Shared fixture');
  await row.getByRole('button', { name: 'Create “Shared fixture”', exact: true }).click();
  await expect(
    row.getByRole('button', { name: 'Remove label Shared fixture', exact: true }),
  ).toBeAttached();
  await expect(row.getByRole('region', { name: 'Choose labels' })).toBeVisible();
  await row.getByRole('button', { name: 'Done', exact: true }).click();
  await row.locator('.label-chip').filter({ hasText: 'Shared fixture' }).hover();
  await row.getByRole('button', { name: 'Remove label Shared fixture', exact: true }).click();
  await expect(
    row.getByRole('button', { name: 'Remove label Shared fixture', exact: true }),
  ).toHaveCount(0);
  const filters = page.getByRole('region', { name: 'Classification filters' });
  await filters.getByRole('button', { name: /^Labels/ }).click();
  await filters.getByLabel('Italy fixture', { exact: true }).check();
  await expect(page.getByTestId('spending')).toHaveText('€40.00');
  await page.screenshot({
    path: `test-results/classification-${info.project.name}.png`,
    fullPage: true,
  });
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger' })
    .click();
  await navigate(page, 'Categories');
  await navigate(page, 'Labels');
  await page.getByRole('button', { name: 'Archive Italy fixture', exact: true }).click();
  await page.getByLabel('Include archived', { exact: true }).check();
  await expect(
    page.getByRole('button', { name: 'Restore Italy fixture', exact: true }),
  ).toBeVisible();
  await page
    .getByRole('navigation', { name: 'Main navigation' })
    .getByRole('link', { name: 'Ledger', exact: true })
    .click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('radio', { name: 'Custom', exact: true }).check();
  await expect(
    page.getByRole('button', { name: 'Remove label Italy fixture', exact: true }),
  ).toBeAttached();
  await row
    .getByRole('button', { name: 'Edit transaction: Synthetic holiday dinner', exact: true })
    .click();
  const editor = page.getByRole('dialog', { name: 'Edit transaction' });
  const italy = editor.getByRole('button', { name: 'Remove label Italy fixture' });
  await expect(italy).toBeAttached();
  await italy.click();
  const addLabels = editor.getByRole('button', { name: 'Add labels to this entry', exact: true });
  await addLabels.click();
  await editor.getByRole('button', { name: 'All labels…', exact: true }).click();
  await editor.getByRole('button', { name: 'Italy fixture · Archived', exact: true }).click();
  await editor.getByRole('button', { name: 'Done', exact: true }).click();
  await italy.click();
  const categoryTrigger = editor.getByRole('button', { name: /Change category for this entry/ });
  await categoryTrigger.click();
  await editor.getByRole('button', { name: 'Uncategorized', exact: true }).click();
  await editor.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(row.getByRole('button', { name: /Change category.*Uncategorized/ })).toBeVisible();
  await expect(row.getByRole('button', { name: 'Remove label Italy fixture' })).toHaveCount(0);

  const pencil = row.getByRole('button', { name: 'Edit transaction: Synthetic holiday dinner' });
  await pencil.click();
  await editor.getByLabel('Description', { exact: true }).fill('Dinner draft');
  await editor.getByRole('button', { name: '+ New source', exact: true }).click();
  const sourceName = editor.getByLabel('New source name', { exact: true });
  await expect(sourceName).toBeFocused();
  await sourceName.fill('Editor source fixture');
  await sourceName.press('Enter');
  const source = editor.getByRole('combobox', { name: 'Source', exact: true });
  await expect(source.locator('option:checked')).toHaveText('Editor source fixture');
  await expect(editor.getByLabel('Description', { exact: true })).toHaveValue('Dinner draft');
  await editor.getByRole('button', { name: 'Close transaction', exact: true }).click();
  await editor.getByRole('button', { name: 'Discard changes', exact: true }).click();
  await expect(row).toContainText('Add source fixture');
  await pencil.click();
  await expect(source.locator('option:checked')).toHaveText('Add source fixture');
  await source.selectOption({ label: 'Editor source fixture' });

  await categoryTrigger.click();
  const categoryName = editor.getByLabel('Find or create a category', { exact: true });
  await categoryName.fill('Dining fixture');
  await expect(editor.getByRole('button', { name: 'Dining fixture', exact: true })).toBeVisible();
  await expect(editor.getByRole('button', { name: 'Create “Dining fixture”' })).toHaveCount(0);
  await categoryName.fill('Editor category fixture');
  await page.screenshot({ path: info.outputPath('editor-create-category.png') });
  await editor
    .getByRole('button', { name: 'Create “Editor category fixture”', exact: true })
    .click();
  await expect(categoryTrigger).toHaveAccessibleName(/Editor category fixture/);
  await addLabels.click();
  await editor.getByRole('button', { name: 'All labels…', exact: true }).click();
  await editor.getByLabel('Find or create a label').fill('Editor label fixture');
  await editor.getByRole('button', { name: 'Create “Editor label fixture”', exact: true }).click();
  await expect(
    editor.getByRole('button', { name: 'Remove label Editor label fixture' }),
  ).toBeAttached();
  await editor.getByRole('button', { name: 'Done', exact: true }).click();
  await editor.getByRole('button', { name: 'Save changes', exact: true }).click();
  await expect(row).toContainText('Editor source fixture');
  await expect(
    row.getByRole('button', { name: /Change category.*Editor category fixture/ }),
  ).toBeVisible();
  await expect(
    row.getByRole('button', { name: 'Remove label Editor label fixture' }),
  ).toBeAttached();
  expect(errors).toEqual([]);
});
