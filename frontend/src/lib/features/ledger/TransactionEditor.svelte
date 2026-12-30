<script lang="ts">
  import { modifier } from '#lib/keyboard.ts';
  import { copy } from '#lib/voice.ts';
  import { symbol } from '#lib/regional.ts';
  import DateField from '#lib/components/DateField.svelte';
  import RefundPicker from './RefundPicker.svelte';
  import { beforeNavigate } from '$app/navigation';
  import { onMount, tick, untrack } from 'svelte';
  import { api, recordTransaction, ApiError, type Source, type Transaction } from '#lib/api.ts';
  import ClassificationEditor from '#lib/features/classification/ClassificationEditor.svelte';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import RuleExplanation from '#lib/features/rules/RuleExplanation.svelte';
  import type { RuleSeed, RuleSuggestions } from '#lib/features/rules/types.ts';
  import { amountInput, localDate } from '#lib/money.ts';

  let {
    entry,
    sources,
    catalog,
    refresh,
    onsourcecreated,
    oncatalogchanged,
    onunauthorized,
    refreshFailed = false,
    onrecorded,
    onclose,
  }: {
    entry?: Transaction;
    sources: Source[];
    catalog: ClassificationCatalog;
    refresh: number;
    onsourcecreated: (source: Source) => void;
    oncatalogchanged: () => Promise<void>;
    onunauthorized: () => void;
    refreshFailed?: boolean;
    onrecorded?: (seed: RuleSeed) => void;
    onclose: (saved: boolean) => void;
  } = $props();

  type Kind = 'expense' | 'income';
  type FieldChange =
    | { field: 'refund'; value: string | null }
    | { field: 'transfer'; value: boolean }
    | { field: 'description' | 'date'; value: string }
    | { field: 'amount'; value: string; kind: Kind }
    | { field: 'source'; value: string | null };

  function draftFor(entry?: Transaction) {
    const kind: Kind = entry && BigInt(entry.amount_cents) > 0n ? 'income' : 'expense';
    return {
      purchase: entry?.purchase_id ?? '',
      transfer: entry?.is_transfer ?? false,
      description: entry?.description ?? '',
      date: entry?.date ?? localDate(),
      amount: entry ? amountInput(entry.amount_cents) : '',
      kind,
      source: entry?.source_id ?? '',
      category: entry?.category?.id ?? '',
      labels: entry?.labels.map((label) => label.id) ?? [],
    };
  }

  const initial = untrack(() => draftFor(entry));
  let original = $state.raw(initial);
  let amountInputElement: HTMLInputElement;
  let recordedCount = $state(0);
  let draft = $state({ ...initial, labels: [...initial.labels] });
  let sourceOpen = $state(Boolean(initial.source));
  let dialog: HTMLDialogElement;
  let form: HTMLFormElement;
  let classification = $state<ReturnType<typeof ClassificationEditor>>();
  let refund = $state<ReturnType<typeof RefundPicker>>();
  let resumeTarget: HTMLElement | null;
  let closeButton: HTMLButtonElement;
  let keepEditing = $state<HTMLButtonElement>();
  let formError = $state<HTMLParagraphElement>();
  let confirming = $state(false);
  let submission = '';
  let uncertain = $state(false);
  let saving = $state(false);
  let error = $state('');
  let creatingSource = $state(false);
  let creatingBusy = $state(false);
  let newName = $state('');
  let createError = $state('');
  let createdNotice = $state('');
  let creatorInput = $state<HTMLInputElement>();
  let sourceTrigger: HTMLButtonElement;
  let classificationBusy = $state(false);
  let categoryManual = $state(false);
  let labelsManual = $state(false);
  let suggestions = $state<RuleSuggestions | null>(null);
  let suggestionError = $state('');
  const draftCategory = $derived(
    catalog.categories.find((item) => item.id === draft.category) ?? null,
  );
  const draftLabels = $derived(catalog.labels.filter((item) => draft.labels.includes(item.id)));
  const changes = $derived.by(() => {
    const fields: FieldChange[] = [];
    if (draft.purchase !== original.purchase)
      fields.push({ field: 'refund', value: draft.purchase || null });
    if (draft.transfer !== original.transfer)
      fields.push({ field: 'transfer', value: draft.transfer });
    if (draft.description !== original.description)
      fields.push({ field: 'description', value: draft.description });
    if (draft.date !== original.date) fields.push({ field: 'date', value: draft.date });
    if (draft.amount !== original.amount || draft.kind !== original.kind)
      fields.push({ field: 'amount', value: draft.amount, kind: draft.kind });
    if (draft.source !== original.source)
      fields.push({ field: 'source', value: draft.source || null });
    return fields;
  });
  const category = $derived(
    draft.category !== original.category ? { id: draft.category || null } : undefined,
  );
  const addedLabels = $derived(draft.labels.filter((id) => !original.labels.includes(id)));
  const removedLabels = $derived(original.labels.filter((id) => !draft.labels.includes(id)));
  const dirty = $derived(
    changes.length > 0 ||
      category !== undefined ||
      addedLabels.length > 0 ||
      removedLabels.length > 0,
  );

  $effect(() => {
    suggestions = null;
    if (entry || draft.purchase) return;
    void refresh;
    const description = draft.description.trim();
    const source = draft.source;
    suggestionError = '';
    if (!description || description.length > 200) return;
    let active = true;
    const timeout = setTimeout(() => {
      api<RuleSuggestions>('/rules/suggest', 'POST', { description, source_id: source || null })
        .then((plan) => {
          if (active) suggestions = plan;
        })
        .catch((cause) => {
          if (!active) return;
          if (cause instanceof ApiError && cause.status === 401) onunauthorized();
          else
            suggestionError =
              cause instanceof Error ? cause.message : 'Could not load rule suggestions.';
        });
    }, 250);
    return () => {
      active = false;
      clearTimeout(timeout);
    };
  });

  function acceptSuggestions() {
    if (!suggestions) return;
    if (!categoryManual && !suggestions.conflict) draft.category = suggestions.category_id ?? '';
    if (!labelsManual) draft.labels = [...new Set([...draft.labels, ...suggestions.label_ids])];
  }

  async function classify(change: ClassificationChange) {
    if (change.action === 'set_category') {
      draft.category = change.category_id ?? '';
      categoryManual = true;
    } else {
      draft.labels =
        change.action === 'add_labels'
          ? [...new Set([...draft.labels, ...change.label_ids])]
          : draft.labels.filter((id) => !change.label_ids.includes(id));
      labelsManual = true;
    }
  }

  onMount(() => {
    dialog.showModal();
    amountInputElement.focus();
    if (entry) amountInputElement.select();
  });

  beforeNavigate(({ cancel, willUnload }) => {
    if (
      saving ||
      creatingBusy ||
      classificationBusy ||
      ((dirty || newName.trim()) &&
        (willUnload || !window.confirm('Discard unsaved transaction changes?')))
    )
      cancel();
  });

  function close(saved = false) {
    dialog.close();
    onclose(saved);
  }

  async function resume() {
    confirming = false;
    await tick();
    (resumeTarget?.isConnected ? resumeTarget : closeButton)?.focus();
  }

  async function requestClose() {
    if (saving || creatingBusy || classificationBusy) return;
    if (creatingSource) await closeCreator();
    else if (confirming) await resume();
    else if (!dirty) close();
    else {
      resumeTarget = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      confirming = true;
      await tick();
      keepEditing?.focus();
    }
  }

  async function openCreator() {
    sourceOpen = true;
    creatingSource = true;
    await tick();
    creatorInput?.focus();
  }

  async function closeCreator() {
    creatingSource = false;
    newName = '';
    createError = '';
    await tick();
    sourceTrigger.focus();
  }

  async function createSource() {
    const name = newName.trim();
    if (!creatingSource || !name || creatingBusy) return;
    creatingBusy = true;
    createError = '';
    createdNotice = '';
    try {
      const { id } = await api<{ id: string }>('/sources', 'POST', { name });
      onsourcecreated({ id, name, latest_transaction_date: null });
      draft.source = id;
    } catch (cause) {
      createError = cause instanceof Error ? cause.message : 'Could not create the source.';
    } finally {
      creatingBusy = false;
    }
    if (!createError) {
      createdNotice = `${name} created and selected.`;
      await closeCreator();
    } else {
      await tick();
      creatorInput?.focus();
    }
  }

  function editorShortcut(event: KeyboardEvent) {
    if (
      event.defaultPrevented ||
      event.isComposing ||
      event.keyCode === 229 ||
      event.getModifierState('AltGraph')
    )
      return;
    if (
      event.key !== 'Enter' ||
      !(event.ctrlKey || event.metaKey) ||
      event.altKey ||
      event.shiftKey
    )
      return;
    // Capture before an inner search or button can create or select an item.
    event.preventDefault();
    event.stopPropagation();
    if (!event.repeat && !confirming && !saving && !creatingSource && !classificationBusy)
      form.requestSubmit();
  }

  function submissionKey() {
    if (crypto.randomUUID) return crypto.randomUUID();
    // Older browsers may expose secure random bytes without the UUID convenience API.
    const bytes = crypto.getRandomValues(new Uint8Array(16));
    bytes[6] = (bytes[6] & 15) | 64;
    bytes[8] = (bytes[8] & 63) | 128;
    const hex = Array.from(bytes, (value) => value.toString(16).padStart(2, '0')).join('');
    return [
      hex.slice(0, 8),
      hex.slice(8, 12),
      hex.slice(12, 16),
      hex.slice(16, 20),
      hex.slice(20),
    ].join('-');
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if ((entry && !dirty) || saving || confirming || creatingSource || classificationBusy) return;
    const repeat = !entry && event.submitter?.getAttribute('value') === 'repeat';
    saving = true;
    error = '';
    const seed = {
      description: draft.description.trim(),
      category_id: draft.purchase ? null : draft.category || null,
      label_ids: [...draft.labels],
    };
    try {
      if (entry) {
        await api(
          `/transactions/${entry.id}`,
          'PATCH',
          {
            changes,
            category: draft.purchase ? undefined : category,
            add_label_ids: addedLabels,
            remove_label_ids: removedLabels,
          },
          [entry],
        );
      } else {
        submission ||= submissionKey();
        await recordTransaction(
          {
            ...seed,
            source_id: draft.source || null,
            date: draft.date,
            amount: draft.amount,
            kind: draft.kind,
            is_transfer: draft.transfer,
            purchase_id: draft.purchase || null,
          },
          submission,
        );
      }
    } catch (cause) {
      if (
        !entry &&
        (!(cause instanceof ApiError) ||
          cause.status === 0 ||
          cause.status >= 500 ||
          cause.status === 408)
      ) {
        uncertain = true;
        error =
          'Save not confirmed. Check the ledger before adding this purchase again. Retrying here uses the same submission.';
      } else {
        if (cause instanceof ApiError && cause.status === 422) uncertain = false;
        error = cause instanceof Error ? cause.message : 'Could not save this transaction.';
      }
      saving = false;
      await tick();
      formError?.focus();
      return;
    }
    submission = '';
    uncertain = false;
    if (repeat) {
      original = { ...draftFor(), date: draft.date };
      draft = { ...original, labels: [] };
      categoryManual = labelsManual = sourceOpen = false;
      createdNotice = '';
      recordedCount++;
      saving = false;
      onrecorded?.(seed);
      await tick();
      amountInputElement.focus();
      return;
    }
    close(true);
    if (!entry) onrecorded?.(seed);
  }
