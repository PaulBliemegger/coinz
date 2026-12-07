<script lang="ts">
  import { beforeNavigate } from '$app/navigation';
  import { onMount, tick, untrack } from 'svelte';
  import { api, type Source, type Transaction } from '#lib/api.ts';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import { amountInput } from '#lib/money.ts';

  let {
    entry,
    sources,
    catalog,
    onclose,
  }: {
    entry: Transaction;
    sources: Source[];
    catalog: ClassificationCatalog;
    onclose: (id: string, saved: boolean) => void;
  } = $props();

  type Kind = 'expense' | 'income';
  type FieldChange =
    | { field: 'description' | 'date'; value: string }
    | { field: 'amount'; value: string; kind: Kind }
    | { field: 'source'; value: string | null };

  function draftFor(entry: Transaction) {
    return {
      description: entry.description,
      date: entry.date,
      amount: amountInput(entry.amount_cents),
      kind: (BigInt(entry.amount_cents) < 0n ? 'expense' : 'income') as Kind,
      source: entry.source_id ?? '',
      category: entry.category?.id ?? '',
      labels: entry.labels.map((label) => label.id),
    };
  }

  const original = untrack(() => draftFor(entry));
  let draft = $state({ ...original, labels: [...original.labels] });
  let dialog: HTMLDialogElement;
  let heading: HTMLHeadingElement;
  let resumeTarget: HTMLElement | null;
  let cancelButton = $state<HTMLButtonElement>();
  let keepEditing = $state<HTMLButtonElement>();
  let formError = $state<HTMLParagraphElement>();
  let confirming = $state(false);
  let saving = $state(false);
  let error = $state('');
  const categories = $derived(
    catalog.categories.filter((item) => !item.archived || item.id === entry.category?.id),
  );
  const labels = $derived(
    catalog.labels.filter(
      (item) => !item.archived || entry.labels.some((label) => label.id === item.id),
    ),
  );
  const changes = $derived.by(() => {
    const fields: FieldChange[] = [];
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

  onMount(() => {
    dialog.showModal();
    heading.focus();
  });

  beforeNavigate(({ cancel, willUnload }) => {
    if (
      saving ||
      (dirty && (willUnload || !window.confirm('Discard unsaved transaction changes?')))
    )
      cancel();
  });

  function close(saved = false) {
    dialog.close();
    onclose(entry.id, saved);
  }

  async function resume() {
    confirming = false;
    await tick();
    (resumeTarget?.isConnected ? resumeTarget : cancelButton)?.focus();
  }

  async function requestClose() {
    if (saving) return;
    if (confirming) await resume();
    else if (!dirty) close();
    else {
      resumeTarget = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      confirming = true;
      await tick();
      keepEditing?.focus();
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!dirty || saving || confirming) return;
    saving = true;
    error = '';
    try {
      await api(`/transactions/${entry.id}`, 'PATCH', {
        changes,
        category,
        add_label_ids: addedLabels,
        remove_label_ids: removedLabels,
      });
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save this transaction.';
      saving = false;
      await tick();
      formError?.focus();
      return;
    }
    close(true);
  }
</script>

<dialog
  bind:this={dialog}
  class="transaction-editor"
  aria-labelledby="edit-transaction-title"
  aria-describedby="editing-transaction"
  oncancel={(event) => {
    event.preventDefault();
    void requestClose();
  }}
>
  <form onsubmit={save}>
    <header>
      <h2 id="edit-transaction-title" bind:this={heading} tabindex="-1">Edit transaction</h2>
      <p id="editing-transaction" class="muted">{entry.description}</p>
    </header>
    <div class="editor-body">
      <fieldset disabled={saving || confirming}>
        <label>
          Description<input bind:value={draft.description} maxlength="200" required />
        </label>
        <div class="editor-pair">
          <label>
            Amount<input bind:value={draft.amount} inputmode="decimal" maxlength="30" required />
          </label>
          <label>
            Kind<select bind:value={draft.kind}>
              <option value="expense">Expense</option>
              <option value="income">Income</option>
            </select>
          </label>
        </div>
        <div class="editor-pair">
          <label>
            Date<input
              bind:value={draft.date}
              type="date"
              min="0001-01-01"
              max="9999-12-31"
              required
            />
          </label>
          <label>
            Source<select bind:value={draft.source}>
              <option value="">No source</option>
              {#each sources as source (source.id)}
                <option value={source.id}>{source.name}</option>
              {/each}
            </select>
          </label>
        </div>
        <label>
          Category<select bind:value={draft.category}>
            <option value="">Uncategorized</option>
            {#each categories as item (item.id)}
              <option value={item.id}>
                {item.name}{item.archived ? ' · Archived' : ''}
              </option>
            {/each}
          </select>
        </label>
        <fieldset class="label-options">
          <legend>Labels</legend>
          {#each labels as item (item.id)}
            <label>
              <input type="checkbox" bind:group={draft.labels} value={item.id} />
              <span>{item.name}{item.archived ? ' · Archived' : ''}</span>
            </label>
          {:else}
            <p class="muted">No labels yet.</p>
          {/each}
        </fieldset>
      </fieldset>
    </div>
    <div class="editor-actions">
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
        {#if error}<p class="error" role="alert" tabindex="-1" bind:this={formError}>
            {error}
          </p>{/if}
        <div class="editor-buttons">
          <button
            type="button"
            class="button"
            bind:this={cancelButton}
            disabled={saving}
            onclick={requestClose}
          >
            Cancel
          </button>
          <button class="button primary" disabled={!dirty || saving}>
            {saving ? 'Saving…' : 'Save changes'}
          </button>
        </div>
      {/if}
    </div>
  </form>
</dialog>

<style>
  .transaction-editor {
    position: fixed;
    inset: 0 0 0 auto;
    margin: 0;
    width: min(30rem, 100%);
    height: 100dvh;
    max-width: none;
    max-height: none;
    padding: 0;
    border-radius: 0;
    border-block: 0;
    border-inline-end: 0;
    overflow: hidden;
  }
  form {
    height: 100%;
    grid-template-rows: auto minmax(0, 1fr) auto;
    gap: 0;
  }
  header,
  .editor-body,
  .editor-actions {
    padding: 1.15rem clamp(1rem, 4vw, 1.75rem);
  }
  header {
    border-bottom: 1px solid var(--line);
  }
  header p {
    margin: 0.3rem 0 0;
    overflow-wrap: anywhere;
  }
  h2 {
    margin: 0;
  }
  .editor-body {
    overflow-y: auto;
    overscroll-behavior: contain;
  }
  fieldset,
  .editor-pair {
    display: grid;
    gap: 1rem;
    min-width: 0;
  }
  fieldset {
    padding: 0;
    margin: 0;
    border: 0;
  }
  .editor-pair {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .editor-pair label,
  .editor-pair input {
    min-width: 0;
  }
  .label-options {
    gap: 0;
  }
  .label-options label {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    min-height: 44px;
    overflow-wrap: anywhere;
  }
  .label-options input {
    width: 1rem;
    min-height: 1rem;
    accent-color: var(--accent);
  }
  .label-options p {
    margin: 0.4rem 0;
  }
  .editor-actions {
    border-top: 1px solid var(--line);
    padding-bottom: max(1.15rem, env(safe-area-inset-bottom));
  }
  .editor-actions p {
    margin: 0 0 0.75rem;
  }
  .editor-buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  @media (max-width: 620px) {
    .transaction-editor {
      width: 100%;
      border: 0;
    }
  }
</style>
