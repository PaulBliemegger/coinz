<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { dateLabel } from '#lib/regional.ts';
  import DateField from '#lib/components/DateField.svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { onMount, tick } from 'svelte';
  import { api, ApiError, type EntriesPage, type Source, type Transaction } from '#lib/api.ts';
  import { localDate, money } from '#lib/money.ts';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import TransactionEditor from './TransactionEditor.svelte';
  import Queue from '../categorise/Queue.svelte';
  let sorting = $state(false);
  import EntriesList from './EntriesList.svelte';
  import EntryClassificationFilters from './EntryClassificationFilters.svelte';
  let {
    owner,
    reportFailed = $bindable(false),
    sources,
    catalog,
    oncatalogchanged,
    onsourcecreated,
    always,
    refresh,
    onchanged,
    oncreaterule,
    onunauthorized,
  }: {
    onunauthorized: () => void;
    oncreaterule: (entry: Transaction) => void;
    sources: Source[];
    catalog: ClassificationCatalog;
    oncatalogchanged: () => Promise<void>;
    onsourcecreated: (source: Source) => void;
    always: boolean;
    owner: string;
    reportFailed?: boolean;
    refresh: number;
    onchanged: (notice: string) => Promise<void>;
  } = $props();
  let expanded = $state(false);
  let filtersButton = $state<HTMLButtonElement>();
  function reset() {
    period = 'month';
    start = end = importBatch = search = appliedSearch = '';
    selectedMonths = [];
    categoryIds = [];
    labelIds = [];
    labelMatch = 'any';
    uncategorized = unlabeled = false;
    entryType = 'all';
    page = 1;
  }
  let period = $state('month');
  let importBatch = $state('');
  let year = $state<number | undefined>(Number(localDate().slice(0, 4)));
  let start = $state('');
  let end = $state('');
  let search = $state('');
  let appliedSearch = $state('');
  let page = $state(1);
  let sort = $state('newest');
  let categoryIds = $state<string[]>([]);
  let labelIds = $state<string[]>([]);
  let uncategorized = $state(false);
  let unlabeled = $state(false);
  let labelMatch = $state('any');
  let selectedMonths = $state<string[]>([]);
  let entryType = $state('all');
  let loadedQuery = '';
  let data = $state<EntriesPage | null>(null);
  let loading = $state(false);
  let error = $state('');
  let retry = $state(0);
  let editing = $state<Transaction | null>(null);
  let pendingFocus: string | undefined;
  function goToPage(nextPage: number) {
    if (nextPage !== page) {
      pendingFocus = 'ledger-results';
      page = nextPage;
    }
  }
  async function changed(notice: string, focusId?: string) {
    pendingFocus = focusId;
    await onchanged(notice);
  }
  onMount(() => {
    const params = new SvelteURLSearchParams(window.location.search);
    importBatch = params.get('import_batch') ?? '';
    selectedMonths = params.get('months')?.split(',').filter(Boolean) ?? [];
    labelIds = params.get('label_ids')?.split(',').filter(Boolean) ?? [];
    categoryIds = params.get('category_ids')?.split(',').filter(Boolean) ?? [];
    uncategorized = params.get('uncategorized') === 'true';
    const requestedType = params.get('entry_type');
    if (requestedType === 'spending' || requestedType === 'income') entryType = requestedType;
    if (
      importBatch ||
      params.has('all') ||
      params.has('start') ||
      params.has('end') ||
      params.has('months')
    ) {
      start = params.get('start') ?? '';
      end = params.get('end') ?? '';
      period = 'custom';
    }
  });
  let query = $derived.by(() => {
    const now = localDate();
    const params = new SvelteURLSearchParams({ page: String(page), page_size: '25' });
    if (period === 'month') {
      const [y, m] = now.split('-').map(Number);
      const last = new Date(y, m, 0).getDate();
      params.set('start', now.slice(0, 7) + '-01');
      params.set('end', now.slice(0, 7) + `-${last}`);
    } else if (period === 'year') {
      params.set('start', `${String(year ?? '').padStart(4, '0')}-01-01`);
      params.set('end', `${String(year ?? '').padStart(4, '0')}-12-31`);
    } else {
      if (start) params.set('start', start);
      if (end) params.set('end', end);
    }
    if (importBatch) params.set('import_batch', importBatch);
    if (appliedSearch) params.set('q', appliedSearch);
    if (categoryIds.length) params.set('category_ids', categoryIds.join(','));
    if (labelIds.length) params.set('label_ids', labelIds.join(','));
    if (uncategorized) params.set('uncategorized', 'true');
    if (unlabeled) params.set('unlabeled', 'true');
    params.set('label_match', labelMatch);
    params.set('entry_type', entryType);
    if (sort !== 'newest') params.set('sort', sort);
    if (selectedMonths.length) params.set('months', selectedMonths.join(','));
    return params.toString();
  });
  $effect(() => {
    const path = query;
    void refresh;
    void retry;
    let active = true;
    let previouslyFocused: Element | null = null;
    loading = path !== loadedQuery;
    error = '';
    reportFailed = false;
    api<EntriesPage>(`/entries?${path}`)
      .then((result) => {
        if (active) {
          previouslyFocused = document.activeElement;
          data = result;
          loadedQuery = path;
          page = result.page;
        }
      })
      .catch((cause) => {
        if (active) {
          if (cause instanceof ApiError && cause.status === 401) onunauthorized();
          else {
            reportFailed = true;
            error = cause instanceof Error ? cause.message : 'Could not load entries.';
          }
        }
      })
      .finally(async () => {
        if (active) {
          loading = false;
          await tick();
          if (active && pendingFocus) {
            (
              document.getElementById(pendingFocus) ?? document.getElementById('ledger-heading')
            )?.focus();
            pendingFocus = undefined;
          } else if (active && previouslyFocused && !previouslyFocused.isConnected) {
            document.getElementById('ledger-heading')?.focus();
          }
        }
      });
    return () => {
      active = false;
    };
  });
