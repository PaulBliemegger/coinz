<script lang="ts">
  import { untrack } from 'svelte';
  import Advice from './Advice.svelte';
  import { selectEntry } from '../ledger/selection.ts';
  import RoundSelection from '#lib/components/selection/RoundSelection.svelte';
  import type { Transaction } from '#lib/api.ts';
  import { dateLabel, money } from '#lib/money.ts';
  import type { ClassificationItem } from '../classification/types.ts';
  import { reviewGroups } from './groups.ts';
  let {
    reviewing,
    anchor,
    edit,
    rows,
    categories,
    busy,
    save,
    pageNumber,
    pages,
    load,
  }: {
    reviewing: string;
    anchor: string;
    edit: (entry: Transaction) => void;
    rows: Transaction[];
    categories: ClassificationItem[];
    busy: boolean;
    save: (
      entries: Transaction[],
      category: string,
      phrase?: string,
      suggestion?: boolean,
    ) => Promise<void>;
    pageNumber: number;
    pages: number;
    load: (page: number) => Promise<void>;
  } = $props();
  const groups = $derived(
    reviewGroups(rows).filter(
      (group) => !reviewing || group.rows.some((row) => row.id === reviewing),
    ),
  );
  let active = $state(
    untrack(() => {
      const index = groups.findIndex((group) => group.rows.some((row) => row.id === anchor));
      if (index >= 0) return index;
      return Math.max(
        0,
        groups.findIndex((group) => group.rows.some((row) => !row.advice?.conflict)),
      );
    }),
  );
  let search = $state('');
  const matches = $derived(
    categories.filter((c) => c.name.toLowerCase().includes(search.trim().toLowerCase())),
  );
  let selected = $state<string[]>([]);
  let category = $state('');
  function focusReview(node: HTMLButtonElement) {
    if (reviewing) node.focus();
  }
  function toggle(index: number) {
    active = index === active ? -1 : index;
    selected = [];
    category = '';
    search = '';
  }
</script>

<p class="muted">
  {#if reviewing}Review this group. Apply returns to Focus. Choose Focus to go back without saving.
  {:else}Page {pageNumber} of {pages} · Select within one group on this page (up to 100). Changing group
    or page clears the selection.{/if}
</p>
{#if pages > 1 && !reviewing}<div class="actions">
    <button class="button" disabled={busy || pageNumber === 1} onclick={() => load(pageNumber - 1)}>
      Previous
    </button>
    <button
      class="button"
      disabled={busy || pageNumber === pages}
      onclick={() => load(pageNumber + 1)}
    >
      Next
    </button>
  </div>{/if}
<p class="muted">{groups.length} {groups.length === 1 ? 'group' : 'groups'} on this page</p>
{#each groups as group, index (group)}
  {@const total = group.rows.reduce((sum, e) => sum + BigInt(e.amount_cents), 0n)}
  <section>
    <button
      use:focusReview
      class="heading"
      aria-expanded={active === index}
      aria-controls={'review-group-' + index}
      disabled={busy}
      onclick={() => toggle(index)}
    >
      <strong>{group.phrase} · {group.rows.length}</strong><span>
        {money(String(total), true)}
        {active === index ? '−' : '+'}
      </span>
    </button>
    {#if active === index}
      {@const eligible = group.rows.filter((e) => !e.advice?.conflict)}
      {@const chosen = group.rows.filter((e) => selected.includes(e.id))}
      <div id={'review-group-' + index}>
        <div class="actions">
          <strong class="scope" aria-live="polite">
            {chosen.length} of {eligible.length} available selected · {group.phrase} · Page {pageNumber}
          </strong>
          {#if !group.individual}<label>
              <input
                type="checkbox"
                checked={!!eligible.length && chosen.length === eligible.length}
                disabled={busy || !eligible.length}
                onchange={(event) =>
                  (selected = event.currentTarget.checked ? eligible.map((e) => e.id) : [])}
              /> Select group
            </label>{/if}
          <input
            type="search"
            aria-label="Filter categories"
            placeholder="Find category"
            disabled={busy}
            value={search}
            oninput={(event) => {
              search = event.currentTarget.value;
              category = matches.length === 1 ? matches[0].id : '';
            }}
            onkeydown={(event) => {
              if (event.key === 'Enter' && !event.isComposing && matches.length)
                category = matches[0].id;
            }}
          />
          <select aria-label="Category for selection" disabled={busy} bind:value={category}>
            <option value="">
              {matches.length ? 'Choose category' : 'No matching categories'}
            </option>
            {#each matches as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
          </select>
          <button
            class="button primary"
            disabled={busy || !category || !chosen.length}
            onclick={() => save(chosen, category, group.individual ? undefined : group.phrase)}
          >
            Apply to {chosen.length} selected
          </button>
        </div>
        {#each group.rows as entry (entry.id)}
          <div class="row">
            <RoundSelection
              label={'Select ' + entry.description + ' ' + money(entry.amount_cents, true)}
              selected={selected.includes(entry.id)}
              disabled={busy || entry.advice?.conflict}
              onselect={(checked) => (selected = selectEntry(selected, entry.id, checked))}
            />
            <div>
              {entry.description}<br /><small>
                {dateLabel(entry.date)} · {entry.source_name ?? 'No source'}{entry.labels.length
                  ? ' · '
                  : ''}
                {entry.labels.map((l) => l.name).join(' · ')}
              </small>
              <Advice
                {entry}
                {categories}
                disabled={busy || !!chosen.length}
                accept={(id) => save([entry], id, undefined, true)}
              />
            </div>
            <strong>{money(entry.amount_cents, true)}</strong>
            <button
              class="button quiet"
              aria-label={'Edit entry: ' + entry.description}
              data-edit-entry={entry.id}
              disabled={busy}
              onclick={() => edit(entry)}
            >
              Edit entry
            </button>
          </div>
        {/each}
      </div>
    {/if}
  </section>
{/each}

<style>
  section {
    border-bottom: 1px solid var(--line);
  }
  .heading,
  .row,
  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    padding: 0.55rem 0;
  }
  .heading {
    width: 100%;
    text-align: left;
    justify-content: space-between;
    border: none;
    color: var(--ink);
    background: transparent;
    min-height: 54px;
  }
  .row {
    border-top: 1px solid var(--line);
  }
  .row div {
    flex: 1;
    min-width: 6rem;
  }
  .actions {
    background: var(--paper);
    padding: 0.6rem;
    border-radius: 0.7rem;
  }
  .scope {
    flex-basis: 100%;
    font-size: 0.875rem;
  }
  input[type='search'],
  select {
    max-width: 100%;
    flex: 1;
    min-width: 9rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    min-height: 44px;
  }
  input[type='checkbox'] {
    width: 20px;
    min-height: 20px;
  }
</style>
