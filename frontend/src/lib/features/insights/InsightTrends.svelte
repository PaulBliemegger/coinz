<script lang="ts">
  import type { Snippet } from 'svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { api, ApiError, type InsightTrends } from '#lib/api.ts';
  import type { ClassificationCatalog } from '../classification/types.ts';
  import ReportFrame from '#lib/components/ReportFrame.svelte';
  import TrendChart from './TrendChart.svelte';
  let {
    month,
    refresh,
    catalog,
    onunauthorized,
    budgetPerformance,
    yearOverview,
    monthlySplits,
    onselectmonth,
  }: {
    month: string;
    refresh: number;
    catalog: ClassificationCatalog;
    onunauthorized: () => void;
    budgetPerformance: Snippet;
    yearOverview: Snippet;
    monthlySplits: Snippet;
    onselectmonth: (month: string) => void;
  } = $props();
  const formId = $props.id();
  let categoryId = $state('');
  let data = $state<InsightTrends | null>(null);
  let loading = $state(true);
  let error = $state('');
  let retry = $state(0);
  let year = $derived(month.slice(0, 4));
  let annualPending = $derived(!data?.months[0]?.month.startsWith(`${year}-`));
  let categoryPending = $derived(
    loading || annualPending || (data?.category?.id ?? '') !== categoryId,
  );
  $effect(() => {
    if (categoryId && !catalog.categories.some((c) => c.id === categoryId)) categoryId = '';
  });
  $effect(() => {
    const params = new SvelteURLSearchParams({ year });
    if (categoryId) params.set('category_id', categoryId);
    void refresh;
    void retry;
    let active = true;
    loading = true;
    error = '';
    api<InsightTrends>(`/insights/trends?${params}`)
      .then((value) => {
        if (active) data = value;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else error = cause instanceof Error ? cause.message : 'Could not load trends.';
      })
      .finally(() => {
        if (active) loading = false;
      });
    return () => {
      active = false;
    };
  });
</script>

<section class="insight-trends" aria-label="Monthly trends">
  <div class="trend-panel">
    {@render yearOverview()}
    <p class="muted trend-scope">
      January–December {year}. Figures include future-dated entries. Empty months may reflect
      missing records.
    </p>
    {#if error}<p class="error" role="alert">
        {error} <button class="button" onclick={() => retry++}>Retry trends</button>
      </p>
    {:else}
      <ReportFrame
        pending={annualPending}
        label="Loading income and expenses…"
        --report-loading-height={data ? '0px' : '23rem'}
      >
        {#if data}
          <TrendChart
            months={data.months}
            mode="income_expenses"
            selectedMonth={month}
            {onselectmonth}
          />
        {/if}
      </ReportFrame>
    {/if}
  </div>
  {@render budgetPerformance()}
  <div class="trend-panel">
    <fieldset class="period-pills category-options">
      <legend>Trend category</legend>
      <label class:chosen={categoryId === ''}>
        <input
          type="radio"
          name={`trend-category-${formId}`}
          value=""
          bind:group={categoryId}
        />Uncategorized
      </label>
      {#each catalog.categories as category (category.id)}
        <label class:chosen={categoryId === category.id}>
          <input
            type="radio"
            name={`trend-category-${formId}`}
            value={category.id}
            bind:group={categoryId}
          />
          {category.name}{category.archived ? ' · Archived' : ''}
        </label>
      {/each}
    </fieldset>
    {#if !error}
      <ReportFrame
        pending={categoryPending}
        label="Loading category trend…"
        --report-loading-height={data ? '0px' : '22rem'}
      >
        {#if data}
          <TrendChart
            months={data.months}
            mode="category"
            selectedMonth={month}
            categoryId={data.category?.id ?? null}
            categoryName={data.category?.name ?? 'Uncategorized'}
          />
          <p class="muted">
            January–December {data.months[0]?.month.slice(0, 4)} · {data.category?.name ??
              'Uncategorized'} spending and saved monthly targets
          </p>
        {/if}
      </ReportFrame>
    {/if}
  </div>
  {@render monthlySplits()}
</section>

<style>
  .insight-trends {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }
  .category-options legend {
    color: var(--muted);
    font-size: 0.875rem;
    margin-bottom: 0.6rem;
  }
  .category-options label {
    max-width: 100%;
    overflow-wrap: anywhere;
  }
  .trend-scope {
    margin-top: 0.75rem;
    font-size: 0.875rem;
  }
</style>
