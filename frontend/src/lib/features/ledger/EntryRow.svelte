<script lang="ts">
  import ClassificationEditor from '#lib/features/classification/ClassificationEditor.svelte';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import SelectionHighlight from '#lib/components/selection/SelectionHighlight.svelte';
  import RoundSelection from '#lib/components/selection/RoundSelection.svelte';
  import { rowSelection } from '#lib/components/selection/row-selection.ts';
  import { api, type Transaction } from '#lib/api.ts';
  import { money, dateLabel } from '#lib/money.ts';
  let {
    entry,
    catalog,
    oncatalogchanged,
    selected,
    disabled,
    onselect,
    onchanged,
    onedit,
  }: {
    entry: Transaction;
    onedit: (entry: Transaction) => void;
    catalog: ClassificationCatalog;
    oncatalogchanged: () => Promise<void>;
    selected: boolean;
    disabled: boolean;
    onselect: (checked: boolean) => void;
    onchanged: (notice: string) => Promise<void>;
  } = $props();
  let classificationBusy = $state(false);
  const method = $derived(
    entry.origin === 'csv' ? 'CSV' : entry.origin === 'manual' ? 'Manual' : 'Origin unknown',
  );

  async function classify(change: ClassificationChange) {
    await api('/transactions/classify', 'POST', { ids: [entry.id], ...change }, [entry]);
    await onchanged('Classification updated.');
  }
</script>

<li
  class="entry-row"
  class:selected
  class:selection-disabled={disabled || classificationBusy}
  use:rowSelection={{ selected, disabled: disabled || classificationBusy, onselect }}
>
  <SelectionHighlight {selected} />
  <RoundSelection
    label={`Select ${entry.description}`}
    {selected}
    disabled={disabled || classificationBusy}
    {onselect}
  />
  <div class="entry-content">
    <strong class="description">{entry.description}</strong>
    <div class="metadata">
      {dateLabel(entry.date)} · {entry.purchase_id
        ? 'Refund · '
        : entry.is_transfer
          ? 'Internal transfer · '
          : ''}
      {entry.source_name ?? 'No source'} · {method}{entry.origin !== 'csv' && entry.csv_linked
        ? ' · CSV matched'
        : ''}
    </div>
  </div>
  <div class="entry-value" class:wide={money(entry.amount_cents, true).length > 13}>
    <button
      type="button"
      class="edit-entry"
      id={`entry-${entry.id}-edit`}
      aria-label={`Edit transaction: ${entry.description}`}
      title="Edit transaction"
      disabled={disabled || classificationBusy}
      onclick={() => onedit(entry)}
    >
      <svg
        viewBox="0 0 24 24"
        width="17"
        height="17"
        fill="none"
        stroke="currentColor"
        stroke-width="1.7"
        stroke-linecap="round"
        stroke-linejoin="round"
        aria-hidden="true"
      >
        <path d="m15 6 3 3M5 19l4-1 10-10a2.1 2.1 0 0 0-3-3L6 15Z" />
      </svg>
    </button>
    <strong
      class="amount"
      class:income={!entry.purchase_id && !entry.is_transfer && BigInt(entry.amount_cents) > 0n}
    >
      {money(entry.amount_cents, true)}
    </strong>
  </div>
  <div class="entry-classification">
    <ClassificationEditor
      categoryLocked={!!entry.purchase_id}
      compactUncategorized
      {catalog}
      category={entry.category}
      labels={entry.labels}
      name={entry.description}
      idPrefix={`entry-${entry.id}`}
      {disabled}
      onchange={classify}
      {oncatalogchanged}
      onbusy={(value) => (classificationBusy = value)}
    />
  </div>
</li>

<style>
  .entry-classification,
  .entry-classification :global(.classification-editor) {
    display: contents;
  }
  .entry-classification :global(.classification-line) {
    grid-column: 2 / -1;
    grid-row: 2;
    position: relative;
    z-index: 1;
  }
  .entry-classification :global(.classification-picker),
  .entry-classification :global(.classification-editor > .error) {
    grid-column: 2 / -1;
    min-width: 0;
    position: relative;
    z-index: 1;
  }

  .entry-row {
    display: grid;
    position: relative;
    isolation: isolate;
    grid-template-columns: 44px minmax(0, 1fr) auto;
    gap: 0.5rem;
    padding: 0.5rem 0.75rem 0.5rem 0.25rem;
    border-radius: 0.65rem;
    cursor: pointer;
    background: var(--paper);
  }
  .entry-row.selection-disabled {
    cursor: default;
  }
  .entry-row > :global(:not(.selection-highlight)) {
    position: relative;
    z-index: 1;
  }
  .entry-content,
  .amount {
    min-width: 0;
    overflow-wrap: anywhere;
    align-self: center;
  }
  .description {
    font-weight: 500;
  }
  .metadata {
    color: var(--muted);
    font-size: 0.875rem;
  }
  .entry-value {
    grid-column: 3;
    grid-row: 1;
    display: grid;
    grid-template-columns: 44px 8.5rem;
    column-gap: 0.375rem;
    align-items: center;
    align-self: center;
    min-width: 0;
  }
  .entry-value.wide {
    grid-template-columns: 44px minmax(0, max-content);
  }
  .amount {
    font-variant-numeric: tabular-nums;
    text-align: end;
    font-weight: 500;
  }
  .income {
    color: var(--status-ink);
  }
  .edit-entry {
    display: grid;
    place-items: center;
    width: 44px;
    height: 44px;
    color: var(--muted);
    border: 1px solid transparent;
    border-radius: 0.55rem;
    background: transparent;
  }
  .edit-entry:hover:not(:disabled),
  .edit-entry:focus-visible {
    color: var(--ink);
    background: var(--soft);
    border-color: var(--line);
  }
  @media (min-width: 900px) {
    .entry-row {
      grid-template-columns: 44px minmax(160px, 1fr) minmax(180px, 35%) auto;
    }
    .entry-classification :global(.classification-line) {
      grid-column: 3;
      grid-row: 1;
      align-self: center;
    }
    .entry-value {
      grid-column: 4;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    :global(.entries-list:not(.show-selection))
      .entry-row:not(:hover):not(:focus-within)
      :global(.selection-control) {
      opacity: 0;
    }
  }
  @media (max-width: 540px) {
    .entry-row {
      grid-template-columns: 44px minmax(0, 1fr) minmax(0, auto);
      gap: 0.25rem;
      padding: 0.4rem;
    }
    .entry-row > .entry-value {
      display: contents;
    }
    .entry-value .amount {
      grid-column: 3;
      grid-row: 1;
      max-width: 8rem;
    }
    .entry-value.wide .amount {
      grid-column: 2/-1;
      grid-row: 3;
      max-width: 100%;
    }
    .entry-value .edit-entry {
      grid-column: 1;
      grid-row: 2;
    }
    .entry-content {
      grid-column: 2;
      grid-row: 1;
    }
    .entry-row:has(.wide) .entry-content {
      grid-column: 2/-1;
    }
  }
</style>
