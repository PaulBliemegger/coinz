import { revisionHeaders } from './revisions.ts';
import { expect, test, type Page } from '@playwright/test';

async function chooseMonth(page: Page, year: string, month: string) {
  await page
    .getByRole('group', { name: 'Overview month', exact: true })
    .locator('.month-trigger')
    .click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill(year);
  await page
    .getByRole('group', { name: 'Choose overview month', exact: true })
    .getByRole('button', { name: `${month} ${year}`, exact: true })
    .click();
}

async function pauseRead(page: Page, url: string) {
  let release!: () => void;
  const ready = new Promise<void>((resolve) => (release = resolve));
  await page.route(url, async (route) => {
    await ready;
    await route.fallback();
  });
  return release;
}

test('monthly category spending links to its records, including archived and uncategorized', async ({
  page,
}, info) => {
  test.setTimeout(60_000);
  const errors: string[] = [];
  page.on('pageerror', (error) => errors.push(error.message));
  await page.clock.setFixedTime(new Date(2026, 11, 12, 12));
  await page.goto('/');
  await page.getByLabel('Username', { exact: true }).fill(`${info.project.name}-user`);
  await page.getByLabel('Password', { exact: true }).fill('synthetic-browser-password');
  await page.getByRole('button', { name: 'Log in', exact: true }).click();
  await expect(page.getByRole('heading', { name: 'The bigger picture.' })).toBeVisible();
  const token = (await (await page.request.get('/api/session')).json()).csrf_token;
  async function post(path: string, data: unknown) {
    const response = await page.request.post(`/api${path}`, {
      headers: { 'X-CSRF-Token': token, ...(await revisionHeaders(page, path)) },
      data,
    });
    expect(response.ok(), `${path}: ${response.status()} ${await response.text()}`).toBeTruthy();
    return response.status() === 204 ? undefined : response.json();
  }
  // The native test server owns only fresh temporary synthetic data.
  for (;;) {
    const existing = await (await page.request.get('/api/entries?page_size=100')).json();
    if (!existing.entries.length) break;
    await post('/transactions/bulk-delete', {
      ids: existing.entries.map((entry: { id: string }) => entry.id),
    });
  }
  const catalog = await (await page.request.get('/api/classification')).json();
  const existingActiveCount = catalog.categories.filter(
    (category: { archived: boolean }) => !category.archived,
  ).length;
  await post('/classification', {
    kind: 'category',
    name: 'Insights unused category',
    color: 'sage',
  });
  const ids: string[] = [];
  for (const [index, amount] of ['60', '50', '40', '30', '20', '10', '5'].entries()) {
    const category = await post('/classification', {
      kind: 'category',
      name: `Insights fixture ${index}`,
      color: 'sage',
    });
    const entry = await post('/transactions', {
      date: '2026-11-30',
      description: `Insights spending ${index}`,
      kind: 'expense',
      amount,
    });
    ids.push(category.id);
    await post('/transactions/classify', {
      ids: [entry.id],
      action: 'set_category',
      category_id: category.id,
    });
  }
  await post('/transactions', {
    date: '2026-11-01',
    description: 'Insights unclassified',
    kind: 'expense',
    amount: '2.50',
  });
  const income = await post('/transactions', {
    date: '2026-11-01',
    description: 'Insights income',
    kind: 'income',
    amount: '200',
  });
  await post('/transactions/classify', {
    ids: [income.id],
    action: 'set_category',
    category_id: ids[0],
  });
  const archived = await page.request.put(`/api/classification/${ids[0]}`, {
    headers: { 'X-CSRF-Token': token },
    data: { name: 'Insights fixture 0', color: 'sage', archived: true },
  });
  expect(archived.ok()).toBeTruthy();
  await post('/transactions', {
    date: '2026-12-01',
    description: 'Insights following month',
    kind: 'expense',
    amount: '999',
  });
  for (const [month, target] of [
    ['2026-11', '0'],
    ['2026-12', '100'],
  ]) {
    const current = await page.request.get(`/api/budgets/${month}?as_of=2026-12-31`);
    expect(current.ok(), await current.text()).toBeTruthy();
    const { revision } = await current.json();
    const response = await page.request.put(`/api/budgets/${month}`, {
      headers: { 'X-CSRF-Token': token },
      data: {
        revision,
        savings: '0',
        categories: [{ category_id: ids[1], amount: target }],
        income: [
          {
            name: 'Synthetic salary',
            amount: month === '2026-11' ? '250' : '300',
            complete: false,
            transaction_ids: [],
          },
        ],
      },
    });
    expect(response.ok(), await response.text()).toBeTruthy();
  }
  await page.reload();
  await chooseMonth(page, '2026', 'November');
  const panel = page.getByRole('region', { name: 'Spending by category', exact: true });
  await expect(page.getByTestId('spending')).toHaveText('€217.50');
  await expect(panel.getByRole('listitem')).toHaveCount(8);
  const planCard = page.getByRole('region', { name: 'Monthly plan' });
  await expect(planCard).toContainText('Through 30.11.2026');
  await expect(planCard).toContainText('€50.00 over');
  await expect(planCard).toContainText('€50.00 recorded · €0.00 target');
  await expect(planCard.getByRole('link', { name: 'Edit plan', exact: true })).toHaveAttribute(
    'href',
    '/budgets?month=2026-11',
  );
  await expect(planCard).toContainText('€50.00 below expected');
  await expect(planCard).toContainText('€200.00 recorded · €250.00 expected');
  await expect(planCard).toContainText('Spending with no target €167.50');
  await expect(planCard).toContainText('Planned savings €0.00');
  const overviewDonut = page.getByRole('region', { name: 'November 2026 spending split' });
  await expect(
    overviewDonut.getByRole('link', { name: 'Insights fixture 0: €60.00. View entries.' }),
  ).toBeVisible();
  await expect(overviewDonut.locator('.donut-total')).toContainText('€217.50');
  const bar = panel.getByRole('link', { name: /Insights fixture 0/ });
  const slice = overviewDonut.getByRole('link', {
    name: 'Insights fixture 0: €60.00. View entries.',
  });
  if (info.project.name === 'desktop') {
    await bar.focus();
    await expect(slice).toHaveClass(/highlighted/);
    await slice.focus();
    await expect(bar).toHaveClass(/highlighted/);
    await bar.hover();
    await expect(slice).toHaveClass(/highlighted/);
    const smallSlice = overviewDonut.getByRole('link', {
      name: 'Insights fixture 6: €5.00. View entries.',
    });
    await overviewDonut.locator('svg').scrollIntoViewIfNeeded();
    const point = await smallSlice.locator('circle').evaluate((circle) => {
      const segment = Number(circle.getAttribute('stroke-dasharray')?.split(' ')[0]);
      const offset = -Number(circle.getAttribute('stroke-dashoffset'));
      const angle = ((offset + segment / 2) / 100) * 2 * Math.PI - Math.PI / 2;
      const bounds = circle.closest('svg')!.getBoundingClientRect();
      const radius = (15.915494309 / 42) * bounds.width;
      return {
        x: bounds.left + bounds.width / 2 + Math.cos(angle) * radius,
        y: bounds.top + bounds.height / 2 + Math.sin(angle) * radius,
      };
    });
    await page.mouse.move(point.x, point.y);
    await expect(panel.getByRole('link', { name: /Insights fixture 6/ })).toHaveClass(
      /highlighted/,
    );
    await page.mouse.move(0, 0);
  }
  await page
    .getByRole('region', { name: 'Recorded activity' })
    .getByRole('link', { name: '9 entries' })
    .focus();
  await page.screenshot({ path: info.outputPath('overview-plan.png'), fullPage: true });
  await planCard.screenshot({ path: info.outputPath('overview-plan-card.png') });
  await expect(panel.getByRole('link', { name: /Insights fixture 0/ })).toContainText('No target');
  await expect(panel.getByRole('link', { name: /Insights fixture 0/ })).not.toContainText('27.6%');
  await expect(panel.getByRole('link', { name: /Insights fixture 1/ })).toContainText(
    '€50.00 over · €0.00 target',
  );
  await expect(panel.getByRole('link', { name: /Insights fixture 0/ })).toContainText('Archived');
  await expect(panel.getByRole('link', { name: /1 uncategorized spending entry/ })).toBeVisible();
  const emptyCount = existingActiveCount + 1;
  await expect(
    panel.getByText(
      `${emptyCount} active ${emptyCount === 1 ? 'category' : 'categories'} without spending`,
      {
        exact: true,
      },
    ),
  ).toBeVisible();
  const columns = await panel
    .locator('ol')
    .evaluate((list) => getComputedStyle(list).gridTemplateColumns.split(' ').length);
  expect(columns).toBe(info.project.name === 'desktop' ? 2 : 1);
  await panel.screenshot({ path: info.outputPath('overview-all-categories.png') });
  await page.emulateMedia({ colorScheme: 'dark' });
  await panel.screenshot({ path: info.outputPath('overview-all-categories-dark.png') });
  await page.emulateMedia({ colorScheme: 'light' });

  const overviewHeight = (await panel.boundingBox())!.height;
  const releaseOverview = await pauseRead(page, '**/api/dashboard?month=2026-12');
  try {
    await page
      .getByRole('group', { name: 'Overview month' })
      .getByRole('button', { name: 'Next month' })
      .click();
    await expect(panel.getByRole('status')).toHaveText('Loading category spending…');
    await expect(panel.getByRole('link')).toHaveCount(0);
    expect((await panel.boundingBox())!.height).toBeCloseTo(overviewHeight, 0);
  } finally {
    releaseOverview();
  }
  await expect(panel.getByRole('status')).toHaveCount(0);
  await chooseMonth(page, '2026', 'November');

  await page.getByRole('link', { name: 'Explore Trends' }).click();
  await expect(page).toHaveURL(/\/insights\?month=2026-11$/);
  await expect(
    page.getByRole('heading', { name: 'Follow the patterns.', exact: true }),
  ).toBeVisible();
  await expect(
    page.locator('nav[aria-label="Main navigation"] a[aria-label="Trends"]'),
  ).toHaveAttribute('aria-current', 'page');
  await expect(panel).toHaveCount(0);
  await page.getByRole('link', { name: 'Overview', exact: true }).click();
  await chooseMonth(page, '2026', 'November');
  await panel.getByRole('link', { name: /1 uncategorized spending entry/ }).click();
  await expect(page.getByTestId('spending')).toHaveText('€2.50');
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await page.getByRole('button', { name: /^Categories/ }).click();
  await expect(page.getByLabel('Uncategorized', { exact: true })).toBeChecked();
  // The open filter must never cover the bottom bar. Navigate without dismissing it.
  const overviewLink = page.getByRole('link', { name: 'Overview', exact: true });
  if (info.project.name === 'phone') await overviewLink.tap();
  else await overviewLink.click();
  await chooseMonth(page, '2025', 'January');
  await expect(panel).toContainText('No spending recorded for January 2025 yet.');
  await expect(panel.getByRole('link')).toHaveCount(0);
  await page.route(
    '**/api/budgets/yearly/2026',
    (route) => route.fulfill({ status: 404, json: { error: 'That record was not found.' } }),
    { times: 1 },
  );
  const releaseAnnual = await pauseRead(page, '**/api/dashboard?month=2026-11');
  await page.goto('/insights?month=2026-11');
  const trends = page.getByRole('region', { name: 'Monthly trends', exact: true });
  const flow = trends.getByRole('region', { name: 'Income and expenses over time', exact: true });
  const categoryTrend = trends.getByRole('region', {
    name: 'Category spending over time',
    exact: true,
  });
  const annualTotal = trends.locator('.annual-total');
  let annualHeight: number;
  try {
    await expect(annualTotal).toHaveAttribute('aria-busy', 'true');
    annualHeight = (await annualTotal.boundingBox())!.height;
  } finally {
    releaseAnnual();
  }
  await expect(annualTotal).toHaveAttribute('aria-busy', 'false');
  expect((await annualTotal.boundingBox())!.height).toBeCloseTo(annualHeight, 0);
  await expect(flow).toBeVisible();
  if (info.project.name === 'phone') {
    const plot = flow.getByRole('region', { name: /chart; scroll for more months/ });
    await expect.poll(() => plot.evaluate((element) => element.scrollLeft)).toBeGreaterThan(0);
  }
  const performance = page.getByRole('region', { name: 'Budget performance' });
  await expect(performance.locator('.month-trigger')).toHaveCount(0);
  await expect(page.getByRole('heading', { name: 'Year overview', exact: true })).toBeVisible();
  await expect(
    trends
      .locator('.trend-panel')
      .filter({ has: page.getByRole('group', { name: 'Trend category', exact: true }) })
      .locator('.month-trigger'),
  ).toHaveCount(0);
  await expect(performance.getByRole('alert')).toContainText(
    'Check that the backend is up to date',
  );
  await performance.getByRole('button', { name: 'Retry budget performance' }).click();
  const budgetRows = performance.getByRole('row');
  const novemberBudget = performance.locator('#budget-month-2026-11');
  const decemberBudget = performance.locator('#budget-month-2026-12');
  await expect(budgetRows).toHaveCount(13);
  await page.emulateMedia({ colorScheme: 'dark' });
  const annualBudget = performance.getByRole('region', { name: 'Annual budget comparison table' });
  const paper = await page
    .locator('nav[aria-label="Main navigation"]')
    .evaluate((node) => getComputedStyle(node).backgroundColor);
  await expect(annualBudget).toHaveCSS('background-color', paper);
  await expect(annualBudget.getByRole('columnheader', { name: 'Month', exact: true })).toHaveCSS(
    'background-color',
    paper,
  );
  await annualBudget.screenshot({ path: info.outputPath('annual-budget-dark.png') });
  await page.emulateMedia({ colorScheme: 'light' });
  await expect(novemberBudget.getByRole('cell')).toHaveText([
    '€50.00 over',
    '€50.00',
    '€0.00',
    '€167.50',
  ]);
  await expect(budgetRows.filter({ hasText: 'October 2026' })).toContainText('No plan');
  await page.route(
    '**/api/budgets/2026-12?*',
    (route) =>
      route.fulfill({ status: 503, json: { error: 'Synthetic monthly comparison failure' } }),
    { times: 1 },
  );
  await flow.getByRole('button', { name: /^Expenses, December 2026:/ }).click();
  await expect(decemberBudget).toBeFocused();
  const decemberComparison = performance.getByRole('region', {
    name: 'Budget comparison for December 2026',
    exact: true,
  });
  await expect(decemberComparison.getByRole('alert')).toContainText(
    'Synthetic monthly comparison failure',
  );
  await decemberComparison.getByRole('button', { name: 'Retry monthly comparison' }).click();
  await expect(decemberComparison).toContainText('€100.00 left');
  await expect(decemberComparison).toContainText(
    'Spending without a target, including Uncategorized €999.00',
  );
  await expect(
    page
      .getByRole('group', { name: 'Spending splits month', exact: true })
      .locator('.month-trigger'),
  ).toContainText('December 2026');
  await expect(page).toHaveURL(/\/insights/);
  await expect(decemberBudget.getByRole('cell')).toHaveText([
    '€100.00 left',
    '€0.00',
    '€100.00',
    '€999.00',
  ]);
  await flow.getByRole('button', { name: /^Income, November 2026:/ }).click();
  await expect(novemberBudget).toBeFocused();
  await expect(decemberComparison).toHaveCount(0);
  const novemberComparison = performance.getByRole('region', {
    name: 'Budget comparison for November 2026',
    exact: true,
  });
  await expect(novemberComparison).toContainText('Insights fixture 1');
  await expect(novemberComparison).toContainText('€50.00 over');
  await expect(
    novemberComparison.getByRole('link', { name: '€50.00', exact: true }),
  ).toHaveAttribute('href', new RegExp(`category_ids=${ids[1]}`));
  expect(
    await novemberComparison.evaluate((element) => element.scrollWidth <= element.clientWidth),
  ).toBe(true);
  await novemberComparison.screenshot({ path: info.outputPath('budget-month-expanded.png') });
  await performance.getByRole('button', { name: 'November 2026', exact: true }).click();
  await expect(novemberComparison).toHaveCount(0);
  await performance.getByRole('button', { name: 'October 2026', exact: true }).click();
  await expect(
    performance.getByRole('region', { name: 'Budget comparison for October 2026', exact: true }),
  ).toContainText('No saved plan');
  await performance.getByRole('button', { name: 'October 2026', exact: true }).click();
  await performance.getByRole('button', { name: 'November 2026', exact: true }).click();
  await performance.getByRole('button', { name: 'November 2026', exact: true }).click();
  await expect(
    page
      .getByRole('group', { name: 'Spending splits month', exact: true })
      .locator('.month-trigger'),
  ).toContainText('November 2026');
  const categoryPanel = trends.locator('.trend-panel').filter({
    has: page.getByRole('group', { name: 'Trend category', exact: true }),
  });
  await expect(categoryTrend).toBeVisible();
  const categoryHeight = (await categoryPanel.boundingBox())!.height;
  const releaseCategory = await pauseRead(page, '**/api/insights/trends?**category_id=**');
  try {
    await trends.getByRole('radio', { name: 'Insights fixture 0 · Archived', exact: true }).check();
    await expect(categoryPanel.getByRole('status')).toHaveText('Loading category trend…');
    await expect(categoryTrend).toHaveCount(0);
    await expect(flow).toBeVisible();
    expect((await categoryPanel.boundingBox())!.height).toBeCloseTo(categoryHeight, 0);
    await categoryPanel.screenshot({ path: info.outputPath('category-trend-loading.png') });
  } finally {
    releaseCategory();
  }
  await expect(categoryTrend).toContainText('Insights fixture 0');
  await expect(categoryTrend.locator('.target-marker')).toHaveCount(0);
  await page.route(
    '**/api/insights/trends*',
    (route) => route.fulfill({ status: 503, json: { error: 'Synthetic trend read failure' } }),
    { times: 1 },
  );
  await trends.getByRole('radio', { name: 'Insights fixture 1', exact: true }).check();
  await expect(trends).toContainText('Synthetic trend read failure');
  await expect(flow).toHaveCount(0);
  await trends.getByRole('button', { name: 'Retry trends', exact: true }).click();
  await expect(flow.getByRole('button', { name: /^Income, / })).toHaveCount(12);
  await expect(flow.locator('.target-marker')).toHaveCount(0);
  await expect(categoryTrend.locator('.target-marker')).toHaveCount(2);
  const zero = categoryTrend.getByRole('link', { name: /November 2026: €50.00.*Target: €0.00/ });
  const planned = categoryTrend.getByRole('link', {
    name: /December 2026: €0.00.*Target: €100.00/,
  });
  await expect(zero.locator('.target-marker')).toHaveCSS('bottom', '0px');
  await expect(planned.locator('.target-marker')).toBeVisible();
  await categoryTrend.screenshot({ path: info.outputPath('category-targets.png') });
  await trends.getByRole('radio', { name: 'Insights fixture 0 · Archived', exact: true }).check();
  await expect(categoryTrend).toContainText('Insights fixture 0');
  await expect(
    categoryTrend
      .getByRole('link', { name: /^Expenses, Insights fixture 0, November 2026:/ })
      .locator('.category-amount'),
  ).toHaveText('€60.00');
  const splits = page.getByRole('region', { name: 'Monthly expense splits' });
  const monthlyDonut = splits.getByRole('region', { name: 'November 2026', exact: true });
  await expect(monthlyDonut.locator('.donut-total')).toContainText('€217.50');
  await expect(splits.getByRole('region', { name: 'Average month' })).toBeVisible();
  const splitPicker = splits.getByRole('group', { name: 'Spending splits month', exact: true });
  await expect(splitPicker).toContainText('November 2026');
  const splitTrigger = splitPicker.locator('.month-trigger');
  await splitTrigger.evaluate((element) => element.scrollIntoView({ block: 'center' }));
  await splitTrigger.click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2025');
  const releaseSplit = await pauseRead(page, '**/api/insights/split?month=2025-01&**');
  const splitY = (await splitTrigger.boundingBox())!.y;
  try {
    await page
      .getByRole('group', { name: 'Choose spending splits month', exact: true })
      .getByRole('button', { name: 'January 2025', exact: true })
      .click();
    await expect(splits.getByRole('status')).toHaveText('Loading spending splits…');
    await expect(splitTrigger).toBeFocused();
    expect((await splitTrigger.boundingBox())!.y).toBeCloseTo(splitY, 0);
    await page.screenshot({ path: info.outputPath('spending-splits-loading.png') });
  } finally {
    releaseSplit();
  }
  await expect(splits.getByRole('region', { name: 'January 2025', exact: true })).toContainText(
    'No expenses in the selected months.',
  );
  await expect(page.getByRole('spinbutton', { name: 'Calendar year', exact: true })).toHaveValue(
    '2026',
  );
  await expect(
    categoryTrend.getByRole('link', { name: /^Expenses, Insights fixture 0, November 2026:/ }),
  ).toBeVisible();
  await splitPicker.locator('.month-trigger').click();
  await page.getByRole('spinbutton', { name: 'Year', exact: true }).fill('2026');
  await page
    .getByRole('group', { name: 'Choose spending splits month', exact: true })
    .getByRole('button', { name: 'November 2026', exact: true })
    .click();
  await expect(monthlyDonut.locator('.donut-total')).toContainText('€217.50');
  const categoryChoices = trends.getByRole('group', { name: 'Trend category', exact: true });
  await categoryChoices
    .getByRole('radio', { name: 'Insights fixture 0 · Archived', exact: true })
    .focus();
  await page.keyboard.press('ArrowRight');
  await expect(
    categoryChoices.getByRole('radio', { name: 'Insights fixture 1', exact: true }),
  ).toBeChecked();
  await categoryChoices
    .getByRole('radio', { name: 'Insights fixture 0 · Archived', exact: true })
    .check();
  await expect(categoryTrend).toContainText('Insights fixture 0');
  await page.screenshot({ path: info.outputPath('insights-trends.png'), fullPage: true });
  expect(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth)).toBe(
    true,
  );
  await flow.getByText('Exact figures: income and expenses').click();
  await flow
    .getByRole('row')
    .filter({ hasText: 'November 2026' })
    .getByRole('link', { name: '€200.00', exact: true })
    .click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Income', exact: true })).toBeChecked();
  await expect(page.getByTestId('income')).toHaveText('€200.00');
  await expect(page.getByTestId('spending')).toHaveText('€0.00');
  await expect(page.getByLabel('From', { exact: true })).toHaveValue('01.11.2026');
  await expect(page.getByLabel('Through', { exact: true })).toHaveValue('30.11.2026');
  await page.goto('/insights?month=2026-11');
  await trends.getByRole('radio', { name: 'Insights fixture 0 · Archived', exact: true }).check();
  await categoryTrend
    .getByRole('link', { name: /^Expenses, Insights fixture 0, November 2026:/ })
    .click();
  if (page.viewportSize()!.width <= 760)
    await page.getByRole('button', { name: 'Filters', exact: true }).click();
  await expect(page.getByRole('radio', { name: 'Expenses', exact: true })).toBeChecked();
  await expect(page.getByTestId('spending')).toHaveText('€60.00');
  await expect(page.getByLabel('From', { exact: true })).toHaveValue('01.11.2026');
  await page.goto('/insights?month=2026-11');
  await performance.getByRole('button', { name: 'November 2026', exact: true }).click();
  await performance.getByRole('link', { name: 'Edit November 2026 plan' }).click();
  await expect(page).toHaveURL(/\/budgets\?month=2026-11$/);
  await expect(page.locator('.month-trigger')).toContainText('November 2026');
  expect(errors).toEqual([]);
});
