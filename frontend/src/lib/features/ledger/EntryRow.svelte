<script lang="ts">
  import ClassificationEditor from '#lib/features/classification/ClassificationEditor.svelte';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import { escapeToCancel } from './escape.ts';
  import SelectionHighlight from '#lib/components/selection/SelectionHighlight.svelte';
  import RoundSelection from '#lib/components/selection/RoundSelection.svelte';
  import { rowSelection } from '#lib/components/selection/row-selection.ts';
  import { tick } from 'svelte';
  import { api, type Transaction, type Source } from '#lib/api.ts';
  import { money, amountInput, dateLabel } from '#lib/money.ts';
  let {
    entry,
    sources,
    catalog,
    oncatalogchanged,
    selected,
    disabled,
    onselect,
    onchanged,
    oncreaterule,
  }: {
    entry: Transaction;
    oncreaterule: (entry: Transaction) => void;
    sources: Source[];
    catalog: ClassificationCatalog;
    oncatalogchanged: () => Promise<void>;
    selected: boolean;
    disabled: boolean;
    onselect: (checked: boolean) => void;
    onchanged: (notice: string, focusId?: string) => Promise<void>;
  } = $props();
  type Field = 'description' | 'amount' | 'date' | 'source';
  let field = $state<Field | null>(null);
  let value = $state('');
  let kind = $state('expense');
  let busy = $state(false);
  let classificationBusy = $state(false);
  let classificationEdited = $state(false);
  let error = $state('');
  let input = $state<HTMLInputElement | HTMLSelectElement>();
  let trigger: HTMLButtonElement | null = null;
  const method = $derived(
    entry.origin === 'csv' ? 'CSV' : entry.origin === 'manual' ? 'Manual' : 'Origin unknown',
  );

  async function classify(change: ClassificationChange) {
    await api('/transactions/classify', 'POST', { ids: [entry.id], ...change });
    classificationEdited = true;
    await onchanged('Classification updated.');
  }
  async function start(next: Field, event: MouseEvent) {
    trigger = event.currentTarget as HTMLButtonElement;
    field = next;
    error = '';
    kind = BigInt(entry.amount_cents) > 0n ? 'income' : 'expense';
    value =
      next === 'description'
        ? entry.description
        : next === 'amount'
          ? amountInput(entry.amount_cents)
          : next === 'date'
            ? entry.date
            : (entry.source_id ?? '');
    await tick();
    input?.focus();
  }
  async function cancel() {
    field = null;
    error = '';
    await tick();
    trigger?.focus();
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    const savedField = field;
    try {
      await api(`/transactions/${entry.id}`, 'PATCH', {
        field,
        value: field === 'source' ? value || null : value,
        ...(field === 'amount' ? { kind } : {}),
      });
      field = null;
      await onchanged('Transaction updated.', `entry-${entry.id}-${savedField}`);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not update this entry.';
    } finally {
      busy = false;
    }
  }
</script>

