<script lang="ts">
  import { reportMonth, chooseMonth } from './month-navigation.ts';
  import { spendingEntriesPath } from './category-spending.ts';
  import { copy } from '#lib/voice.ts';
  import LabelChip from '#lib/features/classification/LabelChip.svelte';
  import { resolve } from '$app/paths';
  import { api, ApiError, type DashboardData } from '#lib/api.ts';
  import { localDate, money, dateLabel, monthLabel } from '#lib/money.ts';
  import ReportFrame from '#lib/components/ReportFrame.svelte';
  import ExpenseDonut from '../insights/ExpenseDonut.svelte';
  import type { ClassificationCatalog } from '../classification/types.ts';
  import BudgetComparison from '../budgets/BudgetComparison.svelte';
  import type { BudgetPlan } from '../budgets/types.ts';
  import { monthEnd, type CategoryPreviewSource } from './category-spending.ts';
  import MonthPicker from './MonthPicker.svelte';
  import MonthlySummary from './MonthlySummary.svelte';
  import SpendingByCategory from './SpendingByCategory.svelte';
  let {
    reportFailed = $bindable(false),
    refresh,
    catalog,
    onadd,
    onimport,
    onunauthorized,
  }: {
    onunauthorized: () => void;
    reportFailed?: boolean;
    refresh: number;
    catalog: ClassificationCatalog;
    onadd: () => void;
    onimport: () => void;
  } = $props();
  let month = $state(reportMonth(new URL(window.location.href)) ?? localDate().slice(0, 7));
  let data = $state<DashboardData | null>(null);
  let report = $derived(data?.month === month ? data : null);
  let plan = $state<BudgetPlan | null>(null);
  let planError = $state('');
  let planRetry = $state(0);
  let monthPlan = $derived(plan?.month === month ? plan : null);
  let categoryPlan = $state<BudgetPlan | null>(null);
  $effect(() => {
    if (report) categoryPlan = monthPlan;
  });
  let categoryTargets = $derived(
    categoryPlan && categoryPlan.month === data?.month
      ? new Map(categoryPlan.categories.map((row) => [row.category.id, row]))
      : null,
  );
  $effect(() => {
    const chosen = month;
    void refresh;
    void planRetry;
    let active = true;
    planError = '';
    api<BudgetPlan>(`/budgets/${chosen}?as_of=${monthEnd(chosen)}`)
      .then((value) => {
        if (active) plan = value;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else {
          plan = null;
          planError = cause instanceof Error ? cause.message : 'Could not load the plan.';
        }
      });
    return () => {
      active = false;
    };
  });
  let colorKeys = $derived([
    'uncategorized',
    ...catalog.categories.map((category) => category.id).sort(),
  ]);
  let slices = $derived(
    data?.spending_categories.map(({ category, spending_cents }) => ({
      category,
      amount_cents: spending_cents,
    })) ?? [],
  );
  let emptyCategoryCount = $derived.by(() => {
    const withSpending = new Set(data?.spending_categories.map((item) => item.category?.id));
    return catalog.categories.filter(
      (category) => !category.archived && !withSpending.has(category.id),
    ).length;
  });
  let hoveredCategory = $state<string | null>(null);
  let focusedCategory = $state<string | null>(null);
  let activeCategory = $derived(hoveredCategory ?? focusedCategory);
  function previewCategory(key: string | null, source: CategoryPreviewSource) {
    if (source === 'pointer') hoveredCategory = key;
    else focusedCategory = key;
  }
  let error = $state('');
  let retry = $state(0);
  $effect(() => {
    const chosen = month;
    hoveredCategory = null;
    focusedCategory = null;
    void refresh;
    void retry;
    let active = true;
    error = '';
    reportFailed = false;
    api<DashboardData>(`/dashboard?month=${encodeURIComponent(chosen)}`)
      .then((value) => {
        if (active) data = value;
      })
      .catch((cause) => {
        if (active && cause instanceof ApiError && cause.status === 401) onunauthorized();
        else if (active) {
          reportFailed = true;
          data = null;
          error = cause instanceof Error ? cause.message : 'Could not load the dashboard.';
        }
      });
    return () => {
      active = false;
    };
  });
</script>

<div class="month-toolbar">
  <MonthPicker value={month} onchange={(value) => (month = chooseMonth(value))} />
  <div class="dashboard-actions">
    <button class="button" onclick={onimport}>Import CSV</button>
    <button
      id="add-transaction"
      aria-keyshortcuts="Shift+F2"
      class="button primary"
      onclick={onadd}
    >
      <span aria-hidden="true">+</span> Add transaction <kbd aria-hidden="true">Shift+F2</kbd>
    </button>
  </div>
