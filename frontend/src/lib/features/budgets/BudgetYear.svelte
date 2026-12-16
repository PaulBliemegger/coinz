<script lang="ts">
  import { api, ApiError } from '#lib/api.ts';
  import { money, monthLabel } from '#lib/money.ts';

  import BudgetMonthDetail from './BudgetMonthDetail.svelte';
  import BudgetVariance from './BudgetVariance.svelte';

  interface BudgetMonth {
    month: string;
    has_plan: boolean;
    target_cents: string | null;
    targeted_spending_cents: string | null;
    remaining_cents: string | null;
    outside_spending_cents: string;
  }

  let {
    year,
    month,
    refresh,
    onselect,
    expanded = $bindable(null),
    onunauthorized,
  }: {
    year: string;
    month: string;
    refresh: number;
    onselect: (value: string) => void;
    expanded?: string | null;
    onunauthorized: () => void;
  } = $props();

  $effect(() => {
    if (expanded && !expanded.startsWith(`${year}-`)) expanded = null;
  });
  let rows = $state<BudgetMonth[] | null>(null);
  let error = $state('');
  let retry = $state(0);

  $effect(() => {
    const chosen = year;
    void refresh;
    void retry;
    let active = true;
    rows = null;
    error = '';
    api<BudgetMonth[]>(`/budgets/yearly/${chosen}`)
      .then((result) => {
        if (active) rows = result;
      })
      .catch((cause) => {
        if (!active) return;
        if (cause instanceof ApiError && cause.status === 401) onunauthorized();
        else if (cause instanceof ApiError && cause.status === 404)
          error =
            'This server does not provide annual budget reports. Check that the backend is up to date.';
        else error = cause instanceof Error ? cause.message : 'Could not load budget performance.';
      });
    return () => {
      active = false;
    };
  });
</script>

{#if error}
  <p class="error" role="alert">{error}</p>
  <button class="button" onclick={() => retry++}>Retry budget performance</button>
{:else if !rows}
  <p role="status">Loading budget performance…</p>
{:else}
  <p class="muted budget-scroll-hint">Scroll to see all budget columns.</p>
  <!-- svelte-ignore a11y_no_noninteractive_tabindex (Keyboard users need to scroll the table horizontally.) -->
  <div
    class="budget-year-scroll"
    role="region"
    aria-label="Annual budget comparison table"
    tabindex="0"
  >
    <table>
      <caption class="sr-only">Budget performance for {year}</caption>
      <thead>
        <tr>
          <th scope="col">Month</th>
          <th scope="col">Against target</th>
          <th scope="col">Spending in targeted categories</th>
          <th scope="col">Category targets</th>
          <th scope="col">Spending with no target</th>
        </tr>
      </thead>
      <tbody>
        {#each rows as row (row.month)}
          <tr id={`budget-month-${row.month}`} class:selected={row.month === month} tabindex="-1">
            <th scope="row">
              <button
                class="button quiet month-select"
                aria-expanded={expanded === row.month}
                aria-controls={`budget-detail-${row.month}`}
                onclick={() => {
                  expanded = expanded === row.month ? null : row.month;
                  onselect(row.month);
                }}
              >
                {monthLabel(row.month)}
                <span aria-hidden="true">{expanded === row.month ? '−' : '+'}</span>
              </button>
            </th>
            <td>
              {#if row.remaining_cents !== null}
                <BudgetVariance remaining={row.remaining_cents} month={row.month} />
              {:else}
                {row.has_plan ? 'No targets set' : 'No plan'}
              {/if}
            </td>
            <td>
              {row.targeted_spending_cents === null ? '—' : money(row.targeted_spending_cents)}
            </td>
            <td>
              {row.target_cents === null ? '—' : money(row.target_cents)}
            </td>
            <td>{money(row.outside_spending_cents)}</td>
          </tr>
          {#if expanded === row.month}
            <tr class="detail-row" id={`budget-detail-${row.month}`}>
              <td colspan="5">
                <BudgetMonthDetail month={row.month} {refresh} {onunauthorized} />
              </td>
            </tr>
          {/if}
        {/each}
      </tbody>
    </table>
  </div>
{/if}

<style>
  .budget-year-scroll {
    overflow-x: auto;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 0.65rem;
  }

  table {
    display: table;
    width: 100%;
    min-width: 39rem;
    border-collapse: collapse;
  }

  thead {
    position: static;
    width: auto;
    height: auto;
    clip: auto;
    overflow: visible;
  }

  tbody {
    display: table-row-group;
  }

  tr {
    display: table-row;
  }

  th,
  td {
    display: table-cell;
    padding: 0.6rem 0.75rem;
    text-align: left;
    vertical-align: middle;
    border-bottom: 1px solid var(--line);
  }

  th {
    background: var(--paper);
  }

  tbody th {
    padding-block: 0;
  }

  td {
    font-variant-numeric: tabular-nums;
  }

  .selected > * {
    background: var(--soft);
  }

  .month-select {
    display: flex;
    text-align: left;
    padding-inline: 0;
    font-weight: 600;
    gap: 0.5rem;
  }

  .budget-scroll-hint {
    display: none;
  }

  @media (max-width: 760px) {
    .budget-scroll-hint {
      display: block;
      font-size: 0.875rem;
      margin-bottom: 0.4rem;
    }

    th:first-child {
      position: sticky;
      left: 0;
      z-index: 1;
    }
  }
</style>
