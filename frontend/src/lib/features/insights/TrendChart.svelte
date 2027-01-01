<script lang="ts">
  import Pictogram from '#lib/components/Pictogram.svelte';
  import { symbol } from '#lib/regional.ts';
  import { untrack } from 'svelte';
  import { resolve } from '$app/paths';
  import type { TrendMonth } from '#lib/api.ts';
  import { localDate, money, monthLabel } from '#lib/money.ts';
  import { monthEntriesPath } from '../dashboard/category-spending.ts';
  import { barPercent, monthStatus, chartScale } from './trend-display.ts';

  let {
    months,
    mode,
    selectedMonth,
    onselectmonth,
    categoryId = null,
    categoryName = 'Uncategorized',
  }: {
    months: TrendMonth[];
    mode: 'income_expenses' | 'category';
    selectedMonth: string;
    onselectmonth?: (month: string) => void;
    categoryId?: string | null;
    categoryName?: string;
  } = $props();
  const id = $props.id();
  const today = localDate();
  type Series = {
    key: 'income_cents' | 'spending_cents' | 'category_spending_cents';
    name: string;
    type: 'income' | 'spending';
  };
  let series: Series[] = $derived(
    mode === 'income_expenses'
      ? [
          { key: 'income_cents', name: 'Income', type: 'income' },
          { key: 'spending_cents', name: 'Expenses', type: 'spending' },
        ]
      : [{ key: 'category_spending_cents', name: 'Expenses', type: 'spending' }],
  );
  let title = $derived(
    mode === 'income_expenses' ? 'Income and expenses over time' : 'Category spending over time',
  );
  let showTargets = $derived(
    mode === 'category' && months.some((point) => point.category_target_cents != null),
  );
  const hasCredits = $derived(
    months.some((point) => series.some((s) => BigInt(point[s.key]) < 0n)),
  );
  let maximum = $derived.by(() => {
    let highest = 0n;
    for (const point of months) {
      for (const s of series) {
        const value = BigInt(point[s.key]);
        if (value > highest) highest = value;
      }
      if (showTargets) {
        const target = BigInt(point.category_target_cents ?? '0');
        if (target > highest) highest = target;
      }
    }
    return highest;
  });
  function path(month: string, type: 'income' | 'spending') {
    return monthEntriesPath(month, type, mode === 'category' ? categoryId : undefined);
  }
  let scale = $derived(chartScale(maximum));
  let plot = $state<HTMLDivElement>();
  $effect(() => {
    const currentPlot = plot;
    const targetMonth = selectedMonth;
    const index = untrack(() => months.findIndex((point) => point.month === targetMonth));
    const column = currentPlot?.querySelectorAll<HTMLDivElement>('.trend-month')[index];
    if (currentPlot && column && currentPlot.scrollWidth > currentPlot.clientWidth) {
      currentPlot.scrollLeft =
        column.offsetLeft - (currentPlot.clientWidth - column.offsetWidth) / 2;
    }
  });
</script>

<section
  class="trend-chart"
  class:category-chart={mode === 'category'}
  aria-labelledby={`${id}-title`}