</div>
{#if error}<p class="error" role="alert">
    Could not refresh Overview. {error}
    <button class="button" onclick={() => retry++}>Retry</button>
  </p>
{:else}
  {#if !report}<p class="sr-only" role="status">Loading recorded activity…</p>{/if}
  <div class="month-overview">
    <MonthlySummary {month} totals={report?.monthly ?? null} />
    <section class="plan-card" aria-labelledby="plan-heading">
      <h2 id="plan-heading">Monthly plan</h2>
      <BudgetComparison {month} plan={monthPlan} error={planError} onretry={() => planRetry++} />
    </section>
  </div>
{/if}
{#if !error}
  <div class="category-panel category-views" class:with-donut={slices.length > 0}>
    <section aria-labelledby="category-spending-heading">
      <div class="section-heading">
        <h2 id="category-spending-heading">Spending by category</h2>
        <span class="muted">{monthLabel(month)}</span>
      </div>
      <ReportFrame
        pending={!report}
        label="Loading category spending…"
        --report-loading-height="5rem"
      >
        {#if data}
          {#key data.month}<SpendingByCategory
              month={data.month}
              items={data.spending_categories}
              {categoryTargets}
              {emptyCategoryCount}
              {colorKeys}
              {activeCategory}
              onpreview={previewCategory}
            />{/key}
        {/if}
      </ReportFrame>
    </section>
    {#if data && slices.length}
      <div class:pending-donut={!report} inert={!report}>
        <ExpenseDonut
          title={`${monthLabel(data.month)} spending split`}
          {slices}
          total={data.monthly.spending_cents}
          months={[data.month]}
          {colorKeys}
          showLegend={false}
          {activeCategory}
          onpreview={previewCategory}
        />
      </div>
    {/if}
  </div>
{/if}
{#if report && !error}
  {#if catalog.labels.length}
    <details class="label-spending">
      <summary>Spending by label · {monthLabel(month)}</summary>
      <p class="muted">
        Labels can overlap. Open one in Ledger to see its total and entries. Choose Match any there
        to count shared purchases once.
      </p>
      <div>
        {#each catalog.labels as label (label.id)}
          <a
            class="button quiet"
            href={resolve(
              `${spendingEntriesPath(month)}&label_ids=${encodeURIComponent(label.id)}`,
            )}
          >
            {label.name}{label.archived ? ' · Archived' : ''}
          </a>
        {/each}
      </div>
    </details>
  {/if}
  <a class="view-all" href={resolve(`/insights?month=${report.month}`)}>
    Explore Trends <span aria-hidden="true">→</span>
  </a>
  <p class="data-note">
    Figures include all entries dated in the displayed month, including future-dated entries.
    Missing entries can change the picture.<br />Latest entry: {report.latest_date
      ? dateLabel(report.latest_date)
      : 'none yet'} · Latest import: {report.latest_import
      ? dateLabel(report.latest_import.slice(0, 10))
      : 'none recorded'}
  </p>

  <section class="ledger" aria-labelledby="latest-heading">
    <div class="section-heading">
      <h2 id="latest-heading">Latest entries · all dates</h2>
      <span class="muted">Across all dates</span>
    </div>
    {#if !report.latest.length}<div class="empty-state">
        <h3>{copy.firstEntry}</h3>
        <p>Add an entry or import a CSV.</p>
      </div>
    {:else}<ul class="latest-entries">
        {#each report.latest as entry (entry.id)}<li>
            <div>
              <strong>{entry.description}</strong><span class="muted">
                {dateLabel(entry.date)} · {entry.purchase_id
                  ? 'Refund · '
                  : entry.is_transfer
                    ? 'Internal transfer · '
                    : ''}
                {entry.category?.name ?? 'Uncategorized'}
              </span>
              <div class="entry-labels">
                {#each entry.labels as item (item.id)}<LabelChip {item} />{/each}
              </div>
            </div>
            <strong
              class:income={!entry.purchase_id &&
                !entry.is_transfer &&
                BigInt(entry.amount_cents) > 0n}
            >
              {money(entry.amount_cents, true)}
            </strong>
          </li>{/each}
      </ul>{/if}
    <a class="view-all" href={resolve('/entries?all=1')}>
      View all <span aria-hidden="true">→</span>
    </a>
  </section>
{/if}

<style>
  .label-spending {
    margin-top: 1rem;
  }
  .label-spending summary {
    cursor: pointer;
    min-height: 44px;
    font-weight: 600;
    align-content: center;
  }
  .label-spending div {
    display: flex;
    flex-wrap: wrap;
    gap: 0.45rem;
  }
  .label-spending a {
    max-width: 100%;
    overflow-wrap: anywhere;
  }

  .month-toolbar {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: center;
    gap: 0.75rem 1rem;
    margin: 1.25rem 0 1rem;
  }

  .month-toolbar :global(.month-trigger) {
    min-height: 3.25rem;
    padding-inline: 1rem;
    font-size: clamp(1.15rem, 3vw, 1.65rem);
    font-weight: 600;
  }

  .month-toolbar :global(.overview-picker),
  .month-toolbar .dashboard-actions {
    margin: 0;
  }

  .month-overview {
    display: grid;
    gap: 1rem;
    align-items: stretch;
  }

  .plan-card,
  .category-panel {
    min-width: 0;
    padding: clamp(1rem, 3vw, 1.65rem);
    border: 1px solid var(--line);
    border-radius: 1.1rem;
    background: var(--paper);
  }

  .plan-card h2 {
    margin-bottom: 0.75rem;
  }

  .category-panel {
    margin-top: 1rem;
  }

  .category-views {
    display: grid;
    gap: 1rem 2rem;
    align-items: start;
  }

  .category-views > section {
    min-width: 0;
  }

  .pending-donut {
    visibility: hidden;
  }

  @media (min-width: 820px) {
    .month-overview {
      grid-template-columns: minmax(0, 3fr) minmax(0, 5fr);
    }

    .with-donut {
      grid-template-columns: minmax(0, 1fr) minmax(13rem, 28%);
    }
  }
</style>
