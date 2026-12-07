<script lang="ts">
  import { tick } from 'svelte';
  import { api, type Transaction } from '#lib/api.ts';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import { escapeToCancel } from './escape.ts';
  import EntryRow from './EntryRow.svelte';
  let {
    entries,
    onedit,
    catalog,
    refresh,
    oncatalogchanged,
    scope,
    always,
    onchanged,
    oncreaterule,
  }: {
    entries: Transaction[];
    oncreaterule: (entry: Transaction) => void;
    onedit: (entry: Transaction) => void;
    catalog: ClassificationCatalog;
    refresh: number;
    oncatalogchanged: () => Promise<void>;
    scope: string;
    always: boolean;
    onchanged: (notice: string, focusId?: string) => Promise<void>;
  } = $props();
  let selected = $state<string[]>([]);
  let busy = $state(false);
  let error = $state('');
  let bin = $state<HTMLButtonElement>();
  let deleteDialog: HTMLDialogElement;
  let keepEntries: HTMLButtonElement;
  let deleteError = $state('');
  let deleteErrorMessage = $state<HTMLParagraphElement>();
  const deleteLabel = $derived(
    `Delete ${selected.length} ${selected.length === 1 ? 'entry' : 'entries'}`,
  );
  const classificationActions = [
    { id: 'set_category', label: 'Set category' },
    { id: 'add_labels', label: 'Add labels' },
    { id: 'remove_labels', label: 'Remove labels' },
  ] as const;
  type BulkAction = (typeof classificationActions)[number]['id'];

  let bulkAction = $state<BulkAction>('set_category');
  let bulkCategory = $state<string | null>(null);
  let bulkLabels = $state<string[]>([]);
  let actionsOpen = $state(false);
  let actionsMenu = $state<HTMLDetailsElement>();
  let actionsTrigger = $state<HTMLElement>();
  let classificationDialog: HTMLDialogElement;
  let classificationTitle: HTMLHeadingElement;
  let classificationErrorMessage = $state<HTMLParagraphElement>();
  const ruleEntry = $derived(
    selected.length === 1 ? entries.find((entry) => entry.id === selected[0]) : undefined,
  );
  const removableLabels = $derived(
    new Set(
      entries
        .filter((entry) => selected.includes(entry.id))
        .flatMap((entry) => entry.labels.map((label) => label.id)),
    ),
  );
  const labelOptions = $derived(
    catalog.labels.filter((item) =>
      bulkAction === 'remove_labels' ? removableLabels.has(item.id) : !item.archived,
    ),
  );
  const classificationLabel = $derived(
    classificationActions.find((action) => action.id === bulkAction)?.label,
  );
  const hasClassification = $derived(
    bulkAction === 'set_category' ? bulkCategory !== null : bulkLabels.length > 0,
  );

  $effect(() => {
    void refresh;
    deleteDialog?.close();
    classificationDialog?.close();
    selected = [];
    actionsOpen = false;
  });

  function closeActions(restoreFocus = false) {
    actionsOpen = false;
    if (restoreFocus) actionsTrigger?.focus();
  }

  async function openClassification(action: BulkAction) {
    closeActions(true);
    bulkAction = action;
    bulkCategory = null;
    bulkLabels = [];
    error = '';
    await tick();
    classificationDialog.showModal();
    classificationTitle.focus();
  }

  function cancelClassification() {
    classificationDialog.close();
    actionsTrigger?.focus();
  }

  function startRule() {
    if (!ruleEntry) return;
    closeActions(true);
    oncreaterule(ruleEntry);
  }

  async function classify(event: SubmitEvent) {
    event.preventDefault();
    if (!selected.length || !hasClassification || busy) return;
    const change: ClassificationChange =
      bulkAction === 'set_category'
        ? { action: 'set_category', category_id: bulkCategory || null }
        : { action: bulkAction, label_ids: bulkLabels };
    busy = true;
    error = '';
    try {
      await api('/transactions/classify', 'POST', { ids: selected, ...change });
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not update selected entries.';
      busy = false;
      await tick();
      classificationErrorMessage?.focus();
      return;
    }
    classificationDialog.close();
    selected = [];
    try {
      await onchanged('Selected entries updated.', 'select-displayed-entries');
    } finally {
      busy = false;
    }
  }

  function select(id: string, checked: boolean) {
    closeActions();
    selected = checked
      ? [...new Set([...selected, id])].slice(0, 100)
      : selected.filter((item) => item !== id);
  }
  function openDelete() {
    closeActions();
    deleteError = '';
    deleteDialog.showModal();
    keepEntries.focus();
  }
  function cancelDelete() {
    deleteDialog.close();
    bin?.focus();
  }
  async function remove() {
    if (!deleteDialog.open || !selected.length || busy) return;
    busy = true;
    deleteError = '';
    const count = selected.length;
    try {
      await api('/transactions/bulk-delete', 'POST', { ids: selected });
    } catch (cause) {
      deleteError = cause instanceof Error ? cause.message : 'Could not delete the selection.';
      busy = false;
      await tick();
      deleteErrorMessage?.focus();
      return;
    }
    deleteDialog.close();
    selected = [];
    try {
      await onchanged(
        `${count} ${count === 1 ? 'entry' : 'entries'} deleted.`,
        'select-displayed-entries',
      );
    } finally {
      busy = false;
    }
  }
