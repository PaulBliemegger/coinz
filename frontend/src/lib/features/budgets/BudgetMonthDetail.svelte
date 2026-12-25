<script lang="ts">
  import { resolve } from '$app/paths';
  import { api, ApiError } from '#lib/api.ts';
  import { dateLabel, money, monthLabel } from '#lib/money.ts';
  import { monthEnd, spendingEntriesPath } from '../dashboard/category-spending.ts';
  import BudgetVariance from './BudgetVariance.svelte';
  import type { BudgetPlan } from './types.ts';

  let {
    month,
    refresh,
    onunauthorized,
  }: {
    month: string;
    refresh: number;
    onunauthorized: () => void;
  } = $props();
  let plan = $state<BudgetPlan | null>(null);
  let error = $state('');
  let retry = $state(0);
  $effect(() => {
    const chosen = month;
    void refresh;
    void retry;
    let active = true;
    plan = null;
    error = '';
    api<BudgetPlan>(`/budgets/${chosen}?as_of=${monthEnd(chosen)}`)
      .then((result) => {
        if (active) plan = result;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else
          error = cause instanceof Error ? cause.message : 'Could not load the monthly comparison.';
      });
    return () => {
      active = false;
    };
  });
</script>

<section aria-label={`Budget comparison for ${monthLabel(month)}`} class="month-detail">
  <div class="section-heading">
    <h3>{monthLabel(month)} budget comparison</h3>
    <a class="button" href={resolve(`/budgets?month=${month}`)}>Edit {monthLabel(month)} plan</a>
  </div>
  {#if error}
    <p class="error" role="alert">{error}</p>
    <button class="button" onclick={() => retry++}>Retry monthly comparison</button>
  {:else if !plan}<p role="status">Loading monthly comparison…</p>
  {:else}
    <p class="muted">Saved targets and all entries dated in this calendar month.</p>
    <p class="muted">Through {dateLabel(plan.as_of)}</p>
    {#if !plan.revision}<p>No saved plan for this month.</p>{/if}
    <ul class="category-comparisons">
      {#each plan.categories.filter((row) => row.budget_cents !== null || row.spending_cents !== '0') as row (row.category.id)}
        <li>
          <strong>{row.category.name}{row.category.archived ? ' · Archived' : ''}</strong>
          <span>
            <small>Recorded spending</small><a
              href={resolve(spendingEntriesPath(month, row.category.id))}
            >
              {money(row.spending_cents)}
            </a>
          </span>
          <span>
            <small>Target</small>{row.budget_cents === null ? 'No target' : money(row.budget_cents)}
          </span>
          <span>
            <small>Difference</small>{#if row.remaining_cents !== null}<BudgetVariance
                remaining={row.remaining_cents}
                {month}
              />{:else}No target{/if}
          </span>
        </li>
      {:else}<li>No category targets or category spending.</li>{/each}
    </ul>
    <p>
      Spending without a target, including Uncategorized <strong>
        {money(plan.unbudgeted_spending_cents)}
      </strong>
    </p>
    <a class="all-spending" href={resolve(spendingEntriesPath(month))}>
      All recorded spending {money(plan.spending_cents)}
    </a>
  {/if}
</section>

<style>
  .month-detail {
    font-size: 1rem;
    width: min(100%, calc(100vw - 5rem));
    padding: 1rem 0;
  }
  .section-heading {
    flex-wrap: wrap;
    align-items: start;
    gap: 1rem;
  }
  h3 {
    flex: 1 1 14rem;
    min-width: 0;
    font-size: 1.15rem;
  }
  .section-heading a {
    max-width: 100%;
    white-space: normal;
    text-align: left;
  }
  .category-comparisons {
    list-style: none;
    padding: 0;
  }
  li {
    display: grid;
    grid-template-columns: minmax(0, 1.2fr) repeat(3, minmax(0, 1fr));
    gap: 1rem;
    padding: 0.75rem 0;
    border-bottom: 1px solid var(--line);
  }
  small {
    display: block;
    color: var(--muted);
    font-size: 0.875rem;
  }
  strong {
    overflow-wrap: anywhere;
  }
  a {
    color: var(--accent);
    min-height: 44px;
    display: inline-flex;
    align-items: center;
  }
  @media (max-width: 620px) {
    li {
      grid-template-columns: 1fr 1fr;
      gap: 0.5rem;
    }
    li > strong {
      grid-column: 1 / -1;
    }
  }
</style>
