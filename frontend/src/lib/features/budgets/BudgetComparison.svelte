<script lang="ts">
  import { resolve } from '$app/paths';
  import { dateLabel, money } from '#lib/money.ts';
  import BudgetVariance from './BudgetVariance.svelte';
  import type { BudgetPlan } from './types.ts';

  let {
    month,
    plan,
    error,
    onretry,
  }: {
    month: string;
    plan: BudgetPlan | null;
    error: string;
    onretry: () => void;
  } = $props();

  let hasTargets = $derived(plan?.categories.some((category) => category.budget_cents !== null));
  let incomeDifference = $derived(plan?.income_difference_cents ?? '0');
  let incomeBelowExpected = $derived(incomeDifference.startsWith('-'));
</script>

<div>
  {#if error}
    <p class="error" role="alert">{error}</p>
    <button class="button" onclick={onretry}>Retry plan</button>
  {:else if !plan}
    <p role="status">Loading plan…</p>
  {:else if plan.revision === 0}
    <p>No plan</p>
  {:else}
    <p class="muted">Through {dateLabel(plan.as_of)}</p>
    <dl class="overview-comparisons">
      <div>
        <dt>Spending in budgeted categories</dt>
        <dd>
          {#if hasTargets}
            <span class="comparison-result">
              <BudgetVariance remaining={plan.budget_remaining_cents} {month} />
            </span>
            <span class="comparison-context">
              {money(plan.targeted_spending_cents)} recorded · {money(plan.budget_total_cents)} target
            </span>
          {:else}
            <span class="comparison-context">No targets set</span>
          {/if}
        </dd>
      </div>
      <div>
        <dt>Income</dt>
        <dd>
          {#if plan.income.length}
            <strong class="comparison-result">
              {incomeDifference === '0'
                ? 'At expected income'
                : `${money(incomeBelowExpected ? incomeDifference.slice(1) : incomeDifference)} ${incomeBelowExpected ? 'below' : 'above'} expected`}
            </strong>
            <span class="comparison-context">
              {money(plan.recorded_income_cents)} recorded · {money(plan.planned_income_cents)} expected
            </span>
          {:else}
            <span class="comparison-context">No expected income set</span>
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
  <a class="button quiet plan-link" href={resolve(`/budgets?month=${month}`)}>
    {plan?.revision === 0 ? 'Create plan' : 'Edit plan'}
  </a>
</div>

<style>
  dt {
    font-weight: 600;
  }

  dd {
    margin: 0 0 0.65rem;
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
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

  .comparison-result,
  .comparison-context {
    min-width: 0;
    overflow-wrap: anywhere;
  }

  .comparison-result {
    font-size: clamp(1.15rem, 3vw, 1.5rem);
    line-height: 1.25;
  }

  .comparison-context {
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
