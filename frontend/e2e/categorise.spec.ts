import { navigate } from './navigation';
import { expect, test } from '@playwright/test';

test('Focus keeps failures, skips and undo distinct across 101 entries', async ({ page }, info) => {
  test.slow();
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-queue');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const response = await page.request.post('/api/' + path, { headers, data });
    expect(response.ok()).toBeTruthy();
  }
  await post('classification/setup', {
    categories: ['Groceries', 'Transport', 'Utilities & communication'],
    labels: ['Trip'],
  });
  const csv =
    'date,description,amount,external_id\n' +
    Array.from({ length: 101 }, (_, i) => `2026-01-01,Local vendor ${i},-${i + 1}.00,x${i}\n`).join(
      '',
    );
  await post('imports/commit', { csv, decisions: [] });
  await page.goto('/categorise');
  const receipt = page.getByRole('region', { name: 'Current entry' });
  const count = (n: number) =>
    expect(page.getByText(n + ' remaining', { exact: true })).toBeVisible();
  await count(101);
  const first = await receipt.innerText();
  // Drive the first page without a hundred Playwright network round trips.
  const seen = await page
    .getByRole('button', { name: 'Skip', exact: true })
    .evaluate(async (button) => {
      const descriptions = new Set<string>();
      for (let i = 0; i < 100; i++) {
        descriptions.add(document.querySelector('.receipt h3')?.textContent ?? '');
        (button as HTMLButtonElement).click();
        await Promise.resolve();
      }
      return [...descriptions];
    });
  expect(seen).toHaveLength(100);
  await expect(receipt).toBeVisible();
  expect(seen).not.toContain(await receipt.locator('h3').textContent());
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await expect(page.getByText('Only skipped entries remain.')).toBeVisible();
  await count(101);
  const restart = page.waitForRequest('**/api/entries?**');
  let resume!: () => void;
  const paused = new Promise<void>((resolve) => {
    resume = resolve;
  });
  await page.route(
    '**/api/entries?**',
    async (route) => {
      await paused;
      await route.continue();
    },
    { times: 1 },
  );
  await page.getByRole('button', { name: 'Review skipped' }).click();
  await restart;
  try {
    await expect(page.getByText('Finding entries…')).toBeVisible();
    await expect(receipt).toHaveCount(0);
  } finally {
    resume();
  }
  await expect(receipt).toBeVisible();
  expect(await receipt.innerText()).toBe(first);
  const quick = page.locator('.choices button').first();
  const box = await quick.boundingBox();
  await page.locator('body').dispatchEvent('keydown', { key: '1', isComposing: true });
  await count(101);
  await page.route(
    '**/api/transactions/categorise',
    (route) => route.fulfill({ status: 409, json: { error: 'Fixture save failed' } }),
    { times: 1 },
  );
  await page.keyboard.press('1');
  await expect(page.getByRole('alert')).toContainText('Fixture save failed');
  expect(await receipt.innerText()).toBe(first);
  expect(await quick.boundingBox()).toEqual(box);
  if (info.project.name === 'phone') await quick.tap();
  else await page.keyboard.press('1');
  await count(100);
  expect(await quick.boundingBox()).toEqual(box);
  await page.getByRole('button', { name: 'Undo', exact: true }).click();
  await count(101);
  expect(await receipt.innerText()).toBe(first);
  await page.keyboard.press('t');
  const field = page.getByLabel('Search categories');
  await expect(field).toHaveValue('t');
  await field.press('1');
  await count(101);
  await field.fill('Transport');
  await field.press('Enter');
  await count(100);
  await page.reload();
  await count(100);
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await count(100);
  await page.screenshot({ path: info.outputPath('focus.png') });
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await page.getByRole('button', { name: /Local vendor · 100/ }).click();
  await page.getByLabel('Select group').check();
  await page.getByLabel('Category for selection').selectOption({ label: 'Groceries' });
  await page.getByRole('button', { name: 'Apply to 100 selected' }).click();
  await expect(page.getByText('All sorted in this scope.')).toBeVisible();
  await page.getByRole('button', { name: 'Undo 100' }).click();
  await count(100);
});

test('navigation and compact category actions stay reachable', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-navigation');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  if (info.project.name === 'phone') {
    const more = nav.getByRole('button', { name: 'More' });
    await more.press('Enter');
    const ledger = await nav.getByRole('link', { name: 'Ledger' }).boundingBox();
    expect(ledger!.width).toBeGreaterThan(50);
    expect(ledger!.y).toBeGreaterThan(
      (await nav.getByRole('link', { name: 'Rules' }).boundingBox())!.y,
    );
    await page.screenshot({ path: info.outputPath('more.png') });
    await page.keyboard.press('Tab');
    await expect(nav.getByRole('link', { name: 'Trends' })).toBeFocused();
  } else {
    await nav.getByRole('button', { name: 'Collapse sidebar' }).click();
    await page.screenshot({ path: info.outputPath('collapsed.png') });
    await nav.getByRole('button', { name: 'Expand sidebar' }).click();
  }
  await nav.getByRole('link', { name: 'Categories' }).click();
  await page.getByRole('button', { name: 'Add category', exact: true }).click();
  const name = 'Utilities & communication';
  await page.getByLabel('New category', { exact: true }).fill(name);
  await page.getByRole('button', { name: 'Create category' }).click();
  for (const width of info.project.name === 'phone' ? [320, 390] : [1440]) {
    await page.setViewportSize({ width, height: 844 });
    const trigger = page.getByRole('button', { name: 'Actions for ' + name });
    await trigger.focus();
    await page.keyboard.press('Enter');
    await expect(page.getByRole('button', { name: 'Archive', exact: true })).toBeVisible();
    await page.keyboard.press('Escape');
    await expect(trigger).toBeFocused();
    expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
      width,
    );
    await page.screenshot({ path: info.outputPath('categories-' + width + '.png') });
  }
  for (const section of ['Labels', 'Rules']) {
    await navigate(page, section);
    await expect(page.getByRole('heading', { level: 1, name: section })).toBeVisible();
    await page.reload();
    await expect(page.getByRole('heading', { level: 1, name: section })).toBeVisible();
  }
  await page.goBack();
  await expect(page.locator('h1')).toHaveText('Labels');
  await page.goForward();
  await expect(page.locator('h1')).toHaveText('Rules');
  await navigate(page, 'Categories');
  await page.getByRole('button', { name: 'Edit ' + name }).click();
  await expect(page.locator('.classification-manage-form input').first()).toHaveValue(name);
});

