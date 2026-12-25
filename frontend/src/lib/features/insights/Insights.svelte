<script lang="ts">
  import { chooseMonth } from '../dashboard/month-navigation.ts';
  import { onMount, tick } from 'svelte';
  import { api, ApiError, type DashboardData } from '#lib/api.ts';
  import { localDate, money } from '#lib/money.ts';
  import BudgetYear from '../budgets/BudgetYear.svelte';
  import InsightTrends from './InsightTrends.svelte';
  import ExpenseSplits from './ExpenseSplits.svelte';
  import type { ClassificationCatalog } from '../classification/types.ts';

  let {
    refresh,
    catalog,
    onunauthorized,
  }: { refresh: number; catalog: ClassificationCatalog; onunauthorized: () => void } = $props();
  let month = $state(localDate().slice(0, 7));
  let splitMonth = $state(localDate().slice(0, 7));
  let expanded = $state<string | null>(null);
  let budgetHeading: HTMLHeadingElement;
  async function selectBudgetMonth(value: string) {
    month = chooseMonth(value);
    splitMonth = value;
    expanded = value;
    await tick();
    const target = document.getElementById(`budget-month-${value}`) ?? budgetHeading;
    target.focus({ preventScroll: true });
    target.scrollIntoView({ block: 'center', inline: 'nearest' });
  }
  let year = $derived(month.slice(0, 4));
  let data = $state<DashboardData | null>(null);
  let error = $state('');
  let retry = $state(0);
  onMount(() => {
    const requested = new URLSearchParams(window.location.search).get('month');
    if (requested && /^(?!0000)\d{4}-(0[1-9]|1[0-2])$/.test(requested)) {
      month = requested;
      splitMonth = requested;
    }
  });
  $effect(() => {
    const chosen = month;
    void refresh;
    void retry;
    let active = true;
    error = '';
    api<DashboardData>(`/dashboard?month=${encodeURIComponent(chosen)}`)
      .then((result) => {
        if (active) data = result;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else {
          data = null;
          error = cause instanceof Error ? cause.message : 'Could not load insights.';
        }
      });
    return () => {
      active = false;
    };
  });
</script>

<div class="trends-layout">
  <InsightTrends {month} {refresh} {catalog} {onunauthorized} onselectmonth={selectBudgetMonth}>
    {#snippet yearOverview()}
      <h2 class="year-heading">Year overview</h2>
      <div class="report-heading">
        <label class="insights-year">
          Calendar year<input
            type="number"
            min="1"
            max="9999"
            value={Number(month.slice(0, 4))}
            onchange={(event) => {
              const year = Number(event.currentTarget.value);
              if (Number.isInteger(year) && year >= 1 && year <= 9999) {
                month = chooseMonth(`${String(year).padStart(4, '0')}${month.slice(4)}`);
                splitMonth = month;
              } else event.currentTarget.value = String(Number(month.slice(0, 4)));
            }}
          />
        </label>
        {#if error}
          <div class="annual-total">
            <p class="error" role="alert">Could not load the annual spending total.</p>
            <button class="button" onclick={() => retry++}>Retry summary</button>
          </div>
        {:else}
          <div class="annual-total" aria-busy={!data?.month.startsWith(`${year}-`)}>
            <span>{year} recorded spending</span>
            {#if data?.month.startsWith(`${year}-`)}
              <strong>{money(data.yearly.spending_cents)}</strong>
            {:else}
              <strong class="total-placeholder" aria-hidden="true"></strong>
            {/if}
          </div>
        {/if}
      </div>
    {/snippet}
    {#snippet budgetPerformance()}
      <section class="trend-panel budget-performance" aria-labelledby="budget-performance">
        <h2 id="budget-performance" bind:this={budgetHeading} tabindex="-1">Budget performance</h2>
        <p class="muted">January–December {year} · Recorded spending and saved category targets</p>
        <BudgetYear
          {year}
          {month}
          {refresh}
          {onunauthorized}
          bind:expanded
          onselect={(value) => {
            month = chooseMonth(value);
            splitMonth = value;
          }}
        />
      </section>
    {/snippet}
    {#snippet monthlySplits()}
      <ExpenseSplits
        month={splitMonth}
        onmonthchange={(value) => (splitMonth = chooseMonth(value))}
        {refresh}
        {onunauthorized}
        colorKeys={['uncategorized', ...catalog.categories.map((c) => c.id).sort()]}
      />
    {/snippet}
  </InsightTrends>
</div>

<style>
  .trends-layout {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }

  .trends-layout :global(.trend-panel) {
    min-width: 0;
    padding: clamp(1rem, 3vw, 1.65rem);
    border: 1px solid var(--line);
    border-radius: 1.1rem;
    background: var(--paper);
  }

  .report-heading {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: end;
    gap: 0.75rem 1.5rem;
  }

  .annual-total {
    display: grid;
    gap: 0.15rem;
    color: var(--muted);
  }

  .annual-total strong {
    color: var(--ink);
    font-size: 1.55rem;
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
  }

  .total-placeholder {
    min-block-size: 1.5em;
    width: 5ch;
    background: linear-gradient(var(--line), var(--line)) center / 100% 0.65em no-repeat;
  }

  .year-heading {
    margin-bottom: 1rem;
  }

  .insights-year {
    max-width: 9rem;
  }

  #budget-performance {
    scroll-margin-top: 1.5rem;
  }
</style>