</script>

<dialog
  class="transaction-editor"
  bind:this={dialog}
  aria-labelledby="transaction-title"
  aria-describedby={entry ? 'editing-transaction' : undefined}
  onkeydowncapture={editorShortcut}
  oncancel={(event) => {
    event.preventDefault();
    if (
      !confirming &&
      !creatingSource &&
      (classification?.dismissPicker() || refund?.dismissPicker())
    )
      return;
    void requestClose();
  }}
>
  <form bind:this={form} onsubmit={save}>
    <div class="dialog-heading">
      <div>
        <h2 id="transaction-title">
          {entry ? 'Edit transaction' : 'Add a transaction'}
        </h2>
        {#if entry}<p id="editing-transaction" class="muted">{entry.description}</p>{/if}
      </div>
      <button
        type="button"
        class="button quiet"
        aria-label="Close transaction"
        bind:this={closeButton}
        disabled={saving || confirming || creatingSource || classificationBusy}
        onclick={requestClose}
      >
        Close
      </button>
    </div>

    <div role="status" class="receipt">
      {#if recordedCount}{recordedCount === 1
          ? 'Transaction recorded.'
          : `${recordedCount} transactions recorded.`} Ready for another.{/if}
    </div>
    {#if recordedCount && refreshFailed}<p class="error" role="alert">
        Saved, but the page could not refresh. Close and retry the refresh.
      </p>{/if}
    <fieldset
      class="transaction-fields"
      disabled={saving || uncertain || confirming || creatingBusy}
    >
      <label>
        Amount ({symbol()})<input
          bind:this={amountInputElement}
          bind:value={draft.amount}
          inputmode="decimal"
          placeholder={amountInput('0')}
          maxlength="30"
          required
        />
      </label>
      <label>
        Description<input
          bind:value={draft.description}
          placeholder={copy.description}
          maxlength="200"
          required
        />
      </label>
      {#if draft.purchase}<p>Refund received</p>{:else}
        <div class="kind-selector" aria-label="Transaction type">
          <label class:chosen={draft.kind === 'expense'}>
            <input type="radio" name="kind" value="expense" bind:group={draft.kind} />Expense
          </label>
          <label class:chosen={draft.kind === 'income'}>
            <input type="radio" name="kind" value="income" bind:group={draft.kind} />Income
          </label>
        </div>{/if}
      <DateField
        label="Date"
        value={draft.date}
        onchange={(date) => (draft.date = date)}
        required
      />

      {#if suggestions?.matched_rules.length}
        <section class="rule-suggestions" aria-label="Rule suggestions">
          <RuleExplanation plan={suggestions} {catalog} confirmed={categoryManual} />
          {#if suggestions.mark_transfer}
            <p>
              Suggested internal transfer. Check Internal transfer below to exclude this entry from
              totals and Budget.
            </p>
          {/if}
          {#if suggestions.category_candidates.length || suggestions.label_ids.length}
            <button type="button" class="button quiet" onclick={acceptSuggestions}>
              Use suggestions for untouched fields
            </button>
            <p class="muted">Your manual category and label choices are kept.</p>{/if}
        </section>
      {/if}
      {#if suggestionError}<p class="muted" role="status">
          {suggestionError} You can still record this entry manually.
        </p>{/if}

      {#key recordedCount}
        {#if draft.kind === 'income' && !draft.transfer}
          <RefundPicker
            bind:this={refund}
            {entry}
            date={draft.date}
            selected={draft.purchase}
            onchange={(id) => (draft.purchase = id)}
            {onunauthorized}
          />
        {/if}
        {#key draft.purchase}
          <ClassificationEditor
            bind:this={classification}
            categoryLocked={!!draft.purchase || !!entry?.purchase_id}
            categoryFallback={draft.purchase
              ? 'Purchase category'
              : entry?.purchase_id
                ? 'Previous category'
                : 'Uncategorized'}
            {catalog}
            category={draft.purchase || entry?.purchase_id ? null : draftCategory}
            labels={draftLabels}
            retainedCategoryId={original.category}
            retainedLabelIds={original.labels}
            name="this entry"
            idPrefix="transaction-form"
            disabled={saving || confirming || creatingSource}
            onchange={classify}
            {oncatalogchanged}
            onbusy={(value) => (classificationBusy = value)}
          />
        {/key}
      {/key}

      {#if !draft.purchase}<label class="transfer">
          <input type="checkbox" bind:checked={draft.transfer} />Internal transfer
        </label>{/if}
      {#if draft.transfer}<p class="form-help">
          Only this entry is excluded from income, spending, net and budgets. Mark the other side
          separately.
        </p>{/if}
      <details bind:open={sourceOpen}>
        <summary
          onclick={(event) => {
            if (creatingSource || saving || confirming) event.preventDefault();
          }}
        >
          Source (optional)
        </summary>
        <label>
          Source<select bind:value={draft.source}>
            <option value="">No source</option>
            {#each sources as source (source.id)}
              <option value={source.id}>{source.name}</option>
            {/each}
          </select>
        </label>
        <div class="source-help">
          <p class="form-help">
            A source records where an entry came from, such as a bank or cash.
          </p>
          <button
            type="button"
            class="button quiet"
            bind:this={sourceTrigger}
            aria-expanded={creatingSource}
            disabled={creatingSource || classificationBusy}
            onclick={openCreator}
          >
            + New source
          </button>
        </div>
        {#if creatingSource}
          <div class="inline-creator">
            <label>
              New source name<input
                bind:this={creatorInput}
                bind:value={newName}
                maxlength="80"
                oninput={() => (createError = '')}
                onkeydown={(event) => {
                  if (event.key === 'Enter' && !event.isComposing) {
                    event.preventDefault();
                    void createSource();
                  }
                }}
              />
            </label>
            <p class="muted">
              Creates a reusable source. {entry ? 'Save changes' : 'Record the transaction'} to apply
              it here.
            </p>
            {#if createError}<p class="error" role="alert">{createError}</p>{/if}
            <div class="editor-buttons">
              <button
                type="button"
                class="button"
                aria-label="Cancel new source"
                onclick={closeCreator}
              >
                Cancel
              </button>
              <button
                type="button"
                class="button primary"
                disabled={!newName.trim()}
                onclick={createSource}
              >
                {creatingBusy ? 'Creating…' : 'Create & select'}
              </button>
            </div>
          </div>
        {/if}
      </details>
      <span class="sr-only" role="status">{createdNotice}</span>
    </fieldset>

    {#if confirming}
      <p role="status">Discard unsaved changes to this transaction?</p>
      <div class="editor-buttons">
        <button type="button" class="button" bind:this={keepEditing} onclick={resume}>
          Keep editing
        </button>
        <button type="button" class="button destructive" onclick={() => close()}>
          Discard changes
        </button>
      </div>
    {:else}
      {#if error}<p class="error" role="alert" tabindex="-1" bind:this={formError}>{error}</p>{/if}
      <button
        class="button primary full"
        aria-keyshortcuts="Control+Enter Meta+Enter"
        disabled={(entry && !dirty) || saving || creatingSource || classificationBusy}
      >
        {saving ? 'Saving…' : entry ? 'Save changes' : uncertain ? 'Retry save' : 'Save'}
        {#if !saving && !creatingSource && !classificationBusy}
          <kbd aria-hidden="true">{modifier}+Enter</kbd>
        {/if}
      </button>
      {#if !entry}
        <button
          class="button full"
          type="submit"
          value="repeat"
          disabled={saving || creatingSource || classificationBusy}
        >
          {uncertain ? 'Retry save and add another' : 'Save and add another'}
        </button>
      {/if}
    {/if}
  </form>
</dialog>

<style>
  .transfer {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 44px;
  }
  .transfer input {
    width: 1.2rem;
    min-height: 1.2rem;
  }
  .receipt:empty {
    display: none;
  }
  #editing-transaction {
    margin: 0.3rem 0 0;
    overflow-wrap: anywhere;
  }
  .transaction-fields {
    display: grid;
    gap: 0.7rem;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .inline-creator {
    display: grid;
    gap: 0.65rem;
    padding: 0.8rem;
    border: 1px solid var(--line);
    border-radius: 0.65rem;
    background: var(--soft);
  }
  .inline-creator p {
    margin: 0;
    font-size: 0.875rem;
  }
  .editor-buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
  }
</style>