test('List applies a reviewed subset and refuses stale selections', async ({ page }, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-list');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await button('Log in').click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const post = async (path: string, data: unknown) => {
    const res = await page.request.post('/api/' + path, { headers, data });
    expect(res.ok()).toBeTruthy();
    return res.json();
  };
  const category = await post('classification', {
    kind: 'category',
    name: 'Groceries',
    color: 'sage',
  });
  const label = await post('classification', { kind: 'label', name: 'Weekend', color: 'blue' });
  const csv =
    'date,description,amount,external_id\n' +
    [1, 2, 3].map((i) => `2026-03-01,Green Market ${i},-${i}.00,market${i}\n`).join('');
  const batch = await post('imports/commit', { csv, decisions: [] });
  const read = async () =>
    (await (await page.request.get('/api/entries')).json()).entries as {
      id: string;
      revision: number;
      category: { name: string } | null;
      labels: { name: string }[];
    }[];
  const original = await read();
  const first = original[0];
  const revision = { 'X-Coinz-Revisions': JSON.stringify({ [first.id]: first.revision }) };
  await page.goto('/categorise?import_batch=' + batch.batch_id);
  await button('List').click();
  async function choose() {
    await page.getByRole('button', { name: /Green Market · 3/ }).click();
    await page.getByLabel('Select group').check();
    await page
      .getByRole('checkbox', { name: /Select Green Market/ })
      .last()
      .uncheck();
    await page.getByLabel('Category for selection').selectOption(category.id);
  }
  await choose();
  const edited = await page.request.post('/api/transactions/classify', {
    headers: { ...headers, ...revision },
    data: { ids: [first.id], action: 'add_labels', label_ids: [label.id] },
  });
  expect(edited.ok()).toBeTruthy();
  await button('Apply to 2 selected').click();
  await expect(page.getByRole('alert')).toContainText('changed');
  await expect(page.getByRole('alert')).toBeFocused();
  expect((await read()).every((e) => !e.category)).toBeTruthy();
  await button('Refresh').click();
  await choose();
  await page.screenshot({ path: info.outputPath('list.png') });
  await button('Apply to 2 selected').click();
  await expect(page.getByText('1 remaining', { exact: true })).toBeVisible();
  const sorted = await read();
  expect(sorted.map((e) => e.category?.name)).toEqual(['Groceries', 'Groceries', undefined]);
  expect(sorted[0].labels[0].name).toBe('Weekend');
  await button('Focus').click();
  await button('Undo 2').click();
  await expect(page.getByText('3 remaining', { exact: true })).toBeVisible();
  expect((await read()).every((e) => !e.category)).toBeTruthy();
});

test('history needs agreement and a reviewed rule only suggests future imports', async ({
  page,
}, info) => {
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-advice');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await button('Log in').click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const r = await page.request.post('/api/' + path, { headers, data });
    expect(r.ok()).toBeTruthy();
    return r.json();
  }
  const category = await post('classification', {
    kind: 'category',
    name: 'Groceries',
    color: 'sage',
  });
  const csv =
    'date,description,amount,external_id\n' +
    [1, 2, 3, 4].map((i) => `2026-03-01,North Foods,-${i}.00,f${i}\n`).join('');
  await post('imports/commit', { csv, decisions: [] });
  await page.goto('/categorise');
  const quick = page.locator('.choices button').first();
  await quick.click();
  await expect(page.getByText('3 remaining', { exact: true })).toBeVisible();
  await expect(button('Review rule')).toHaveCount(0);
  await quick.click();
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  const read = async (path: string) => (await page.request.get('/api/' + path)).json();
  const before = await read('entries');
  const rules = await read('rules');
  await button('Dismiss draft').click();
  expect(await read('entries')).toEqual(before);
  expect(await read('rules')).toEqual(rules);
  await page.getByRole('button', { name: /Use Groceries.*History.*2 recorded/ }).click();
  await button('Review rule').click();
  await expect(button('Save rule')).toBeDisabled();
  await button('Preview matching entries').click();
  await expect(page.getByRole('region', { name: 'Matching entries' })).toContainText(
    '4 matching entries',
  );
  await button('Save rule').click();
  await expect(
    page.getByRole('button', { name: /Use Groceries.*Rule.*North Foods/ }),
  ).toBeVisible();
  expect((await read('entries?unsorted=true')).unsorted_count).toBe(1);
  const next = await post('imports/preview', {
    csv: 'date,description,amount,external_id\n2026-04-01,North Foods,-6.00,next\n',
  });
  expect(next.rows[0].rule_suggestions.category_id).toBe(category.id);
});
