<script lang="ts">
  import { resolve } from '$app/paths';
  import { monthEnd } from './category-spending.ts';
  import type { Totals } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  let { month, totals }: { month: string; totals: Totals } = $props();
</script>

<section class="activity-card" aria-labelledby="activity-heading">
  <h2 id="activity-heading">Recorded activity</h2>
  <a class="entries-link" href={resolve(`/entries?start=${month}-01&end=${monthEnd(month)}`)}>
    {totals.transaction_count}
    {totals.transaction_count === 1 ? 'entry' : 'entries'}
  </a>
  <dl>
    <div>
      <dt>Income</dt>
      <dd data-testid="income">{money(totals.income_cents)}</dd>
    </div>
    <div>
      <dt>Spending</dt>
      <dd data-testid="spending">{money(totals.spending_cents)}</dd>
    </div>
    <div>
      <dt>Net</dt>
      <dd data-testid="net">{money(totals.net_cents, true)}</dd>
    </div>
  </dl>
</section>

<style>
  .activity-card {
    min-width: 0;
    padding: clamp(1rem, 3vw, 1.65rem);
    border: 1px solid var(--line);
    border-radius: 1.1rem;
    background: var(--paper);
  }

  .entries-link {
    display: inline-flex;
    align-items: center;
    min-height: 44px;
    color: var(--accent);
  }

  dl {
    margin: 0;
  }

  dl div {
    display: flex;
    flex-wrap: wrap;
    justify-content: space-between;
    align-items: baseline;
    gap: 0.25rem 1rem;
    padding: 0.7rem 0;
    border-bottom: 1px solid var(--line);
  }

  dd {
    min-width: 0;
    margin: 0;
    overflow-wrap: anywhere;
    font-size: clamp(1.05rem, 3vw, 1.5rem);
    font-weight: 600;
    font-variant-numeric: tabular-nums;
  }
  dl div:last-child {
    border-bottom: 0;
  }
</style>
