<script lang="ts">
  import Advice from './Advice.svelte';
  import { selectEntry } from '../ledger/selection.ts';
  import RoundSelection from '#lib/components/selection/RoundSelection.svelte';
  import type { Transaction } from '#lib/api.ts';
  import { dateLabel, money } from '#lib/money.ts';
  import type { ClassificationItem } from '../classification/types.ts';
  import { reviewGroups } from './groups.ts';
  let {
    rows,
    categories,
    busy,
    save,
    pageNumber,
    pages,
    load,
  }: {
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
  const groups = $derived(reviewGroups(rows));
  let active = $state(-1);
  let selected = $state<string[]>([]);
  let category = $state('');
  function toggle(index: number) {
    active = index === active ? -1 : index;
    selected = [];
    category = '';
  }
</script>

<p class="muted">
  Page {pageNumber} of {pages} · Review one group on this page at a time (up to 100). Changing groups
  or pages clears your selection. Assigned entries stay in Ledger.
</p>
{#if pages > 1}<div class="actions">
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
{#each groups as group, index (group)}
  {@const total = group.rows.reduce((sum, e) => sum + BigInt(e.amount_cents), 0n)}
  <section>
    <button
      class="heading"
      aria-expanded={active === index}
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
      <div class="actions">
        {#if !group.individual}<label>
            <input
              type="checkbox"
              checked={!!eligible.length && chosen.length === eligible.length}
              disabled={busy || !eligible.length}
              onchange={(event) =>
                (selected = event.currentTarget.checked ? eligible.map((e) => e.id) : [])}
            /> Select group
          </label>{/if}
        <select aria-label="Category for selection" disabled={busy} bind:value={category}>
          <option value="">Choose category</option>
          {#each categories as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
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
        </div>
      {/each}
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
  select {
    flex: 1;
    min-width: 9rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    min-height: 44px;
  }
  input {
    width: 20px;
    min-height: 20px;
  }
</style>
