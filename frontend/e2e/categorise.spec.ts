import { navigate, transactionAction } from './navigation';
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
  const nav = page.getByRole('navigation', { name: 'Main navigation' });
  await expect(
    nav.getByRole('link', { name: 'Categorise', exact: true }).locator('linearGradient'),
  ).toHaveCount(1);
  await expect(
    nav.getByRole('link', { name: 'Overview', exact: true }).locator('linearGradient'),
  ).toHaveCount(0);
  await expect(page.locator('.choices linearGradient')).toHaveCount(3);
  const foilIds = await page
    .locator('linearGradient')
    .evaluateAll((icons) => icons.map((icon) => icon.id));
  expect(foilIds.length).toBe(new Set(foilIds).size);

  const count = (n: number) =>
    expect(page.getByText(n + ' remaining', { exact: true })).toBeVisible();
  await count(101);
  const first = await receipt.innerText();
  // Drive the first page without a hundred Playwright network round trips.
  const seen = await page.evaluate(async () => {
    const descriptions = new Set<string>();
    for (let i = 0; i < 100; i++) {
      descriptions.add(document.querySelector('.receipt h3')?.textContent ?? '');
      window.dispatchEvent(new KeyboardEvent('keydown', { key: 'ArrowRight' }));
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
  const beforeSkip = await receipt.locator('h3').textContent();
  await page.getByRole('button', { name: 'Skip', exact: true }).click();
  await count(100);
  await expect(receipt.locator('h3')).not.toHaveText(beforeSkip!);
  await page.getByRole('button', { name: 'Review skipped', exact: true }).click();
  await expect(receipt.locator('h3')).toHaveText(beforeSkip!);
  await expect(receipt).toBeFocused();
  await page.screenshot({ path: info.outputPath('focus.png') });
  await page.getByRole('button', { name: 'List', exact: true }).click();
  await expect(page.getByRole('button', { name: /Local vendor · 100/ })).toHaveAttribute(
    'aria-expanded',
    'true',
  );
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
  await page.screenshot({ path: info.outputPath('focus-before.png') });
  await button('Review 3 similar entries').click();
  await expect(page.getByLabel('Select group')).toBeVisible();
  await expect(page.getByRole('button', { name: /Green Market · 3/ })).toBeFocused();
  await button('Focus').click();
  await expect(page.getByRole('region', { name: 'Current entry' })).toContainText('Green Market');
  await button('List').click();
  async function choose() {
    await expect(page.getByRole('button', { name: /Green Market · 3/ })).toHaveAttribute(
      'aria-expanded',
      'true',
    );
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
  await button('Focus').click();
  await button('Review 3 similar entries').click();
  await page.getByLabel('Select group').check();
  await page
    .getByRole('checkbox', { name: /Select Green Market/ })
    .last()
    .uncheck();
  await page.getByLabel('Filter categories').fill('grocer');
  await expect(page.getByText('2 of 3 available selected', { exact: false })).toBeVisible();
  await page.screenshot({ path: info.outputPath('list.png') });
  await button('Apply to 2 selected').click();
  await expect(page.getByText('1 remaining', { exact: true })).toBeVisible();
  await expect(button('Focus')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByRole('region', { name: 'Current entry' })).toBeFocused();
  await expect(page.getByRole('region', { name: 'Current entry' })).toContainText('Green Market');
  await expect(page.getByRole('complementary', { name: 'Suggested rule' })).toContainText(
    'Contains “Green Market”',
  );
  await page.screenshot({ path: info.outputPath('focus-after.png') });
  const sorted = await read();
  expect(sorted.map((e) => e.category?.name)).toEqual(['Groceries', 'Groceries', undefined]);
  expect(sorted[0].labels[0].name).toBe('Weekend');
  await button('Focus').click();
  await button('Undo 2').click();
  await expect(page.getByText('3 remaining', { exact: true })).toBeVisible();
  expect((await read()).every((e) => !e.category)).toBeTruthy();
  const receipt = page.getByRole('region', { name: 'Current entry' });
  const skipped = await receipt.innerText();
  await button('Skip').click();
  await button('Review 2 similar entries').click();
  await page.getByLabel('Select group').check();
  await page.getByLabel('Category for selection').selectOption(category.id);
  await button('Apply to 2 selected').click();
  await button('Review skipped').click();
  await expect(page.getByText('2 / 3 done')).toBeVisible();
  expect(await receipt.innerText()).toBe(skipped);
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
  await page.screenshot({ path: info.outputPath('history-suggestion.png') });
  await button('Category + label').click();
  await page.keyboard.press('Enter');
  await expect(page.getByText('No more labels available.', { exact: false })).toBeVisible();
  await page.keyboard.press('Shift+Enter');
  const dialog = page.getByRole('dialog', { name: 'Edit transaction' });
  await dialog.getByLabel('Description').fill('Different merchant');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByText(/suggestion changed/)).toBeVisible();
  await expect(page.getByLabel('Search categories')).toBeVisible();
  await page.keyboard.press('Shift+Enter');
  await dialog.getByLabel('Description').fill('North Foods');
  await page.keyboard.press('Control+Enter');
  await expect(page.getByRole('region', { name: 'Current entry' })).toContainText('North Foods');
  await button('Category only').click();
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
  const other = await post('classification', {
    kind: 'category',
    name: 'Transport',
    color: 'blue',
  });
  await post('rules', {
    name: 'Conflicting grocery',
    operator: 'contains',
    pattern: 'Foods',
    category_id: other.id,
    enabled: true,
  });
  await page.reload();
  await expect(page.getByText(/Conflicting or archived/)).toBeVisible();
  await expect(page.getByRole('button', { name: /^Use Groceries/ })).toHaveCount(0);
  await page.keyboard.press('Enter');
  await expect(page.getByText('1 remaining', { exact: true })).toBeVisible();
});

test('Focus ranks a large catalog, keeps pinned keys and undoes only the new label', async ({
  page,
}, info) => {
  test.slow();
  await page.emulateMedia({ colorScheme: info.project.name === 'phone' ? 'dark' : 'light' });
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-pins');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await button('Log in').click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  const read = async (path: string) => await (await page.request.get('/api/' + path)).json();
  async function post(path: string, data: unknown) {
    const response = await page.request.post('/api/' + path, { headers, data });
    expect(response.ok()).toBeTruthy();
  }
  const long = 'Z'.repeat(60);
  await post('classification/setup', {
    categories: [
      ...Array.from({ length: 20 }, (_, i) => 'Category ' + i),
      'Travel',
      'Groceries',
      long,
    ],
    labels: ['Existing', 'Weekend'],
  });
  const catalog = await read('classification');
  const travel = catalog.categories.find((c: { name: string }) => c.name === 'Travel').id;
  const csv =
    'date,description,amount,external_id\n' +
    Array.from(
      { length: 106 },
      (_, i) => '2026-03-01,Branch Market ' + i + ',-' + (i + 1) + '.00,m' + i + '\n',
    ).join('');
  await post('imports/commit', { csv });
  const [first, second, third] = (await read('entries')).entries;
  const seed = await page.request.post('/api/transactions/categorise', {
    headers: {
      ...headers,
      'X-Coinz-Revisions': JSON.stringify({
        [first.id]: first.revision,
        [second.id]: second.revision,
      }),
    },
    data: { ids: [first.id, second.id], category_id: travel },
  });
  expect(seed.ok()).toBeTruthy();
  const labelled = await page.request.post('/api/transactions/classify', {
    headers: { ...headers, 'X-Coinz-Revisions': JSON.stringify({ [third.id]: third.revision }) },
    data: { ids: [third.id], action: 'add_labels', label_ids: [catalog.labels[0].id] },
  });
  expect(labelled.ok()).toBeTruthy();
  await page.goto('/categorise');
  const keys = page.locator('.choices button');
  await expect(keys.first()).toContainText('Travel');
  await expect(page.getByText('0 / 104 done')).toBeVisible();
  await button('Favourites').click();
  await page.getByLabel('Find favourites').fill('ZZZ');
  await page.getByRole('checkbox', { name: long }).check();
  await button('Done').click();
  await expect(page.getByRole('region', { name: 'Current entry' })).toBeFocused();
  await page.reload();
  await expect(keys.first()).toContainText(long);
  await expect(keys.nth(1)).toContainText('Travel');
  if (info.project.name === 'phone') {
    await button('More').tap();
    await page.keyboard.press('1');
    await page.keyboard.press('Escape');
    await expect(button('More')).toHaveAttribute('aria-expanded', 'false');
    await expect(page.getByText('104 remaining', { exact: true })).toBeVisible();
  }
  const label = button('Weekend');
  if (info.project.name === 'phone') await label.tap();
  else await label.click();
  await page.route(
    '**/api/transactions/categorise',
    (route) => route.fulfill({ status: 409, json: { error: 'Synthetic save failed' } }),
    { times: 1 },
  );
  await keys.first().click();
  await expect(page.getByRole('alert')).toContainText('Synthetic save failed');
  await expect(label).toHaveAttribute('aria-pressed', 'true');
  if (info.project.name === 'phone') await keys.first().tap();
  else await page.keyboard.press('1');
  await expect(page.getByText('1 / 104 done')).toBeVisible();
  await expect(keys.first()).toContainText(long);
  const saved = (await read('entries')).entries[2];
  expect(saved.category.name).toBe(long);
  expect(saved.labels).toHaveLength(2);
  await button('Undo both').click();
  await expect(page.getByText('0 / 104 done')).toBeVisible();
  expect((await read('entries')).entries[2].labels.map((l: { name: string }) => l.name)).toEqual([
    'Existing',
  ]);
  expect(await page.evaluate(() => document.documentElement.scrollWidth)).toBeLessThanOrEqual(
    page.viewportSize()!.width,
  );
  await page.screenshot({ path: info.outputPath('large-catalog.png') });
  await button('List').click();
  await button('Next').click();
  await expect(page.getByRole('button', { name: /Branch Market · 4/ })).toHaveAttribute(
    'aria-expanded',
    'true',
  );
  await page.getByLabel('Select group').check();
  await page
    .getByRole('checkbox', { name: /Select Branch Market/ })
    .first()
    .uncheck();
  await page.getByLabel('Filter categories').fill('travel');
  await button('Apply to 3 selected').click();
  await expect(page.getByText(/Page 2 of 2/)).toBeVisible();
  await expect(page.getByText('3 / 104 done')).toBeVisible();
  await button('Undo 3').click();
  await expect(page.getByText('0 / 104 done')).toBeVisible();
  await expect(page.getByText(/Page 2 of 2/)).toBeVisible();
});

test('acceptance: label search, in-queue editing and global actions preserve the task', async ({
  page,
}, info) => {
  test.slow();
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  const action = async (control: ReturnType<typeof button>) => {
    if (info.project.name === 'phone') await control.tap();
    else await control.click();
  };
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-acceptance-two');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await button('Log in').click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const response = await page.request.post('/api/' + path, { headers, data });
    expect(response.ok()).toBeTruthy();
    return response.status() === 204 ? undefined : response.json();
  }
  await post('classification/setup', {
    categories: ['Groceries', 'Leisure', 'Transport'],
    labels: ['Weekend'],
  });
  for (const name of [
    'Birthday',
    'Community',
    'Essential',
    'Long weekend packing list',
    'Travel',
    'Work',
  ])
    await post('classification', { kind: 'label', name, color: 'clay' });
  const batch = await post('imports/commit', {
    csv:
      'date,description,amount,external_id\n' +
      '2026-03-01,Green Market one,-1.00,accept-1\n' +
      '2026-03-01,Green Market two,-2.00,accept-2\n' +
      '2026-03-01,Green Market three,-3.00,accept-3\n',
    decisions: [],
  });
  await page.goto('/categorise?import_batch=' + batch.batch_id);
  const current = page.getByRole('region', { name: 'Current entry' });
  const description = current.locator('h3');
  const remaining = () => expect(page.getByText('3 remaining', { exact: true })).toBeVisible();
  await remaining();
  const original = await description.innerText();
  await action(button('Birthday'));
  await transactionAction(page, 'Add transaction');
  await action(button('Close transaction'));
  await expect(description).toHaveText(original);
  await expect(button('Birthday')).toHaveAttribute('aria-pressed', 'true');
  await transactionAction(page, 'Import CSV');
  await action(button('Close import'));
  await expect(description).toHaveText(original);
  await expect(button('Birthday')).toHaveAttribute('aria-pressed', 'true');
  await action(button('Edit entry'));
  const editor = page.getByRole('dialog', { name: 'Edit transaction' });
  await action(editor.getByRole('button', { name: 'Close transaction' }));
  await expect(button('Birthday')).toHaveAttribute('aria-pressed', 'true');
  await action(button('Edit entry'));
  await editor.getByLabel('Description').fill(original + ' corrected');
  await action(editor.getByRole('button', { name: 'Save changes' }));
  await expect(description).toHaveText(original + ' corrected');
  await expect(button('Birthday')).toHaveAttribute('aria-pressed', 'true');
  if (info.project.name === 'phone') await action(page.locator('.choices button').first());
  else await page.keyboard.press('1');
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await action(button('Undo both'));
  await remaining();

  const search = page.getByRole('combobox', { name: 'Search categories' });
  await page.keyboard.type('lei');
  await expect(search).toHaveValue('lei');
  await expect(page.getByRole('option', { name: 'Leisure' })).toBeVisible();
  await page.keyboard.press('Escape');
  await expect(search).toHaveValue('');
  await search.fill('x1');
  await search.press('Enter');
  await remaining();
  await search.press('Escape');
  await page.keyboard.type('gro');
  await expect(page.getByRole('option', { name: 'Groceries' })).toBeVisible();
  await page.keyboard.press('Enter');
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await action(button('Undo'));
  await remaining();
  if (info.project.name === 'phone')
    await action(page.getByRole('button', { name: /More labels/ }));
  else await page.keyboard.press('@');
  const labelSearch = page.getByRole('combobox', { name: 'Search labels' });
  await labelSearch.fill('ess');
  await labelSearch.press('Escape');
  await expect(labelSearch).toBeHidden();
  if (info.project.name === 'phone')
    await action(page.getByRole('button', { name: /More labels/ }));
  else
    await current.dispatchEvent('keydown', {
      key: '@',
      ctrlKey: true,
      altKey: true,
      modifierAltGraph: true,
    });
  await labelSearch.fill('ess');
  if (info.project.name === 'phone') await action(page.getByRole('option', { name: 'Essential' }));
  else await labelSearch.press('Enter');
  await expect(button('Essential')).toHaveAttribute('aria-pressed', 'true');
  await page.screenshot({ path: info.outputPath('focus-staged.png') });
  if (info.project.name === 'phone') await action(page.locator('.choices button').first());
  else await page.keyboard.press('1');
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await action(button('Undo both'));
  await remaining();

  await action(button('List'));
  const group = page.getByRole('button', { name: /Green Market · 3/ });
  await expect(group).toHaveAttribute('aria-expanded', 'true');
  await expect(button('Apply to 0 selected')).toBeDisabled();
  await page.screenshot({ path: info.outputPath('list-direct.png') });
  await action(page.getByRole('button', { name: /Edit entry: Green Market/ }).first());
  await action(editor.getByRole('button', { name: 'Close transaction' }));
  await expect(group).toHaveAttribute('aria-expanded', 'true');
  if (info.project.name === 'phone') {
    await action(button('Back to groups'));
    await expect(group).toHaveAttribute('aria-expanded', 'false');
    await expect(group).toBeFocused();
  } else {
    await action(group);
    await expect(group).toHaveAttribute('aria-expanded', 'true');
  }

  await page.goto('/entries?import_batch=' + batch.batch_id);
  await action(button('Categorise 3 unsorted'));
  await expect(page.getByText('Selected import · Ledger filters')).toBeVisible();
  await action(button('Birthday'));
  await transactionAction(page, 'Import CSV');
  await action(button('Close import'));
  await expect(button('Birthday')).toHaveAttribute('aria-pressed', 'true');
  await expect(page.getByText('Selected import · Ledger filters')).toBeVisible();
  await expect(current).toBeFocused();
  if (info.project.name === 'phone') await action(page.locator('.choices button').first());
  else await page.keyboard.press('1');
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await action(button('Undo both'));
  await remaining();
  await action(button('Category + label'));
  await action(button('Groceries'));
  await action(button('Toggle Birthday without saving'));
  await expect(current).toBeFocused();
  await action(button('Finish'));
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await action(button('Undo both'));
  await remaining();
  await action(button('Edit entry'));
  await action(editor.getByRole('button', { name: /Change category/ }));
  await action(editor.getByRole('button', { name: 'Leisure', exact: true }));
  await action(editor.getByRole('button', { name: 'Save changes' }));
  await expect(page.getByText('2 remaining', { exact: true })).toBeVisible();
  await expect(current).toBeFocused();
  await expect(description).not.toHaveText(original + ' corrected');
  await expect(page.getByLabel('Search categories')).toBeVisible();
});

