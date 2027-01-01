<script lang="ts">
  import { onMount, tick, untrack } from 'svelte';
  import { MediaQuery } from 'svelte/reactivity';
  import Pictogram from '#lib/components/Pictogram.svelte';
  import Advice from './Advice.svelte';
  import { selectEntry } from '../ledger/selection.ts';
  import RoundSelection from '#lib/components/selection/RoundSelection.svelte';
  import type { Transaction } from '#lib/api.ts';
  import { dateLabel, money } from '#lib/money.ts';
  import type { ClassificationItem } from '../classification/types.ts';
  import { reviewGroups, type ReviewPosition } from './groups.ts';
  let {
    reviewing,
    position,
    ongroupchanged,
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
    position: ReviewPosition | undefined;
    ongroupchanged: (position: ReviewPosition) => void;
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
  const wide = new MediaQuery('(min-width: 1001px)');
  const layoutId = $props.id();
  let layout: HTMLElement;
  let active = $state(
    untrack(() => {
      if (position) {
        const index = groups.findIndex(
          (group) =>
            Boolean(group.individual) === position?.individual &&
            group.rows.some((row) => position?.members.includes(row.id)),
        );
        if (index >= 0) return index;
        return Math.min(position.index, groups.length - 1);
      }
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
  function remember(index: number) {
    const group = groups[index];
    if (group)
      ongroupchanged({
        index,
        members: group.rows.map((row) => row.id),
        individual: Boolean(group.individual),
      });
  }
  onMount(() => {
    remember(active);
    if (reviewing) layout.querySelector<HTMLElement>('[data-active-group]')?.focus();
  });
  $effect(() => {
    if (wide.current && active < 0 && groups.length) {
      active = Math.min(position?.index ?? 0, groups.length - 1);
    }
  });
  function activate(index: number) {
    if (active === index && wide.current) return;
    active = active === index ? -1 : index;
    selected = [];
    category = '';
    search = '';
    remember(index);
  }
  async function move(event: KeyboardEvent, index: number) {
    if (!wide.current || event.altKey || event.ctrlKey || event.metaKey || event.shiftKey) return;
    const next =
      event.key === 'ArrowDown'
        ? Math.min(index + 1, groups.length - 1)
        : event.key === 'ArrowUp'
          ? Math.max(index - 1, 0)
          : event.key === 'Home'
            ? 0
            : event.key === 'End'
              ? groups.length - 1
              : undefined;
    if (next === undefined) return;
    event.preventDefault();
    activate(next);
    await tick();
    layout.querySelector<HTMLElement>('[data-active-group]')?.focus();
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
{#snippet groupButton(group: (typeof groups)[number], index: number)}
  <button
    class="heading"
    type="button"
    aria-expanded={active === index}
    aria-label={`${group.phrase} · ${group.rows.length}`}
    aria-controls={active === index ? `${layoutId}-detail` : undefined}
    aria-keyshortcuts={wide.current ? 'ArrowUp ArrowDown Home End' : undefined}
    data-active-group={active === index ? '' : undefined}
    tabindex={wide.current && active !== index ? -1 : 0}
    disabled={busy}
    onclick={() => activate(index)}
    onkeydown={(event) => move(event, index)}
  >
    <span>{group.phrase}</span>
    <strong class="group-count">{group.rows.length}</strong>
    {#if !wide.current}<span aria-hidden="true">{active === index ? '−' : '+'}</span>{/if}
  </button>
{/snippet}

{#snippet groupDetails(group: (typeof groups)[number])}
  {@const eligible = group.rows.filter((e) => !e.advice?.conflict)}
  {@const chosen = group.rows.filter((e) => selected.includes(e.id))}
  <section id={`${layoutId}-detail`} class="group-detail" aria-labelledby={`${layoutId}-title`}>
    <header class="group-summary">
      <h3 id={`${layoutId}-title`}>{wide.current ? group.phrase : 'Group entries'}</h3>
      <span>
        {money(
          String(group.rows.reduce((sum, entry) => sum + BigInt(entry.amount_cents), 0n)),
          true,
        )}
      </span>
    </header>
    <div class="actions">
      <strong class="scope" aria-live="polite">
        {chosen.length} of {eligible.length} available selected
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
      <div class="category-picker">
        <span class:empty={!category}>
          <Pictogram
            name={categories.find((item) => item.id === category)?.name ?? ''}
            foil={!!category}
          />
        </span>
        <select aria-label="Category for selection" disabled={busy} bind:value={category}>
          <option value="">
            {matches.length ? 'Choose category' : 'No matching categories'}
          </option>
          {#each matches as c (c.id)}<option value={c.id}>{c.name}</option>{/each}
        </select>
      </div>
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
  </section>
{/snippet}

<div class="review-layout" class:wide={wide.current} bind:this={layout}>
  {#if wide.current}
    <section class="group-index" aria-label="Groups on this page">
      <h3>Groups <span class="muted">· {groups.length}</span></h3>
      <ul>
        {#each groups as group, index (group)}
          <li>{@render groupButton(group, index)}</li>
        {/each}
      </ul>
    </section>
    {#if groups[active]}
      {@render groupDetails(groups[active])}
    {/if}
  {:else}
    <section class="group-index" aria-label="Groups on this page">
      <h3>Groups <span class="muted">· {groups.length}</span></h3>
      <ul>
        {#each groups as group, index (group)}
          <li>
            {@render groupButton(group, index)}
            {#if index === active}
              {@render groupDetails(group)}
              <button
                class="button quiet back"
                onclick={async () => {
                  activate(index);
                  await tick();
                  layout.querySelectorAll<HTMLButtonElement>('.heading')[index]?.focus();
                }}
              >
                Back to groups
              </button>
            {/if}
          </li>
        {/each}
      </ul>
    </section>
  {/if}
</div>

<style>
  .review-layout.wide {
    display: grid;
    grid-template-columns: minmax(12rem, 3fr) minmax(0, 7fr);
    gap: 1rem;
    align-items: start;
  }
  .group-index,
  .group-detail {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 0.8rem;
    background: var(--paper);
  }
  .group-index {
    padding: 0.45rem;
  }
  .wide .group-index {
    position: sticky;
    top: 1rem;
    max-height: calc(100dvh - 2rem);
    overflow: auto;
  }
  .group-index h3 {
    margin: 0;
    padding: 0.45rem 0.6rem;
  }
  .group-index ul {
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .group-index li + li {
    margin-top: 0.2rem;
  }
  .heading {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    padding: 0.55rem 0.6rem;
    text-align: left;
    border: 1px solid transparent;
    border-radius: 0.55rem;
    color: var(--ink);
    background: transparent;
  }
  .heading > span:first-child {
    flex: 1;
    overflow-wrap: anywhere;
  }
  .heading:hover,
  .heading[aria-expanded='true'] {
    background: var(--soft);
  }
  .heading[aria-expanded='true'] {
    border-color: var(--line);
    box-shadow: inset 3px 0 var(--accent);
    font-weight: 700;
  }
  .group-count {
    min-width: 1.65rem;
    padding-inline: 0.3rem;
    border-radius: 0.4rem;
    background: var(--canvas);
    color: var(--ink);
    text-align: center;
    font-variant-numeric: tabular-nums;
  }
  .group-detail {
    padding: clamp(0.55rem, 1.5vw, 1rem);
  }
  .group-index .group-detail {
    border: 0;
  }
  .group-summary {
    display: flex;
    align-items: baseline;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.3rem 0.75rem;
  }
  .group-summary h3 {
    margin: 0;
    padding: 0;
    overflow-wrap: anywhere;
  }
  .group-summary span,
  .row > strong {
    font-variant-numeric: tabular-nums;
  }
  .row,
  .actions {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    padding: 0.55rem 0;
  }
  .row {
    border-top: 1px solid var(--line);
  }
  .row div {
    flex: 1;
    min-width: 6rem;
    overflow-wrap: anywhere;
  }
  .scope {
    flex-basis: 100%;
    font-size: 0.875rem;
  }
  .category-picker,
  input[type='search'] {
    max-width: 100%;
    flex: 1;
    min-width: min(100%, 10rem);
  }
  .category-picker {
    display: flex;
    align-items: center;
    gap: 0.35rem;
  }
  .category-picker select {
    min-width: 0;
    width: 100%;
  }
  .category-picker .empty {
    visibility: hidden;
  }
  .back {
    margin: 0 0.55rem 0.55rem;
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
