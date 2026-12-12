<script lang="ts">
  import LabelChip from '#lib/features/classification/LabelChip.svelte';
  import { resolve } from '$app/paths';
  import { api, ApiError, type DashboardData } from '#lib/api.ts';
  import { localDate, money, dateLabel, monthLabel } from '#lib/money.ts';
  import ExpenseDonut from '../insights/ExpenseDonut.svelte';
  import type { ClassificationCatalog } from '../classification/types.ts';
  import BudgetComparison from '../budgets/BudgetComparison.svelte';
  import type { BudgetPlan } from '../budgets/types.ts';
  import { monthEnd, type CategoryPreviewSource } from './category-spending.ts';
  import MonthPicker from './MonthPicker.svelte';
  import MonthlySummary from './MonthlySummary.svelte';
  import SpendingByCategory from './SpendingByCategory.svelte';
  let {
    refresh,
    catalog,
    onadd,
    onimport,
    onunauthorized,
  }: {
    onunauthorized: () => void;
    refresh: number;
    catalog: ClassificationCatalog;
    onadd: () => void;
    onimport: () => void;
  } = $props();
  let month = $state(localDate().slice(0, 7));
  let data = $state<DashboardData | null>(null);
  let plan = $state<BudgetPlan | null>(null);
  let planError = $state('');
  let planRetry = $state(0);
  let categoryTargets = $derived(
    plan ? new Map(plan.categories.map((row) => [row.category.id, row])) : null,
  );
  $effect(() => {
    const chosen = month;
    void refresh;
    void planRetry;
    let active = true;
    plan = null;
    planError = '';
    api<BudgetPlan>(`/budgets/${chosen}?as_of=${monthEnd(chosen)}`)
      .then((value) => {
        if (active) plan = value;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else planError = cause instanceof Error ? cause.message : 'Could not load the plan.';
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
  let loading = $state(false);
  let error = $state('');
  let retry = $state(0);
  $effect(() => {
    const chosen = month;
    hoveredCategory = null;
    focusedCategory = null;
    void refresh;
    void retry;
    let active = true;
    loading = true;
    error = '';
    api<DashboardData>(`/dashboard?month=${encodeURIComponent(chosen)}`)
      .then((value) => {
        if (active) data = value;
      })
      .catch((cause) => {
        if (active && cause instanceof ApiError && cause.status === 401) onunauthorized();
        else if (active)
          error = cause instanceof Error ? cause.message : 'Could not load the dashboard.';
      })
      .finally(() => {
        if (active) loading = false;
      });
    return () => {
      active = false;
    };
  });
</script>

<div class="month-toolbar">
  <MonthPicker value={month} onchange={(value) => (month = value)} />
  <div class="dashboard-actions">
    <button class="button" onclick={onimport}>Import CSV</button>
    <button class="button primary" onclick={onadd}>+ Add transaction</button>
  </div>
</div>
{#if error}<p class="error" role="alert">
    {error} <button class="button" onclick={() => retry++}>Retry</button>
  </p>
{:else if loading}<p role="status">Gathering the usual suspects…</p>
{:else if data}
  <div class="month-overview">
    <MonthlySummary month={data.month} totals={data.monthly} />
    <section class="plan-card" aria-labelledby="plan-heading">
      <h2 id="plan-heading">Monthly plan</h2>
      <BudgetComparison month={data.month} {plan} error={planError} onretry={() => planRetry++} />
    </section>
  </div>
  <div class="category-views" class:with-donut={slices.length > 0}>
    {#key data.month}<SpendingByCategory
        month={data.month}
        items={data.spending_categories}
        {categoryTargets}
        {emptyCategoryCount}
        {colorKeys}
        {activeCategory}
        onpreview={previewCategory}
      />{/key}
    {#if slices.length}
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
    {/if}
  </div>
  <a class="view-all" href={resolve(`/insights?month=${data.month}`)}>
    Explore insights <span aria-hidden="true">→</span>
  </a>
  <p class="data-note">
    Figures include all entries dated in the displayed month, including future-dated entries.
    Missing entries can change the picture.<br />Latest entry: {data.latest_date
      ? dateLabel(data.latest_date)
      : 'none yet'} · Latest import: {data.latest_import
      ? dateLabel(data.latest_import.slice(0, 10))
      : 'none recorded'}
  </p>

  <section class="ledger" aria-labelledby="latest-heading">
    <div class="section-heading">
      <h2 id="latest-heading">Latest entries</h2>
      <span class="muted">Across all dates</span>
    </div>
    {#if !data.latest.length}<div class="empty-state">
        <h3>A fresh page.</h3>
        <p>Add an entry or import a CSV. The plot starts there.</p>
      </div>
    {:else}<ul class="latest-entries">
        {#each data.latest as entry (entry.id)}<li>
            <div>
              <strong>{entry.description}</strong><span class="muted">
                {dateLabel(entry.date)} · {entry.category?.name ?? 'Uncategorized'}
              </span>
              <div class="entry-labels">
                {#each entry.labels as item (item.id)}<LabelChip {item} />{/each}
              </div>
            </div>
            <strong class:income={BigInt(entry.amount_cents) > 0n}>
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
  .category-views {
    min-width: 0;
    padding: clamp(1rem, 3vw, 1.65rem);
    border: 1px solid var(--line);
    border-radius: 1.1rem;
    background: var(--paper);
  }

  .plan-card h2 {
    margin-bottom: 0.75rem;
  }

  .category-views {
    display: grid;
    gap: 1rem 2rem;
    align-items: start;
    margin-top: 1rem;
  }

  .category-views :global(.category-spending) {
    margin: 0;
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
