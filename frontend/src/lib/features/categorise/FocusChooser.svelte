<script lang="ts">
  import { tick } from 'svelte';
  import { resolve } from '$app/paths';
  import type { Transaction } from '#lib/api.ts';
  import { modifier } from '#lib/keyboard.ts';
  import type { ClassificationItem } from '../classification/types.ts';
  import CategoryIcon from '../classification/CategoryIcon.svelte';
  import LabelChip from '../classification/LabelChip.svelte';
  import Advice from './Advice.svelte';
  import Favourites from './Favourites.svelte';
  import LabelChoices from './LabelChoices.svelte';
  import { moveHighlight, searchNames } from './search.ts';

  let {
    entry,
    categories,
    labels,
    quick,
    pins,
    pin,
    busy,
    skip,
    canUndo,
    edit,
    assign,
    similarCount,
    review,
    twoStep,
    setMode,
  }: {
    entry: Transaction;
    categories: ClassificationItem[];
    labels: ClassificationItem[];
    quick: ClassificationItem[];
    pins: string[];
    pin: (ids: string[]) => void;
    busy: boolean;
    skip: () => void;
    canUndo: boolean;
    edit: () => void;
    assign: (category: string, suggestion: boolean, labels: string[]) => Promise<void>;
    similarCount?: number;
    review: () => void;
    twoStep: boolean;
    setMode: (value: boolean) => void;
  } = $props();

  let field = $state<HTMLInputElement>();
  let help: HTMLDialogElement;
  let labelChoices = $state<ReturnType<typeof LabelChoices>>();
  let inSearch = $state(false);
  let search = $state('');
  let index = $state(0);
  let staged = $state<{ id: string; suggestion: boolean }>();
  let pending = $state<string[]>([]);
  const available = $derived(
    labels.filter((l) => !l.archived && !entry.labels.some((e) => e.id === l.id)),
  );
  const additions = $derived(available.filter((l) => pending.includes(l.id)));
  const ids = $derived(additions.map((l) => l.id));
  const category = $derived(categories.find((c) => c.id === staged?.id));
  const suggested = $derived(
    !entry.advice?.conflict && categories.find((c) => c.id === entry.advice?.category_id),
  );
  const searching = $derived(search.length > 0);
  const noun = $derived(category ? 'labels' : 'categories');
  const results = $derived(
    searching
      ? searchNames(category ? available : categories, search)
      : category
        ? available.slice(0, 6)
        : quick,
  );

  export function isSearch(target: EventTarget | null) {
    return !!field && target === field;
  }
  export function restoreSearch() {
    if (!searching || !field) return false;
    field.focus();
    return true;
  }
  function focus() {
    if (!restoreSearch()) field?.closest('.queue')?.querySelector<HTMLElement>('.receipt')?.focus();
  }
  function clear() {
    search = '';
    index = 0;
  }
  export function reconcile() {
    pending = ids;
    if (
      staged &&
      (!category || (staged.suggestion && (!suggested || suggested.id !== staged.id)))
    ) {
      back();
      return false;
    }
    if (!results[index]) index = 0;
    return true;
  }
  export function reset() {
    clear();
    staged = undefined;
    pending = [];
  }
  function back() {
    staged = undefined;
    clear();
    focus();
  }
  function toggle(id: string) {
    pending = ids.includes(id) ? ids.filter((i) => i !== id) : [...ids, id];
    clear();
    focus();
  }
  function finish(id?: string) {
    if (!category || !staged) return;
    if (id && !ids.includes(id)) pending = [...ids, id];
    void assign(category.id, staged.suggestion, ids);
  }
  function choose(id: string, suggestion = false) {
    if (category) finish(id);
    else if (twoStep) {
      staged = { id, suggestion };
      clear();
      focus();
    } else void assign(id, suggestion, ids);
  }
  export function shortcut(event: KeyboardEvent) {
    const { key, shiftKey, repeat } = event;
    const inField = isSearch(event.target);
    const altGraph = event.getModifierState('AltGraph');
    if (
      key === '@' &&
      !category &&
      !twoStep &&
      !searching &&
      available.length &&
      !event.metaKey &&
      (altGraph || (!event.altKey && !event.ctrlKey))
    ) {
      event.preventDefault();
      if (!repeat) void labelChoices?.open();
      return;
    }
    if (altGraph || event.ctrlKey || event.metaKey || event.altKey) return;
    if (key === 'Enter') {
      event.preventDefault();
      if (repeat) return;
      if (shiftKey) edit();
      else if (searching && results[index]) choose(results[index].id);
      else if (!searching && !category && suggested) choose(suggested.id, true);
      return;
    }
    if (repeat || !field) return;
    if (key === 'Escape' && (searching || inField)) {
      event.preventDefault();
      clear();
      focus();
      return;
    }
    if (searching) {
      if (shiftKey) return;
      if (key === 'ArrowUp' || key === 'ArrowDown') {
        index = moveHighlight(event, results.length, index);
        void tick().then(() =>
          field
            ?.closest('.queue')
            ?.querySelector('[data-highlighted="true"]')
            ?.scrollIntoView({ block: 'nearest' }),
        );
      }
      return;
    }
    const slot =
      shiftKey && category ? /^(?:Digit|Numpad)([1-6])$/.exec(event.code)?.[1] : undefined;
    if (slot && results[Number(slot) - 1]) {
      event.preventDefault();
      toggle(results[Number(slot) - 1].id);
    } else if (key === '?') {
      event.preventDefault();
      help.showModal();
    } else if (!shiftKey && /^[1-6]$/.test(key) && results[Number(key) - 1]) {
      event.preventDefault();
      choose(results[Number(key) - 1].id);
    } else if (!shiftKey && category && (key === '0' || key === 'Backspace')) {
      event.preventDefault();
      if (key === '0') finish();
      else back();
    } else if (!shiftKey && !category && key === 'ArrowRight') {
      event.preventDefault();
      skip();
    } else if (!inField && /^\p{L}$/u.test(key)) {
      event.preventDefault();
      field.focus();
      search = key;
      index = 0;
    }
  }