</script>

{#if sorting}
  <button
    class="button quiet"
    onclick={() => {
      sorting = false;
      retry++;
    }}
  >
    Back to filtered Ledger
  </button>
  {#key refresh}<Queue
      {owner}
      {sources}
      {oncatalogchanged}
      {catalog}
      {query}
      scope={importBatch ? 'Selected import · Ledger filters' : 'Filtered Ledger'}
      {onsourcecreated}
      {onunauthorized}
    />{/key}
{:else}
  <h2 id="ledger-heading" tabindex="-1" class="sr-only">Entries workspace</h2>
  {#if importBatch}
    <p class="notice">
      Showing entries added by this import.
      <button
        class="button quiet"
        onclick={() => {
          importBatch = '';
          page = 1;
        }}
      >
        Clear import filter
      </button>
    </p>
  {/if}
  <div class="ledger-controls" class:expanded>
    <form
      class="search-form"
      onsubmit={(event) => {
        event.preventDefault();
        appliedSearch = search.trim();
        page = 1;
      }}
    >
      <label>
        <span class="sr-only">Search descriptions</span><input
          type="search"
          bind:value={search}
          maxlength="200"
          placeholder={copy.search}
        />
      </label><button class="button">Search</button>
      <button
        type="button"
        class="button quiet toggle"
        aria-expanded={expanded}
        bind:this={filtersButton}
        onclick={() => (expanded = !expanded)}
      >
        Filters
      </button>
    </form>
    <section class="workspace-filters" aria-label="Entry filters">
      <fieldset class="period-pills ledger-pills">
        <legend class="sr-only">Period</legend>
        <span class="filter-group-name" aria-hidden="true">Period</span>
        {#each [['month', 'Current month'], ['year', 'Year'], ['custom', 'Custom']] as [value, label] (value)}
          <label class:chosen={period === value}>
            <input
              type="radio"
              name="period"
              {value}
              bind:group={period}
              onchange={() => {
                page = 1;
                selectedMonths = [];
              }}
            />{label}
          </label>
        {/each}
      </fieldset>
      {#if period === 'year'}<label>
          Year<input
            type="number"
            min="1"
            max="9999"
            bind:value={year}
            onchange={() => {
              page = 1;
              selectedMonths = [];
            }}
          />
        </label>{/if}
      {#if period === 'custom'}<DateField
          label="From"
          value={start}
          onchange={(value) => {
            start = value;
            page = 1;
            selectedMonths = [];
          }}
        /><DateField
          label="Through"
          value={end}
          onchange={(value) => {
            end = value;
            page = 1;
            selectedMonths = [];
          }}
        />{/if}
    </section>
    <EntryClassificationFilters
      {catalog}
      bind:entryType
      bind:categoryIds
      bind:labelIds
      bind:uncategorized
      bind:unlabeled
      bind:labelMatch
      onchange={() => (page = 1)}
    />
    {#if expanded}
      <div class="mobile-actions">
        <button class="button" onclick={reset}>Reset</button>
        <button
          class="button primary"
          onclick={() => {
            expanded = false;
            filtersButton?.focus();
          }}
        >
          Show results
        </button>
      </div>
    {/if}
  </div>
  {#if appliedSearch}<button
      class="filter-chip"
      onclick={() => {
        search = appliedSearch = '';
        page = 1;
      }}
    >
      Clear search “{appliedSearch}” ×
    </button>{/if}
  {#if selectedMonths.length}<p class="muted">
      Selected months: {selectedMonths.join(', ')}
      <button
        class="button quiet"
        onclick={() => {
          selectedMonths = [];
          page = 1;
        }}
      >
        Clear month selection
      </button>
    </p>{/if}
  {#if error}<p class="error" role="alert">
      Could not refresh Ledger. {error}
      <button class="button" onclick={() => retry++}>Retry</button>
    </p>
  {:else if loading}<p role="status">Finding the paper trail…</p>
  {:else if data}
    <div
      class="result-totals"
      class:wide-figures={[
        data.totals.income_cents,
        data.totals.spending_cents,
        data.totals.net_cents,
      ].some((value) => money(value, true).length > 10)}
      aria-label="Filtered totals"
    >
      <span>
        <small>Spending</small><strong data-testid="spending">
          {money(data.totals.spending_cents)}
        </strong>
      </span><span>
        <small>Income</small><strong data-testid="income">
          {money(data.totals.income_cents)}
        </strong>
      </span><span>
        <small>Net</small><strong data-testid="net">
          {money(data.totals.net_cents, true)}
        </strong>
      </span>
    </div>
    <section class="ledger" aria-label="Entries">
      <div class="section-heading">
        <h2 class="sr-only" id="ledger-results" tabindex="-1">The entries</h2>
        <div class="ledger-list-tools">
          <div class="match">
            <div class="scope muted">
              {period === 'custom' && !start && !end
                ? 'All recorded history'
                : period === 'month'
                  ? 'This month'
                  : period === 'year'
                    ? `Calendar year ${year}`
                    : `${dateLabel(start) || 'Beginning'} – ${dateLabel(end) || 'Latest'}`}{#if period !== 'month'}<button
                  class="button quiet"
                  aria-label="Clear period"
                  onclick={() => {
                    period = 'month';
                    selectedMonths = [];
                    page = 1;
                  }}
                >
                  ×
                </button>{/if}
            </div>
            <span>{data.totals.transaction_count} matching</span>
            <button
              class="sort-link"
              onclick={() => {
                sorting = true;
                window.scrollTo(0, 0);
              }}
            >
              Categorise {data.unsorted_count} unsorted
            </button>
          </div>
          <label>
            <span class="sr-only">Sort entries</span>
            <select
              bind:value={sort}
              onchange={() => {
                page = 1;
                pendingFocus = 'ledger-results';
              }}
            >
              <option value="newest">Newest first</option>
              <option value="oldest">Oldest first</option>
              <option value="highest">Highest amount</option>
            </select>
          </label>
        </div>
      </div>
      {#if data.entries.length}
        {#key query}<EntriesList
            entries={data.entries}
            onedit={(entry) => (editing = entry)}
            {catalog}
            {oncreaterule}
            {refresh}
            {oncatalogchanged}
            {always}
            scope="this page"
            onchanged={changed}
          />{/key}
      {:else}<div class="empty-state">
          <h3>
            {appliedSearch ? 'No matching descriptions.' : 'Nothing recorded for this period.'}
          </h3>
          <p>
            {appliedSearch ? copy.noMatches : copy.emptyLedger} Try another search or a wider date range.
          </p>
        </div>{/if}
      {#if data.pages > 1}
        <nav class="pagination" aria-label="Entries pages">
          <button class="button quiet" disabled={page <= 1} onclick={() => goToPage(1)}>
            First
          </button>
          <button class="button quiet" disabled={page <= 1} onclick={() => goToPage(page - 1)}>
            Previous
          </button>
          <span>Page {data.page} of {data.pages}</span>
          <button
            class="button quiet"
            disabled={page >= data.pages}
            onclick={() => goToPage(page + 1)}
          >
            Next
          </button>
          <button
            class="button quiet"
            disabled={page >= data.pages}
            onclick={() => goToPage(data?.pages ?? page)}
          >
            Last
          </button>
        </nav>
      {/if}
    </section>
  {/if}
{/if}
{#if editing}
  {@const editedEntry = editing}
  <TransactionEditor
    entry={editedEntry}
    {sources}
    {catalog}
    {refresh}
    {onsourcecreated}
    {oncatalogchanged}
    {onunauthorized}
    onclose={async (saved) => {
      const focusId = `entry-${editedEntry.id}-edit`;
      editing = null;
      if (saved) await changed('Transaction updated.', focusId);
      else {
        await tick();
        (document.getElementById(focusId) ?? document.getElementById('ledger-heading'))?.focus();
      }
    }}
  />
{/if}

<style>
  .sort-link {
    color: var(--accent);
    background: none;
    border: none;
    text-decoration: underline;
    padding: 0 0.25rem;
    min-height: 36px;
  }
  .toggle,
  .mobile-actions {
    display: none;
  }
  .ledger-list-tools {
    width: 100%;
    justify-content: space-between;
  }
  .match {
    font-size: 0.875rem;
  }
  .scope {
    display: flex;
    align-items: center;
    overflow-wrap: anywhere;
  }
  .scope button {
    min-width: 44px;
  }
  .search-form {
    margin: 0;
    gap: 0.4rem;
  }
  .search-form label {
    flex: 1;
    min-width: 0;
  }
  .section-heading {
    margin: 0;
  }
  @media (min-width: 761px) {
    .ledger-controls {
      display: flex;
      flex-wrap: wrap;
      align-items: center;
      gap: 0.5rem;
    }
    .search-form {
      order: 1;
      flex: 1;
      min-width: 17rem;
      width: auto;
    }
    .ledger-controls :global(.entry-classification-filters),
    .mobile-actions {
      order: 2;
      width: 100%;
      margin: 0;
    }
  }
  @media (max-width: 760px) {
    .toggle,
    .mobile-actions {
      display: flex;
      gap: 0.5rem;
    }
    .ledger-controls:not(.expanded) .workspace-filters,
    .ledger-controls:not(.expanded) :global(.entry-filter-controls) {
      display: none;
    }
    .ledger-controls:not(.expanded) :global(.entry-classification-filters) {
      margin: 0;
    }
    .search-form .button {
      padding-inline: 0.55rem;
    }
    .result-totals {
      margin: 0.5rem 0;
    }
    .ledger-list-tools label {
      max-width: 52%;
    }
    .ledger-list-tools select {
      width: 100%;
    }
    .match {
      flex: 1;
      min-width: 7rem;
    }
  }
</style>
