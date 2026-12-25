<script module lang="ts">
  export interface TransferImpact {
    affected_entries: number;
    already_correct: number;
    blocked: number;
    income_delta_cents: string;
    spending_delta_cents: string;
    net_delta_cents: string;
  }
</script>

<script lang="ts">
  import { money } from '#lib/money.ts';
  let { impact }: { impact: TransferImpact } = $props();
</script>

<p>
  {impact.affected_entries} transfer changes · {impact.already_correct} already correct · {impact.blocked}
  blocked
</p>
<p>Change across all dates</p>
<dl>
  <dt>Income</dt>
  <dd>{money(impact.income_delta_cents, true)}</dd>
  <dt>Spending</dt>
  <dd>{money(impact.spending_delta_cents, true)}</dd>
  <dt>Net</dt>
  <dd>{money(impact.net_delta_cents, true)}</dd>
</dl>
{#if impact.blocked}
  <p>
    Linked refunds, their purchases and expected-income receipts stay unchanged. Review their links
    individually.
  </p>
{/if}

<style>
  dl {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr);
    gap: 0.25rem;
  }
  dd {
    font: 600 1rem var(--mono);
    text-align: right;
    overflow-wrap: anywhere;
    margin: 0;
  }
</style>