{#snippet fieldEditor()}
  <form
    class="inline-form"
    class:amount-form={field === 'amount'}
    onsubmit={save}
    use:escapeToCancel={() => {
      if (!busy) cancel();
    }}
  >
    {#if field === 'source'}<label>
        <span class="sr-only">Source</span><select bind:this={input} bind:value disabled={busy}>
          <option value="">No source</option>{#each sources as source (source.id)}<option
              value={source.id}
            >
              {source.name}
            </option>{/each}
        </select>
      </label>
    {:else}<label>
        <span class:sr-only={field !== 'amount'}>
          {field === 'description' ? 'Description' : field === 'amount' ? 'Amount' : 'Date'}
        </span><input
          bind:this={input}
          bind:value
          type={field === 'date' ? 'date' : 'text'}
          inputmode={field === 'amount' ? 'decimal' : undefined}
          maxlength={field === 'description' ? 200 : 30}
          required
          disabled={busy}
        />
      </label>{/if}
    {#if field === 'amount'}<label>
        Kind<select bind:value={kind} disabled={busy}>
          <option value="expense">Expense</option><option value="income">Income</option>
        </select>
      </label>{/if}
    <div class="inline-actions">
      <button class="button primary" disabled={busy}>Save</button><button
        type="button"
        class="button"
        disabled={busy}
        onclick={cancel}
      >
        Cancel
      </button>
    </div>
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </form>
{/snippet}

<li
  class="entry-row"
  class:selected
  class:editing={field !== null}
  class:selection-disabled={disabled || busy || classificationBusy}
  use:rowSelection={{ selected, disabled: disabled || busy || classificationBusy, onselect }}
>
  <SelectionHighlight {selected} />
  <RoundSelection
    label={`Select ${entry.description}`}
    {selected}
    disabled={disabled || busy || classificationBusy}
    {onselect}
  />
  <div class="entry-content" class:editing-slot={field !== null && field !== 'amount'}>
    <div class="description-slot">
      <button
        type="button"
        class="field description"
        class:editing-trigger={field === 'description'}
        disabled={busy || disabled}
        id={`entry-${entry.id}-description`}
        aria-label={`Change description: ${entry.description}`}
        onclick={(event) => start('description', event)}
      >
        {entry.description}
      </button>
      {#if field === 'description'}{@render fieldEditor()}{/if}
    </div>
    <div class="metadata">
      <button
        type="button"
        class="field"
        disabled={busy || disabled}
        class:editing-trigger={field === 'date'}
        id={`entry-${entry.id}-date`}
        aria-label={`Change date: ${entry.description}`}
        onclick={(event) => start('date', event)}
      >
        {dateLabel(entry.date)}
      </button><span>·</span><button
        type="button"
        class="field"
        disabled={busy || disabled}
        class:editing-trigger={field === 'source'}
        id={`entry-${entry.id}-source`}
        aria-label={`Change source: ${entry.description}`}
        onclick={(event) => start('source', event)}
      >
        {entry.source_name ?? 'No source'}
      </button><span>
        · {method}{entry.origin !== 'csv' && entry.csv_linked ? ' · CSV matched' : ''}
      </span>
      {#if field === 'date' || field === 'source'}{@render fieldEditor()}{/if}
    </div>
  </div>
  <div class="amount-slot" class:editing-slot={field === 'amount'}>
    <button
      type="button"
      class="field amount"
      class:editing-trigger={field === 'amount'}
      class:income={BigInt(entry.amount_cents) > 0n}
      disabled={busy || disabled}
      id={`entry-${entry.id}-amount`}
      aria-label={`Change amount: ${entry.description}`}
      onclick={(event) => start('amount', event)}
    >
      {money(entry.amount_cents, true)}
    </button>
    {#if field === 'amount'}{@render fieldEditor()}{/if}
  </div>
  <div class="entry-classification">
    <ClassificationEditor
      compactUncategorized
      {catalog}
      category={entry.category}
      labels={entry.labels}
      name={entry.description}
      idPrefix={`entry-${entry.id}`}
      disabled={busy || disabled}
      onchange={classify}
      {oncatalogchanged}
      onbusy={(value) => (classificationBusy = value)}
    />
  </div>
  {#if classificationEdited}<div class="rule-from-entry">
      <button
        class="button quiet"
        disabled={busy || classificationBusy}
        onclick={() => oncreaterule(entry)}
      >
        Create rule from this entry…
      </button>
    </div>{/if}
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
  .field {
    font: inherit;
    color: inherit;
    border: 0;
    border-radius: 0.3rem;
    padding: 0;
    background: transparent;
    text-align: left;
    min-height: 24px;
    overflow-wrap: anywhere;
  }
  .field:hover:not(:disabled),
  .field:focus-visible {
    background: var(--soft);
    text-decoration: underline dotted;
    text-underline-offset: 0.3rem;
  }
  .description {
    font-weight: 500;
  }
  .metadata {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.3rem;
    color: var(--muted);
    font-size: 0.875rem;
  }
  .amount {
    white-space: normal;
    overflow-wrap: anywhere;
    font-variant-numeric: tabular-nums;
    align-self: start;
  }
  .income {
    color: var(--status-ink);
  }
  .entry-row.editing {
    z-index: 2;
  }
  .entry-row > .editing-slot {
    z-index: 2;
  }
  .description-slot,
  .metadata,
  .amount-slot {
    position: relative;
    min-width: 0;
  }
  .amount-slot {
    align-self: start;
  }
  .field.editing-trigger {
    visibility: hidden;
  }
  .inline-form {
    position: absolute;
    z-index: 2;
    inset-block-start: -0.3rem;
    inset-inline-start: -0.3rem;
    width: min(20rem, calc(100vw - 5.5rem));
    display: grid;
    gap: 0.6rem;
    padding: 0.45rem;
    border: 1px solid var(--line);
    border-radius: 0.55rem;
    color: var(--ink);
    background: var(--paper);
    box-shadow: 0 0.35rem 1rem #2e211a33;
  }
  .amount-slot .inline-form {
    inset-inline-start: auto;
    inset-inline-end: 0;
  }
  .inline-form label {
    min-width: 0;
  }
  .amount-form {
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
  }
  .amount-form .inline-actions,
  .amount-form .error {
    grid-column: 1 / -1;
  }
  .inline-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
  @media (min-width: 900px) {
    .entry-row {
      grid-template-columns: 44px minmax(160px, 1fr) minmax(180px, 40%) auto;
    }
    .entry-classification :global(.classification-line) {
      grid-column: 3;
      grid-row: 1;
      align-self: center;
    }
    .amount-slot {
      grid-column: 4;
      grid-row: 1;
    }
  }
  @media (hover: hover) and (pointer: fine) {
    :global(.entries-list:not(.show-selection))
      .entry-row:not(:hover):not(:focus-within)
      :global(.selection-control) {
      opacity: 0;
    }
  }
  @media (pointer: coarse) {
    .field {
      min-height: 44px;
    }
  }
  @media (max-width: 420px) {
    .entry-classification :global(.classification-line) {
      grid-row: 3;
    }
    .entry-row {
      grid-template-columns: 44px minmax(0, 1fr);
    }
    .amount-slot {
      grid-column: 2;
      grid-row: 2;
    }
  }
</style>
