<script lang="ts">
  import CategoryIcon from '../classification/CategoryIcon.svelte';
  import { resolve } from '$app/paths';
  import { money } from '#lib/money.ts';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import type { ExpenseSlice } from './split-types.ts';
  import {
    type CategoryPreviewSource,
    categoryChartColor,
    monthEntriesPath,
  } from '../dashboard/category-spending.ts';
  let {
    title,
    slices,
    total,
    months,
    colorKeys,
    activeCategory,
    onpreview,
    showLegend = true,
  }: {
    title: string;
    slices: ExpenseSlice[];
    total: string;
    months: string[];
    colorKeys: string[];
    activeCategory?: string | null;
    onpreview?: (key: string | null, source: CategoryPreviewSource) => void;
    showLegend?: boolean;
  } = $props();
  const id = $props.id();
  const signed = $derived(slices.some((slice) => BigInt(slice.amount_cents) < 0n));
  let segments = $derived.by(() => {
    let offset = 0;
    return slices.map((slice) => {
      const percent =
        BigInt(total) === 0n
          ? 0
          : Number((BigInt(slice.amount_cents) * 1000000n) / BigInt(total)) / 10000;
      const segment = {
        ...slice,
        percent,
        offset,
        color: categoryChartColor(slice.category?.id ?? 'uncategorized', colorKeys),
      };
      offset += percent;
      return segment;
    });
  });
  function path(categoryId: string | null): `/entries?${string}` {
    const ordered = [...months].sort();
    const first = ordered[0];
    const last = ordered.at(-1);
    if (!first || !last) return '/entries?entry_type=spending';
    const params = new SvelteURLSearchParams(
      monthEntriesPath(first, 'spending', categoryId).split('?')[1],
    );
    params.set(
      'end',
      new SvelteURLSearchParams(monthEntriesPath(last, 'spending').split('?')[1]).get('end')!,
    );
    params.set('months', ordered.join(','));
    return `/entries?${params}`;
  }
</script>

<section aria-labelledby={`${id}-heading`}>
  <h3 id={`${id}-heading`} class:sr-only={!showLegend}>{title}</h3>
  {#if signed || (slices.length && BigInt(total) === 0n)}
    <p>
      <strong>{money(total)}</strong> spending after refunds. Percentage shares are unavailable for this
      split.
    </p>
    {#if showLegend}
      <ul>
        {#each slices as slice (slice.category?.id ?? 'uncategorized')}<li>
            <a href={resolve(path(slice.category?.id ?? null))}>
              <CategoryIcon name={slice.category?.name ?? 'Uncategorized'} />
              {slice.category?.name ?? 'Uncategorized'} · {money(slice.amount_cents)}
            </a>
          </li>{/each}
      </ul>
    {/if}
  {:else if BigInt(total) > 0n}
    <div class="expense-donut">
      <svg viewBox="0 0 42 42" aria-label={`${title} expense distribution`}>
        <title>{title} expense split</title>
        {#each segments as slice (slice.category?.id ?? 'uncategorized')}
          {@const key = slice.category?.id ?? 'uncategorized'}
          <a
            class:highlighted={activeCategory === key}
            onpointerenter={(event) => {
              if (event.pointerType !== 'touch') onpreview?.(key, 'pointer');
            }}
            onpointerleave={() => onpreview?.(null, 'pointer')}
            onfocus={() => onpreview?.(key, 'focus')}
            onblur={() => onpreview?.(null, 'focus')}
            href={resolve(path(slice.category?.id ?? null))}
            aria-label={`$<CategoryIcon name={slice.category?.name ?? 'Uncategorized'} />
                {slice.category?.name ?? 'Uncategorized'}: ${money(slice.amount_cents)}. View entries.`}
          >
            <title>
              <CategoryIcon name={slice.category?.name ?? 'Uncategorized'} />
              {slice.category?.name ?? 'Uncategorized'} · {money(slice.amount_cents)}
            </title>
            <circle
              cx="21"
              cy="21"
              r="15.915494309"
              fill="none"
              stroke={slice.color}
              stroke-width="8"
              stroke-dasharray={`${slice.percent} ${100 - slice.percent}`}
              stroke-dashoffset={-slice.offset}
              transform="rotate(-90 21 21)"
            />
          </a>
        {/each}
      </svg>
      <strong class="donut-total" class:below={money(total).length > 10}>
        {money(total)}<small>expenses</small>
      </strong>
    </div>
    {#if showLegend}<ul class="donut-legend">
        {#each segments as slice (slice.category?.id ?? 'uncategorized')}<li>
            <a href={resolve(path(slice.category?.id ?? null))}>
              <span class="swatch" style:background={slice.color} aria-hidden="true"></span><span>
                <CategoryIcon name={slice.category?.name ?? 'Uncategorized'} />
                {slice.category?.name ?? 'Uncategorized'}{slice.category?.archived
                  ? ' · Archived'
                  : ''}
              </span><strong>{money(slice.amount_cents)}</strong><span class="muted">
                {slice.percent.toFixed(1)}%
              </span>
            </a>
          </li>{/each}
      </ul>{/if}
  {:else}<p class="muted" class:empty-donut={showLegend}>
      {months.length
        ? 'No expenses in the selected months.'
        : 'Select completed months for an average.'}
    </p>{/if}
</section>

<style>
  .donut-legend :global(svg) {
    vertical-align: middle;
    margin-inline-end: 0.2rem;
  }
  section {
    min-width: 0;
  }
  .expense-donut {
    position: relative;
    width: 240px;
    max-width: 100%;
    margin: 1rem auto;
  }
  .empty-donut {
    display: grid;
    place-items: center;
    width: min(240px, 100%);
    aspect-ratio: 1;
    margin: 1rem auto;
    text-align: center;
  }
  svg {
    display: block;
    width: 100%;
  }
  svg a.highlighted circle,
  svg a:focus-visible circle {
    stroke-width: 10;
  }
  .donut-total {
    position: absolute;
    inset: 0;
    display: flex;
    flex-direction: column;
    justify-content: center;
    align-items: center;
    pointer-events: none;
    padding: 0 2.8rem;
    text-align: center;
    overflow-wrap: anywhere;
    font-size: 1.25rem;
    font-weight: 500;
  }
  .donut-total.below {
    position: static;
    padding: 0.5rem 0 0;
    font-size: 1rem;
  }
  .donut-total small {
    font-size: 0.875rem;
    color: var(--muted);
    font-weight: 400;
  }
  .donut-legend {
    list-style: none;
    margin: 0;
    padding: 0;
  }
  .donut-legend a {
    display: grid;
    grid-template-columns: 0.75rem minmax(0, 1fr) auto auto;
    gap: 0.5rem;
    align-items: center;
    min-height: 44px;
    color: var(--ink);
    text-decoration: none;
    font-size: 0.875rem;
  }
  .donut-legend a:hover {
    background: var(--soft);
  }
  .donut-legend strong {
    font-weight: 500;
  }
  .donut-legend a > span:nth-child(2) {
    overflow-wrap: anywhere;
  }
  .swatch {
    width: 0.75rem;
    height: 0.75rem;
    border-radius: 50%;
  }
</style>
