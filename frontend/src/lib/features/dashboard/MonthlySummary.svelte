<script lang="ts">
  import { resolve } from '$app/paths';
  import { monthEnd } from './category-spending.ts';
  import type { Totals } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  let { month, totals }: { month: string; totals: Totals | null } = $props();
</script>

{#snippet figure(id: string, value: string | undefined, showSign = false)}
  <dd class:wide={value !== undefined && money(value, showSign).length > 15}>
    {#if value === undefined}
      <span class="placeholder" aria-hidden="true"></span>
    {:else}
      <span class="figure" data-testid={id}>{money(value, showSign)}</span>
    {/if}
  </dd>
{/snippet}

<section class="activity-card" aria-labelledby="activity-heading" aria-busy={!totals}>
  <h2 id="activity-heading">Recorded activity</h2>
  {#if totals}
    <a class="entry-count" href={resolve(`/entries?start=${month}-01&end=${monthEnd(month)}`)}>
      {totals.transaction_count}
      {totals.transaction_count === 1 ? 'entry' : 'entries'}
    </a>
  {:else}
    <span class="entry-count" aria-hidden="true"><span class="placeholder"></span></span>
  {/if}
  <dl>
    <div>
      <dt>Income</dt>
      {@render figure('income', totals?.income_cents)}
    </div>
    <div>
      <dt>Spending</dt>
      {@render figure('spending', totals?.spending_cents)}
    </div>
    <div>
      <dt>Net</dt>
      {@render figure('net', totals?.net_cents, true)}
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

  .entry-count {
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
    font-family: var(--mono);
    font-variant-numeric: tabular-nums;
  }
  dd.wide {
    font-size: 1rem;
  }
  dl div:last-child {
    border-bottom: 0;
  }

  .placeholder {
    display: inline-block;
    inline-size: 5ch;
    block-size: 0.65em;
    vertical-align: middle;
    border-radius: 0.2rem;
    background: var(--line);
  }

  @media (prefers-reduced-motion: no-preference) {
    .figure {
      animation: reveal-figure 140ms ease-out;
    }

    @keyframes reveal-figure {
      from {
        opacity: 0.7;
      }
    }
  }
</style>
