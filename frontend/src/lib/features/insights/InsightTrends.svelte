<script lang="ts">
  import type { Snippet } from 'svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { api, ApiError, type InsightTrends } from '#lib/api.ts';
  import type { ClassificationCatalog } from '../classification/types.ts';
  import TrendChart from './TrendChart.svelte';
  let {
    month,
    refresh,
    catalog,
    onunauthorized,
    budgetPerformance,
    yearOverview,
    onselectmonth,
  }: {
    month: string;
    refresh: number;
    catalog: ClassificationCatalog;
    onunauthorized: () => void;
    budgetPerformance: Snippet;
    yearOverview: Snippet;
    onselectmonth: (month: string) => void;
  } = $props();
  const formId = $props.id();
  let categoryId = $state('');
  let data = $state<InsightTrends | null>(null);
  let loading = $state(true);
  let error = $state('');
  let retry = $state(0);
  let year = $derived(month.slice(0, 4));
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
    {:else if loading}<p role="status">Gathering monthly trends…</p>
    {:else if data}
      <TrendChart
        months={data.months}
        mode="income_expenses"
        selectedMonth={month}
        {onselectmonth}
      />
    {/if}
  </div>
  {@render budgetPerformance()}
  <div class="trend-panel">
    <div class="trend-controls">
      <label>
        <span id={`${formId}-category`}>Trend category</span><select
          aria-labelledby={`${formId}-category`}
          bind:value={categoryId}
        >
          <option value="">Uncategorized</option>
          {#each catalog.categories as category (category.id)}<option value={category.id}>
              {category.name}{category.archived ? ' · Archived' : ''}
            </option>{/each}
        </select>
      </label>
    </div>
    {#if data && !loading && !error}
      <TrendChart
        months={data.months}
        mode="category"
        selectedMonth={month}
        categoryId={data.category?.id ?? null}
        categoryName={data.category?.name ?? 'Uncategorized'}
      />
    {/if}
  </div>
</section>

<style>
  .insight-trends {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }
  .trend-controls {
    display: flex;
    flex-wrap: wrap;
    align-items: end;
    gap: 0.75rem;
  }
  .trend-controls label {
    flex: 0 1 18rem;
    min-width: 0;
    max-width: 100%;
  }
  .trend-scope {
    margin-top: 0.75rem;
    font-size: 0.875rem;
  }
</style>