>
  <div class="section-heading">
    <div>
      <h2 id={`${id}-title`}>{title}</h2>
      {#if mode === 'category'}<p class="muted category-caption">
          <Pictogram name={categoryName} />{categoryName}
        </p>{/if}
    </div>
  </div>
  <div class="trend-legend">
    {#each series as s (s.key)}<span>
        <span class="legend-swatch" class:income={s.type === 'income'} aria-hidden="true"
        ></span>{s.name}
      </span>{/each}
    {#if showTargets}
      <span><span class="target-key" aria-hidden="true"></span>Monthly target</span>
    {/if}
    <span class="muted">Scale: {symbol()}0–{money(scale.top.toString())}</span>
  </div>
  {#if mode === 'income_expenses'}
    <p class="muted chart-instruction">Select a bar to see that month’s budget comparison.</p>
  {/if}
  {#if hasCredits}<p class="muted">
      Refunds exceed purchases in some months. Negative spending is shown as a signed amount below
      the bars.
    </p>{/if}
  {#if hasCredits || maximum > 0n || mode === 'category'}
    <p class="muted chart-scroll-hint">Scroll for more months</p>
    <div class="trend-plot">
      <div class="trend-axis" aria-hidden="true">
        {#each [...scale.ticks].reverse() as tick (tick.toString())}<span
            style:top={`${100 - barPercent(tick.toString(), scale.top)}%`}
          >
            {money(tick.toString())}
          </span>{/each}
      </div>
      <div
        class="trend-scroll"
        bind:this={plot}
        style:--month-count={months.length}
        role="region"
        aria-label={`${title} chart; scroll for more months`}
      >
        <div class="trend-grid" aria-hidden="true">
          {#each scale.ticks as tick (tick.toString())}<span
              style:bottom={`${barPercent(tick.toString(), scale.top)}%`}
            ></span>{/each}
        </div>
        <div class="trend-columns" style:--month-count={months.length}>
          {#each months as point (point.month)}
            <div class="trend-month" class:selected={point.month === selectedMonth}>
              <div class="trend-bars">
                {#each series as s (s.key)}
                  {@const amount = money(point[s.key])}
                  {@const recordedHeight = Math.max(0, barPercent(point[s.key], scale.top))}
                  {@const height = `${recordedHeight}%`}
                  {@const status = monthStatus(point.month, today)}
                  {@const description = `${s.name}, ${mode === 'category' ? categoryName + ', ' : ''}${monthLabel(point.month)}: ${amount}${status ? ', ' + status : ''}.`}
                  {#snippet bar()}
                    <span
                      class="trend-bar"
                      class:income={s.type === 'income'}
                      class:nonzero={BigInt(point[s.key]) > 0n}
                      style:height
                      aria-hidden="true"
                    ></span>
                  {/snippet}
                  {#if onselectmonth}
                    <button
                      type="button"
                      class="trend-bar-target"
                      aria-label={`${description} Show budget comparison.`}
                      title={`${s.name}: ${amount}`}
                      onclick={() => onselectmonth(point.month)}
                    >
                      {@render bar()}
                    </button>
                  {:else}
                    {@const target = point.category_target_cents}
                    {@const targetHeight = barPercent(target ?? '0', scale.top)}
                    {@const targetLabel = target == null ? 'No target' : `Target: ${money(target)}`}
                    <a
                      class="trend-bar-target"
                      href={resolve(path(point.month, s.type))}
                      aria-label={`${description} ${targetLabel}. View entries.`}
                      title={`${amount} recorded · ${targetLabel}`}
                      style:--target-height={`${targetHeight}%`}
                      style:--label-height={`${targetHeight > recordedHeight && targetHeight - recordedHeight < 15 ? targetHeight : recordedHeight}%`}
                    >
                      <span class="category-amount" aria-hidden="true">{amount}</span>
                      {@render bar()}
                      {#if target != null}
                        <span class="target-marker" aria-hidden="true"></span>
                      {/if}
                    </a>
                  {/if}
                {/each}
              </div>
              <span class="trend-month-name">{monthLabel(point.month)}</span>
              {#if mode === 'income_expenses' && BigInt(point.spending_cents) < 0n}<a
                  href={resolve(path(point.month, 'spending'))}
                >
                  {money(point.spending_cents)}
                </a>{/if}
              <span class="trend-month-status">{monthStatus(point.month, today)}</span>
            </div>
          {/each}
        </div>
      </div>
    </div>
  {:else}
    <p class="muted trend-empty">No recorded income or expenses in this range.</p>
  {/if}
  {#if mode === 'income_expenses'}<details class="chart-table">
      <summary>Exact figures: income and expenses</summary>
      <div class="trend-table-scroll">
        <table>
          <caption class="sr-only">{title}</caption>
          <thead>
            <tr>
              <th scope="col">Month</th>{#each series as s (s.key)}<th scope="col">
                  {s.name}
                </th>{/each}<th scope="col"> Income minus expenses </th>
            </tr>
          </thead>
          <tbody>
            {#each months as point (point.month)}<tr>
                <th scope="row">
                  {monthLabel(point.month)}{#if monthStatus(point.month, today)}<span class="muted">
                      · {monthStatus(point.month, today)}
                    </span>{/if}
                </th>
                {#each series as s (s.key)}<td>
                    <a href={resolve(path(point.month, s.type))}>{money(point[s.key])}</a>
                  </td>{/each}
                <td>{money(point.net_cents, true)}</td>
              </tr>{/each}
          </tbody>
        </table>
      </div>
    </details>{/if}
</section>

<style>
  .trend-chart {
    --label-room: 0rem;
    margin: 1.75rem 0;
    min-width: 0;
  }
  .category-caption {
    display: flex;
    align-items: center;
    gap: 0.45rem;
  }
  .category-chart {
    --label-room: 1.6rem;
  }
  .trend-legend,
  .trend-legend > span {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.4rem 0.9rem;
    font-size: 0.875rem;
  }
  .legend-swatch {
    width: 0.75rem;
    height: 0.75rem;
    border-radius: 0.15rem;
    background: var(--accent);
  }
  .legend-swatch.income {
    background: repeating-linear-gradient(135deg, var(--status-ink) 0 2px, var(--paper) 2px 5px);
  }
  .trend-scroll {
    position: relative;
    overflow-x: auto;
    padding: 0 0.2rem 0.5rem;
    margin-top: 1rem;
  }
  .trend-plot {
    display: grid;
    grid-template-columns: minmax(4.5rem, auto) minmax(0, 1fr);
    gap: 0.4rem;
    margin-top: 1rem;
  }
  .trend-axis {
    position: relative;
    height: 190px;
    margin-top: calc(1rem + var(--label-room));
    font-size: 0.875rem;
    min-width: 0;
  }
  .trend-axis span {
    position: absolute;
    right: 0;
    transform: translateY(-50%);
    white-space: nowrap;
  }
  .trend-grid {
    position: absolute;
    top: var(--label-room);
    left: 0;
    right: 0;
    min-width: calc(var(--month-count) * 6rem);
    height: 190px;
    pointer-events: none;
  }
  .trend-grid span {
    position: absolute;
    left: 0;
    right: 0;
    border-bottom: 1px solid var(--line);
  }
  .trend-columns {
    display: grid;
    grid-template-columns: repeat(var(--month-count), minmax(0, 1fr));
    gap: 0.4rem;
    min-width: calc(var(--month-count) * 6rem);
  }
  .trend-month {
    text-align: center;
    min-width: 0;
    padding-top: var(--label-room);
  }
  .trend-bars {
    position: relative;
    display: flex;
    height: 190px;
    justify-content: center;
    border-bottom: 1px solid var(--line);
    gap: 3px;
  }
  .trend-bar-target {
    display: flex;
    align-items: end;
    flex: 1;
    min-width: 44px;
    max-width: 48px;
    height: 100%;
    border-radius: 0.2rem;
  }
  button.trend-bar-target {
    background: transparent;
    border: 0;
    padding: 0;
    cursor: pointer;
  }
  .category-amount {
    position: absolute;
    inset-inline: 0;
    bottom: calc(var(--label-height) + 0.25rem);
    color: var(--ink);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
    overflow-wrap: anywhere;
    pointer-events: none;
  }
  .target-key,
  .target-marker {
    width: 1.4rem;
    border-top: 3px solid var(--ink);
    box-shadow: 0 0 0 1px var(--paper);
  }
  .target-marker {
    position: absolute;
    left: 50%;
    bottom: var(--target-height);
    transform: translate(-50%, 50%);
    width: min(4rem, 90%);
  }
  .trend-bar-target:hover {
    background: var(--soft);
  }
  .trend-bar {
    display: block;
    width: 100%;
    background: var(--accent);
    border-radius: 0.2rem 0.2rem 0 0;
  }
  .trend-bar.nonzero {
    min-height: 2px;
  }
  .trend-bar.income {
    background: repeating-linear-gradient(135deg, var(--status-ink) 0 2px, var(--paper) 2px 5px);
  }
  .trend-month-name {
    display: block;
    font-size: 0.875rem;
    margin-top: 0.5rem;
  }
  .selected .trend-month-name {
    font-weight: 700;
  }
  .trend-month-status {
    display: block;
    color: var(--muted);
    min-height: 1.5rem;
    font-size: 0.875rem;
  }
  .trend-empty {
    padding: 1.25rem 0;
  }
  .trend-table-scroll {
    overflow-x: auto;
  }
  table {
    display: table;
    min-width: 28rem;
  }
  .chart-instruction {
    margin-top: 0.6rem;
    font-size: 0.875rem;
  }
  .chart-scroll-hint {
    display: none;
    margin-top: 0.6rem;
    font-size: 0.875rem;
  }
  @media (max-width: 780px) {
    .chart-scroll-hint {
      display: block;
    }
  }
  thead {
    display: table-header-group;
    position: static;
    width: auto;
    height: auto;
    clip: auto;
    overflow: visible;
  }
  tbody {
    display: table-row-group;
    width: auto;
  }
  tbody tr {
    display: table-row;
    padding: 0;
  }
  th,
  td {
    padding: 0.6rem 0.75rem;
  }
  th {
    text-align: left;
    font-weight: 500;
  }
  td {
    font-variant-numeric: tabular-nums;
  }
  td a {
    color: var(--accent);
  }
  summary {
    cursor: pointer;
    min-height: 44px;
    padding-block: 0.6rem;
  }
</style>
