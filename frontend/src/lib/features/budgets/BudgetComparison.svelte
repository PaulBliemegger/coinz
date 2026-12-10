<script lang="ts">
  import { resolve } from '$app/paths';
  import { api, ApiError } from '#lib/api.ts';
  import { money, monthLabel } from '#lib/money.ts';
  import { monthEnd } from '../dashboard/category-spending.ts';
  import type { BudgetPlan } from './types.ts';

  let {
    month,
    refresh,
    onunauthorized,
    showMonth = false,
  }: {
    month: string;
    refresh: number;
    onunauthorized: () => void;
    showMonth?: boolean;
  } = $props();

  let plan = $state<BudgetPlan | null>(null);
  let error = $state('');
  let retry = $state(0);
  let hasTargets = $derived(plan?.categories.some((category) => category.budget_cents !== null));
  let targetedSpending = $derived(
    plan
      ? money((BigInt(plan.spending_cents) - BigInt(plan.unbudgeted_spending_cents)).toString())
      : '',
  );

  $effect(() => {
    const selected = month;
    void refresh;
    void retry;
    let active = true;
    plan = null;
    error = '';
    api<BudgetPlan>(`/budgets/${selected}?as_of=${monthEnd(selected)}`)
      .then((result) => {
        if (active) plan = result;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else error = cause instanceof Error ? cause.message : 'Could not load the plan.';
      });
    return () => {
      active = false;
    };
  });
</script>

<div>
  {#if showMonth}<h3 class="comparison-month">{monthLabel(month)}</h3>{/if}
  {#if error}
    <p class="error" role="alert">{error}</p>
    <button class="button" onclick={() => retry++}>Retry plan</button>
  {:else if !plan}
    <p role="status">Loading plan…</p>
  {:else if plan.revision === 0}
    <p>No plan</p>
  {:else}
    <dl class="overview-comparisons">
      <div>
        <dt>Income</dt>
        <dd>
          <span class="recorded">
            <strong>{money(plan.recorded_income_cents)}</strong> recorded
          </span>
          <span class="planned">
            {plan.income.length
              ? `${money(plan.planned_income_cents)} expected`
              : 'No expected income set'}
          </span>
        </dd>
      </div>
      <div>
        <dt>Spending in budgeted categories</dt>
        <dd>
          {#if hasTargets}
            <span class="recorded"><strong>{targetedSpending}</strong> recorded</span>
            <span class="planned">{money(plan.budget_total_cents)} target</span>
          {:else}
            <span class="planned">No targets set</span>
          {/if}
        </dd>
      </div>
    </dl>
    <dl class="overview-plan-details">
      <div>
        <dt>Spending with no target</dt>
        <dd>{money(plan.unbudgeted_spending_cents)}</dd>
      </div>
      <div>
        <dt>Planned savings</dt>
        <dd>{money(plan.savings_cents)}</dd>
      </div>
    </dl>
  {/if}
  <a class="button quiet plan-link" href={resolve(`/budgets?month=${month}`)}> Open Budget </a>
</div>

<style>
  dt {
    font-weight: 600;
  }

  dd {
    margin: 0 0 0.65rem;
    font-variant-numeric: tabular-nums;
  }
  .comparison-month {
    margin-bottom: 0.3rem;
    font-size: 1.15rem;
  }

  .overview-comparisons,
  .overview-plan-details {
    margin: 0;
  }

  .overview-comparisons > div {
    padding-block: 0.6rem;
    border-bottom: 1px solid var(--line);
  }

  .overview-comparisons dd {
    display: flex;
    flex-wrap: wrap;
    align-items: baseline;
    gap: 0.2rem 0.85rem;
    margin: 0.15rem 0 0;
  }

  .recorded,
  .planned {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .recorded strong {
    font-size: clamp(1.15rem, 3vw, 1.5rem);
    line-height: 1.25;
  }

  .planned {
    color: var(--muted);
    font-size: 0.875rem;
  }

  .overview-plan-details {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 10rem), 1fr));
    gap: 0.75rem 1rem;
    padding-top: 0.85rem;
  }

  .overview-plan-details dt {
    color: var(--muted);
    font-size: 0.875rem;
    font-weight: 500;
  }

  .overview-plan-details dd {
    margin: 0.15rem 0 0;
    font-weight: 600;
    overflow-wrap: anywhere;
  }

  .plan-link {
    margin-top: 0.65rem;
    padding-inline: 0;
    color: var(--accent);
    text-decoration: underline;
  }
</style>