test('List keeps its group index beside rows and never applies hidden selections', async ({
  page,
}, info) => {
  await page.goto('/categorise');
  await page.getByLabel('Username', { exact: true }).fill(info.project.name + '-list-index');
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  const button = (name: string) => page.getByRole('button', { name, exact: true });
  await button('Log in').click();
  await expect(page.getByRole('heading', { name: 'Categorise', exact: true })).toBeVisible();
  const headers = {
    'X-CSRF-Token': (await (await page.request.get('/api/session')).json()).csrf_token,
  };
  async function post(path: string, data: unknown) {
    const response = await page.request.post('/api/' + path, { headers, data });
    expect(response.ok()).toBeTruthy();
    return response.json();
  }
  const category = await post('classification', {
    kind: 'category',
    name: 'Groceries',
    color: 'sage',
  });
  const longName = 'Cooperative Market With A Long Merchant Name';
  const csv =
    'date,description,amount,external_id\n' +
    [1, 2, 3].map((i) => `2026-03-01,${longName} ${i},-${i}.00,market${i}\n`).join('') +
    [1, 2].map((i) => `2026-03-02,Corner Bakery ${i},-${i}.00,bakery${i}\n`).join('');
  const batch = await post('imports/commit', { csv, decisions: [] });
  await page.goto('/categorise?import_batch=' + batch.batch_id);
  await button('List').click();
  const index = page.getByRole('region', { name: 'Groups on this page' });
  const market = index.getByRole('button', { name: longName + ' · 3' });
  const bakery = index.getByRole('button', { name: 'Corner Bakery · 2' });
  const marketRows = page.getByRole('checkbox', { name: /Select Cooperative Market/ });
  await expect(market).toHaveAttribute('aria-expanded', 'true');
  await expect(button('Apply to 0 selected')).toBeDisabled();
  if (info.project.name === 'desktop') {
    const groupBounds = (await index.boundingBox())!;
    const detailBounds = (await page
      .getByRole('region', { name: longName, exact: true })
      .boundingBox())!;
    expect(groupBounds.x + groupBounds.width).toBeLessThan(detailBounds.x);
    expect(groupBounds.y).toBeCloseTo(detailBounds.y, 0);
  }
  await marketRows.nth(0).check();
  await marketRows.nth(1).check();
  await expect(button('Apply to 2 selected')).toBeDisabled();
  await page.getByLabel('Category for selection').selectOption(category.id);
  if (info.project.name === 'desktop') {
    await market.focus();
    await page.keyboard.press('ArrowDown');
    await expect(bakery).toBeFocused();
  } else {
    await bakery.click();
  }
  await expect(marketRows).toHaveCount(0);
  await expect(button('Apply to 0 selected')).toBeDisabled();
  await page.getByLabel('Select group').check();
  await page.getByLabel('Category for selection').selectOption(category.id);
  await button('Apply to 2 selected').click();
  await expect(page.getByText('3 remaining', { exact: true })).toBeVisible();
  await expect(bakery).toHaveCount(0);
  await expect(market).toHaveAttribute('aria-expanded', 'true');
  const read = async () =>
    (await (await page.request.get('/api/entries')).json()).entries as {
      description: string;
      category: { name: string } | null;
    }[];
  expect(
    (await read())
      .filter((e) => e.category)
      .map((e) => e.description)
      .sort(),
  ).toEqual(['Corner Bakery 1', 'Corner Bakery 2']);
  await button('Undo 2').click();
  await expect(page.getByText('5 remaining', { exact: true })).toBeVisible();
  await expect(bakery).toBeVisible();
  expect((await read()).every((e) => !e.category)).toBeTruthy();
  await button('Focus').click();
  await expect(page.getByText('Selected import', { exact: true })).toBeVisible();
  await expect(page.getByRole('region', { name: 'Current entry' })).toBeFocused();
});