</script>

{#if categories.length}
  <div class="line">
    {#if !category}<button class="button quiet" disabled={busy} onclick={skip}>Skip</button>{/if}
    <div class="view-switch" role="group" aria-label="Assignment mode">
      {#each [false, true] as value (value)}
        <button
          disabled={busy}
          aria-pressed={twoStep === value}
          onclick={() => {
            if (twoStep !== value) {
              reset();
              setMode(value);
            }
            focus();
          }}
        >
          {value ? 'Category + label' : 'Category only'}
        </button>
      {/each}
    </div>
    <button class="button quiet shortcuts" aria-label="Shortcuts" onclick={() => help.showModal()}>
      <span class="help-icon" aria-hidden="true">?</span><span class="shortcut-label">
        Shortcuts
      </span>
    </button>
  </div>
  {#if twoStep}<strong role="status">
      {category ? '2 · Labels for ' + category.name : '1 · Choose a category'}
    </strong>{/if}
  <div class="line">
    <input
      type="search"
      aria-label={'Search ' + noun}
      placeholder={'Search ' + noun}
      bind:this={field}
      bind:value={search}
      readonly={busy}
      onfocus={() => (inSearch = true)}
      onblur={() => (inSearch = false)}
      oninput={() => (index = 0)}
      role="combobox"
      aria-expanded={searching}
      aria-controls={searching ? 'focus-results' : undefined}
      aria-autocomplete="list"
      aria-activedescendant={searching && results[index] ? 'focus-choice-' + index : undefined}
    />
    {#if category}
      <button class="button quiet" disabled={busy} onclick={back}>Back</button>
      <button class="button" disabled={busy} onclick={() => finish()}>Finish</button>
    {/if}
  </div>
  {#snippet hints()}
    <div class="keyboard-hint muted">
      {#if searching}
        {#if results.length}<span><kbd>↑ ↓</kbd> Move</span><span>
            <kbd>Enter</kbd> Choose
          </span>{/if}
        <span><kbd>Esc</kbd> Clear</span>
      {:else if category}
        <span><kbd>0</kbd> Finish</span><span><kbd>Backspace</kbd> Back</span>
        {#if results.length}<span><kbd>Shift+1–6</kbd> Toggle</span>{/if}
      {:else}
        <span><kbd>→</kbd> Skip</span>
        {#if suggested}<span><kbd>Enter</kbd> Accept suggestion</span>{/if}
      {/if}
      {#if canUndo && !searching && !inSearch}<span><kbd>{modifier}+Z</kbd> Undo</span>{/if}
    </div>
  {/snippet}
  {#if searching}{@render hints()}{/if}
  {#if searching}<p class="muted" role="status">
      {results.length ? results.length + ' matching ' + noun : 'No matching ' + noun + '.'}
    </p>
  {:else if category && !available.length}<p>
      No more labels available. Finish to save the category.
    </p>{/if}
  <div
    class="choices"
    id="focus-results"
    role={searching ? 'listbox' : undefined}
    aria-label={searching ? 'Matching ' + noun : undefined}
  >
    {#each results as item, i (item.id)}
      <div class="slot">
        <button
          class="button result"
          id={'focus-choice-' + i}
          disabled={busy}
          data-highlighted={searching && i === index}
          tabindex={searching ? -1 : undefined}
          role={searching ? 'option' : undefined}
          aria-selected={searching ? i === index : undefined}
          onclick={() => choose(item.id)}
        >
          {#if !searching}<kbd aria-hidden="true">{i + 1}</kbd>{/if}
          {#if category}<LabelChip {item} />{:else}<CategoryIcon name={item.name} />{item.name}{/if}
        </button>
        {#if category && !searching}
          <button
            class="button quiet toggle"
            aria-label={'Toggle ' + item.name + ' without saving'}
            aria-pressed={ids.includes(item.id)}
            disabled={busy}
            onclick={() => toggle(item.id)}
          >
            {ids.includes(item.id) ? '✓' : '+'}
          </button>
        {/if}
      </div>
    {/each}
  </div>
  {#if !searching}{@render hints()}{/if}
  {#if category && searching && results[index]}
    {@const item = results[index]}
    <button
      class="button quiet"
      disabled={busy}
      aria-pressed={ids.includes(item.id)}
      onclick={() => toggle(item.id)}
    >
      {ids.includes(item.id) ? 'Unstage' : 'Stage'}
      {item.name} without saving
    </button>
  {/if}
  {#if !twoStep}
    <LabelChoices
      bind:this={labelChoices}
      items={available}
      pending={ids[0] ?? ''}
      disabled={busy}
      stage={(id) => {
        pending = id && !ids.includes(id) ? [id] : [];
        clear();
        focus();
      }}
      restoreFocus={focus}
    />
  {/if}
  {#if additions.length}<div class="pending" aria-live="polite">
      Pending
      {#each additions as item (item.id)}<LabelChip
          {item}
          disabled={busy}
          onremove={() => toggle(item.id)}
        />{/each}
    </div>{/if}
{/if}
<div class="line">
  {#if categories.length}<Favourites {categories} {pins} {busy} change={pin} restoreFocus={focus} />
  {:else}<a href={resolve('/organize')}>Add categories to start</a>{/if}
  <button class="button quiet" disabled={busy} data-edit-entry={entry.id} onclick={edit}>
    Edit entry <kbd aria-hidden="true">Shift+Enter</kbd>
  </button>
</div>
{#if !category && !searching && categories.length}
  <Advice {entry} {categories} disabled={busy} accept={(id) => choose(id, true)} />
  {#if similarCount}<button class="button" disabled={busy || !!ids.length} onclick={review}>
      Review {similarCount} similar entries
    </button>{/if}
{/if}
<dialog bind:this={help} aria-label="Focus shortcuts" onclose={focus}>
  <div class="line shortcut-heading">
    <h3>Focus shortcuts</h3>
    <button class="button" onclick={() => help.close()}>Close</button>
  </div>
  <dl class="shortcut-list">
    <div>
      <dt><kbd>1–6</kbd></dt>
      <dd>Choose a numbered option</dd>
    </div>
    <div>
      <dt>Type a name</dt>
      <dd>Search categories or labels</dd>
    </div>
    <div>
      <dt><kbd>↑</kbd> <kbd>↓</kbd></dt>
      <dd>Move between matches</dd>
    </div>
    <div>
      <dt><kbd>Enter</kbd></dt>
      <dd>Choose a match or accept a suggestion</dd>
    </div>
    <div>
      <dt><kbd>Esc</kbd></dt>
      <dd>Clear search or close help</dd>
    </div>
    <div>
      <dt><kbd>→</kbd></dt>
      <dd>Skip the entry in category selection</dd>
    </div>
    <div>
      <dt><kbd>Tab</kbd> then <kbd>Enter</kbd></dt>
      <dd>Activate Skip from the receipt, or Review skipped from the end of the pass</dd>
    </div>
    <div>
      <dt><kbd>@</kbd></dt>
      <dd>Find a label first in Category only</dd>
    </div>
    <div>
      <dt><kbd>Shift</kbd> + <kbd>1–6</kbd></dt>
      <dd>Toggle an extra label without saving</dd>
    </div>
    <div>
      <dt><kbd>0</kbd></dt>
      <dd>Save the category and staged labels</dd>
    </div>
    <div>
      <dt><kbd>Backspace</kbd></dt>
      <dd>Return from labels to categories</dd>
    </div>
    <div>
      <dt><kbd>Shift</kbd> + <kbd>Enter</kbd></dt>
      <dd>Edit the entry</dd>
    </div>
    <div>
      <dt><kbd>{modifier}</kbd> + <kbd>Enter</kbd></dt>
      <dd>Save in the transaction editor</dd>
    </div>
    <div>
      <dt><kbd>{modifier}</kbd> + <kbd>Z</kbd></dt>
      <dd>Undo the last assignment outside a text field</dd>
    </div>
    <div>
      <dt><kbd>?</kbd></dt>
      <dd>Open shortcut help</dd>
    </div>
  </dl>
</dialog>

<style>
  .line,
  .keyboard-hint,
  .pending {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
    margin-block: 0.5rem;
  }
  .line {
    justify-content: space-between;
  }
  input {
    flex: 1;
    min-width: 7rem;
  }
  .keyboard-hint {
    min-height: 1.75rem;
    font-size: 0.875rem;
    gap: 0.75rem;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 0.55rem;
    margin-bottom: 0.65rem;
  }
  .slot {
    display: flex;
    min-width: 0;
  }
  .result {
    flex: 1;
    min-width: 0;
    min-height: 3.25rem;
    justify-content: start;
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
    gap: 0.4rem;
  }
  .result[data-highlighted='true'] {
    border-color: var(--accent);
    background: var(--soft);
  }
  .toggle {
    min-width: 44px;
    padding: 0.3rem;
  }
  .toggle[aria-pressed='true'] {
    color: var(--accent);
    background: var(--soft);
  }
  dialog {
    width: min(47rem, 94vw);
    color: var(--ink);
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 1rem;
  }
  .shortcut-heading,
  .shortcut-heading h3 {
    margin: 0;
  }
  .shortcut-list {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 19rem), 1fr));
    gap: 0 1.25rem;
  }
  .shortcut-list div {
    display: grid;
    grid-template-columns: 7.5rem 1fr;
    align-items: baseline;
    gap: 0.5rem;
    padding-block: 0.5rem;
    border-top: 1px solid var(--line);
  }
  .shortcut-list dd {
    margin: 0;
  }
  .shortcuts {
    gap: 0.4rem;
  }
  .help-icon {
    display: inline-grid;
    place-items: center;
    width: 1.4rem;
    height: 1.4rem;
    border: 1px solid var(--line);
    border-radius: 50%;
    background: var(--soft);
    color: var(--ink);
    font-weight: 700;
    line-height: 1;
  }
  @media (max-width: 500px) {
    .shortcut-label {
      display: none;
    }
    .shortcuts {
      min-width: 44px;
      padding: 0;
    }
    .view-switch button {
      padding-inline: 0.6rem;
    }
    .keyboard-hint {
      gap: 0.4rem;
    }
    .result {
      padding: 0.35rem;
      font-size: 0.94rem;
    }
    .choices:has(.toggle) {
      grid-template-columns: 1fr;
    }
  }
  @media (min-width: 700px) {
    .choices:not(:has(.toggle)) {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