</script>

<svelte:window
  onpointerdown={(event) => {
    if (actionsOpen && event.target instanceof Node && !actionsMenu?.contains(event.target))
      closeActions();
  }}
/>

<div class="entries-list" class:show-selection={always || selected.length > 0}>
  <div class="selection-line">
    <label class="select-all">
      <input
        type="checkbox"
        aria-label="Select displayed entries"
        id="select-displayed-entries"
        disabled={busy}
        checked={entries.length > 0 &&
          entries.slice(0, 100).every((entry) => selected.includes(entry.id))}
        indeterminate={selected.length > 0 &&
          !entries.slice(0, 100).every((entry) => selected.includes(entry.id))}
        onchange={(event) => {
          closeActions();
          selected = event.currentTarget.checked
            ? entries.slice(0, 100).map((entry) => entry.id)
            : [];
        }}
      />
      {entries.length > 100 ? `Select first 100 for ${scope}` : 'Select displayed entries'}
    </label>
    {#if selected.length}
      <section class="bulk" aria-label="Selected entries">
        <div class="bulk-heading">
          <span role="status">{selected.length} selected</span><button
            type="button"
            class="button quiet clear-selection"
            aria-label="Clear selection"
            disabled={busy}
            onclick={() => {
              selected = [];
              closeActions();
            }}
          >
            Clear
          </button>
        </div>
        <details
          class="selection-actions"
          bind:this={actionsMenu}
          bind:open={actionsOpen}
          use:escapeToCancel={() => closeActions(true)}
          onfocusout={(event) => {
            if (
              actionsOpen &&
              event.relatedTarget instanceof Node &&
              !actionsMenu?.contains(event.relatedTarget)
            )
              closeActions();
          }}
        >
          <summary class="button actions-trigger" bind:this={actionsTrigger}>
            Actions <span aria-hidden="true">⌄</span>
          </summary>
          <div class="actions-options">
            {#each classificationActions as action (action.id)}
              <button
                type="button"
                class="button quiet"
                disabled={busy ||
                  (action.id === 'add_labels' && !catalog.labels.some((item) => !item.archived)) ||
                  (action.id === 'remove_labels' && !removableLabels.size)}
                onclick={() => openClassification(action.id)}
              >
                {action.label}
              </button>
            {/each}
            {#if ruleEntry}
              <button type="button" class="button quiet" disabled={busy} onclick={startRule}>
                Create rule from this entry…
              </button>
            {/if}
          </div>
        </details>
        <button
          bind:this={bin}
          type="button"
          class="button bin"
          aria-label="Delete selected entries"
          aria-haspopup="dialog"
          aria-controls="delete-confirmation"
          disabled={busy}
          onclick={openDelete}
        >
          <svg
            viewBox="0 0 24 24"
            width="20"
            height="20"
            fill="none"
            stroke="currentColor"
            stroke-width="1.7"
            aria-hidden="true"
          >
            <path d="M3 6h18M9 6V3h6v3M5 6l1 15h12l1-15M10 10v7M14 10v7" />
          </svg>
        </button>
      </section>
    {/if}
  </div>
  <ul aria-label="Recorded entries">
    {#each entries as entry (entry.id)}<EntryRow
        {entry}
        {onedit}
        {catalog}
        {oncatalogchanged}
        selected={selected.includes(entry.id)}
        disabled={busy || (selected.length >= 100 && !selected.includes(entry.id))}
        onselect={(checked) => select(entry.id, checked)}
        {onchanged}
      />{/each}
  </ul>
</div>

<dialog
  bind:this={deleteDialog}
  id="delete-confirmation"
  class="bulk-dialog"
  aria-labelledby="delete-title"
  aria-describedby="delete-description"
  oncancel={(event) => {
    event.preventDefault();
    if (!busy) cancelDelete();
  }}
>
  <h2 id="delete-title">{deleteLabel}?</h2>
  <p id="delete-description">
    Only the selected entries on {scope} will be deleted. Imported entries can be imported again from
    their CSV.
  </p>
  {#if deleteError}
    <p class="error" role="alert" tabindex="-1" bind:this={deleteErrorMessage}>{deleteError}</p>
  {/if}
  <div class="confirmation">
    <button
      type="button"
      class="button"
      bind:this={keepEntries}
      disabled={busy}
      onclick={cancelDelete}
    >
      Cancel
    </button>
    <button type="button" class="button destructive" disabled={busy} onclick={remove}>
      {busy ? 'Deleting…' : deleteLabel}
    </button>
  </div>
</dialog>

<dialog
  bind:this={classificationDialog}
  class="bulk-dialog"
  aria-labelledby="bulk-classification-title"
  aria-describedby="bulk-classification-scope"
  oncancel={(event) => {
    event.preventDefault();
    if (!busy) cancelClassification();
  }}
>
  <form onsubmit={classify}>
    <div>
      <h2 id="bulk-classification-title" tabindex="-1" bind:this={classificationTitle}>
        {classificationLabel}
      </h2>
      <p id="bulk-classification-scope">
        Applies to {selected.length} selected {selected.length === 1 ? 'entry' : 'entries'} on {scope}.
      </p>
    </div>
    {#if bulkAction === 'set_category'}
      <label class="bulk-category">
        Category
        <select bind:value={bulkCategory} disabled={busy}>
          <option value={null} disabled>Choose a category</option>
          <option value="">Uncategorized</option>
          {#each catalog.categories.filter((item) => !item.archived) as item (item.id)}
            <option value={item.id}>{item.name}</option>
          {/each}
        </select>
      </label>
    {:else}
      <fieldset class="bulk-labels">
        <legend>Labels</legend>
        {#each labelOptions as item (item.id)}
          <label>
            <input type="checkbox" value={item.id} bind:group={bulkLabels} disabled={busy} />
            <span>{item.name}{item.archived ? ' · Archived' : ''}</span>
          </label>
        {/each}
      </fieldset>
    {/if}
    {#if error}
      <p class="error" role="alert" tabindex="-1" bind:this={classificationErrorMessage}>{error}</p>
    {/if}
    <div class="confirmation">
      <button type="button" class="button" disabled={busy} onclick={cancelClassification}>
        Cancel
      </button>
      <button class="button primary" disabled={busy || !hasClassification}>
        {busy
          ? 'Applying…'
          : `Apply to ${selected.length} ${selected.length === 1 ? 'entry' : 'entries'}`}
      </button>
    </div>
  </form>
</dialog>

<style>
  .selection-line {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  .bulk-heading span {
    font-size: 0.875rem;
  }
  label {
    display: flex;
    align-items: center;
    gap: 0.75rem;
    min-height: 44px;
    flex-wrap: wrap;
  }
  input[type='checkbox'] {
    width: 19px;
    min-height: 19px;
    accent-color: var(--accent);
  }
  ul {
    display: grid;
    gap: 0.35rem;
    list-style: none;
    padding: 0;
    margin: 0;
  }
  .bulk {
    max-width: 100%;
    margin-left: auto;
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .bulk-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-bottom: 0;
  }
  .clear-selection {
    padding-inline: 0.45rem;
  }
  .selection-actions {
    position: relative;
  }
  .actions-trigger {
    display: flex;
    align-items: center;
    gap: 0.4rem;
    cursor: pointer;
    list-style: none;
  }
  .actions-trigger::-webkit-details-marker {
    display: none;
  }
  .actions-options {
    position: absolute;
    z-index: 3;
    inset-block-start: calc(100% + 0.25rem);
    inset-inline-end: 0;
    display: grid;
    min-width: max-content;
    padding: 0.3rem;
    border: 1px solid var(--line);
    border-radius: 0.65rem;
    background: var(--paper);
    box-shadow: 0 0.5rem 1rem #2e211a33;
  }
  .actions-options .button {
    text-align: start;
  }
  .bulk-category {
    display: grid;
  }
  .bulk-labels {
    border: 0;
    margin: 0;
    padding: 0;
  }
  .bulk-labels label {
    flex-wrap: nowrap;
    overflow-wrap: anywhere;
  }
  .bulk-labels input {
    flex-shrink: 0;
  }
  form .confirmation {
    margin-top: 0;
  }
  .bin {
    width: 44px;
    padding: 0.6rem;
  }
  .confirmation {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    justify-content: flex-end;
    margin-top: 1rem;
  }
  .bulk-dialog h2 {
    margin: 0 0 0.4rem;
  }
  .bulk-dialog::backdrop {
    backdrop-filter: none;
  }
  @media (max-width: 620px) {
    .bulk-dialog {
      position: fixed;
      inset: auto 0 0;
      margin: 0;
      width: 100%;
      max-width: none;
      border-radius: 1rem 1rem 0 0;
      padding-bottom: max(1.3rem, env(safe-area-inset-bottom));
    }
    .bulk {
      flex-basis: 100%;
      justify-content: flex-end;
    }
  }
</style>
