<script lang="ts">
  import { resolve } from '$app/paths';
  import type { CategorySpending } from '#lib/api.ts';
  import BudgetVariance from '../budgets/BudgetVariance.svelte';
  import type { BudgetCategory } from '../budgets/types.ts';
  import { money, monthLabel } from '#lib/money.ts';
  import {
    type CategoryPreviewSource,
    categoryChartColor,
    spendingEntriesPath,
  } from './category-spending.ts';

  let {
    month,
    items,
    categoryTargets,
    emptyCategoryCount,
    colorKeys,
    activeCategory,
    onpreview,
  }: {
    month: string;
    items: CategorySpending[];
    categoryTargets: Map<string, BudgetCategory> | null;
    emptyCategoryCount?: number;
    colorKeys?: string[];
    activeCategory?: string | null;
    onpreview?: (key: string | null, source: CategoryPreviewSource) => void;
  } = $props();
  let uncategorized = $derived(items.find((item) => item.category === null));
</script>

<section class="ledger category-spending" aria-labelledby="category-spending-heading">
  <div class="section-heading">
    <div>
      <h2 id="category-spending-heading">Spending by category</h2>
    </div>
    <span class="muted">{monthLabel(month)}</span>
  </div>
  {#if items.length}
    <ol class="category-bars" class:overview-list={emptyCategoryCount !== undefined}>
      {#each items as item (item.category?.id ?? 'uncategorized')}
        {@const key = item.category?.id ?? 'uncategorized'}
        {@const budget = categoryTargets?.get(key)}
        <li>
          <a
            href={resolve(spendingEntriesPath(month, item.category?.id ?? null))}
            class:highlighted={activeCategory === key}
            onpointerenter={(event) => {
              if (event.pointerType !== 'touch') onpreview?.(key, 'pointer');
            }}
            onpointerleave={() => onpreview?.(null, 'pointer')}
            onfocus={() => onpreview?.(key, 'focus')}
            onblur={() => onpreview?.(null, 'focus')}
          >
            <span class="category-bar-heading">
              <span class="category-bar-name">
                {item.category?.name ?? 'Uncategorized'}
                {#if item.category?.archived}<small class="muted">Archived</small>{/if}
              </span>
              <span class="category-bar-figures">
                <strong>{money(item.spending_cents)}</strong>
                {#if budget?.budget_cents != null && budget.remaining_cents !== null}
                  <span class="category-budget">
                    <BudgetVariance remaining={budget.remaining_cents} {month} />
                    <span class="muted"> · {money(budget.budget_cents)} target</span>
                  </span>
                {:else if categoryTargets}
                  <span class="category-budget muted">No target</span>
                {/if}
              </span>
            </span>
            <span class="category-bar-track" aria-hidden="true">
              <span
                class="category-bar-fill"
                class:uncategorized={!item.category}
                style:width={`${item.share_percent}%`}
                style:background={colorKeys &&
                  categoryChartColor(item.category?.id ?? 'uncategorized', colorKeys)}
              ></span>
            </span>
            <span class="sr-only">
              View {item.entry_count} spending {item.entry_count === 1 ? 'entry' : 'entries'}.
            </span>
          </a>
        </li>
      {/each}
    </ol>
  {:else}
    <p class="category-spending-empty muted">No spending recorded for {monthLabel(month)} yet.</p>
  {/if}
  {#if emptyCategoryCount !== undefined || uncategorized}
    <div class="category-spending-footer">
      {#if emptyCategoryCount !== undefined}
        <p class="muted empty-category-count">
          {emptyCategoryCount} active {emptyCategoryCount === 1 ? 'category' : 'categories'} without spending
        </p>
      {/if}
      {#if uncategorized}
        <a class="uncategorized-review" href={resolve(spendingEntriesPath(month, null))}>
          {uncategorized.entry_count} uncategorized spending {uncategorized.entry_count === 1
            ? 'entry'
            : 'entries'} · {money(uncategorized.spending_cents)}
          <span aria-hidden="true"> →</span>
        </a>
      {/if}
    </div>
  {/if}
</section>

<style>
  .category-spending {
    container-type: inline-size;
    margin-top: 1.5rem;
  }
  .category-bars {
    list-style: none;
    padding: 0;
    margin: 1rem 0 0;
  }
  .category-bars a {
    display: block;
    padding: 0.75rem 0.25rem;
    border-radius: 0.35rem;
    color: var(--ink);
    text-decoration: none;
  }
  .category-bars a:hover,
  .category-bars a.highlighted {
    background: var(--soft);
  }
  .category-bars a.highlighted .category-bar-track {
    transform: scaleY(1.5);
  }
  @container (min-width: 39rem) {
    .category-bars.overview-list {
      display: grid;
      grid-template-columns: repeat(2, minmax(0, 1fr));
      gap: 0.25rem 1rem;
    }
  }
  .category-bar-heading {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    gap: 1rem;
    margin-bottom: 0.4rem;
  }
  .category-bar-name {
    min-width: 0;
    overflow-wrap: anywhere;
  }
  .category-bar-name small {
    display: block;
    font-size: 0.875rem;
  }
  .category-bar-figures {
    display: grid;
    gap: 0.25rem;
    min-width: 0;
    text-align: right;
    font-variant-numeric: tabular-nums;
  }
  .category-bar-figures strong {
    overflow-wrap: anywhere;
    font-weight: 600;
  }
  .category-budget {
    font-size: 0.875rem;
    overflow-wrap: anywhere;
  }
  .category-bar-track {
    display: block;
    height: 0.4rem;
    border-radius: 1rem;
    background: var(--soft);
    overflow: hidden;
  }
  .category-bar-fill {
    display: block;
    height: 100%;
    min-width: 2px;
    border-radius: inherit;
    background: var(--accent);
  }
  .category-bar-fill.uncategorized {
    background: var(--muted);
  }
  .category-spending-footer {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem 1rem;
    align-items: center;
    margin-top: 0.5rem;
    align-items: center;
  }
  .empty-category-count {
    margin: 0;
    font-size: 0.875rem;
  }
  .uncategorized-review {
    display: inline-flex;
    align-items: center;
    color: var(--accent);
    min-height: 44px;
    font-size: 0.875rem;
  }
  .category-spending-empty {
    padding-top: 1rem;
  }
  @media (max-width: 620px) {
    .category-spending .section-heading {
      align-items: start;
    }
    .category-bar-heading {
      display: grid;
      grid-template-columns: minmax(0, 1fr) auto;
      gap: 0.2rem 0.5rem;
    }
    .category-bar-figures {
      display: contents;
    }
    .category-budget {
      grid-column: 1 / -1;
      text-align: right;
    }
  }
</style>
