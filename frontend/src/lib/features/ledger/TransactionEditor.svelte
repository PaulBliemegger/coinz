<script module lang="ts">
  import type { Source } from '#lib/api.ts';
  import type {
    ClassificationItem,
    ClassificationKind,
  } from '#lib/features/classification/types.ts';

  type OptionKind = 'source' | ClassificationKind;
  export type CreatedOption =
    { kind: 'source'; item: Source } | { kind: ClassificationKind; item: ClassificationItem };
</script>

<script lang="ts">
  import { beforeNavigate } from '$app/navigation';
  import { onMount, tick, untrack } from 'svelte';
  import { api, type Transaction } from '#lib/api.ts';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import { amountInput } from '#lib/money.ts';

  let {
    entry,
    sources,
    catalog,
    onoptioncreated,
    onclose,
  }: {
    entry: Transaction;
    sources: Source[];
    catalog: ClassificationCatalog;
    onoptioncreated: (option: CreatedOption) => void;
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
  let creating = $state<OptionKind | null>(null);
  let creatingBusy = $state(false);
  let newName = $state('');
  let createError = $state('');
  let createdNotice = $state('');
  let creatorInput = $state<HTMLInputElement>();
  let creatorTrigger: HTMLButtonElement;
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
      creatingBusy ||
      ((dirty || newName.trim()) &&
        (willUnload || !window.confirm('Discard unsaved transaction changes?')))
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
    if (saving || creatingBusy) return;
    if (creating) await closeCreator();
    else if (confirming) await resume();
    else if (!dirty) close();
    else {
      resumeTarget = document.activeElement instanceof HTMLElement ? document.activeElement : null;
      confirming = true;
      await tick();
      keepEditing?.focus();
    }
  }

  async function openCreator(kind: OptionKind, trigger: HTMLButtonElement) {
    creatorTrigger = trigger;
    creating = kind;
    await tick();
    creatorInput?.focus();
  }

  async function closeCreator() {
    creating = null;
    newName = '';
    createError = '';
    await tick();
    creatorTrigger.focus();
  }

  async function createOption() {
    const kind = creating;
    const name = newName.trim();
    if (!kind || !name || creatingBusy) return;
    creatingBusy = true;
    createError = '';
    createdNotice = '';
    try {
      if (kind === 'source') {
        const { id } = await api<{ id: string }>('/sources', 'POST', { name });
        onoptioncreated({ kind, item: { id, name, latest_transaction_date: null } });
        draft.source = id;
      } else {
        const color = 'sage';
        const { id } = await api<{ id: string }>('/classification', 'POST', { kind, name, color });
        onoptioncreated({ kind, item: { id, name, color, archived: false } });
        if (kind === 'category') draft.category = id;
        else draft.labels = [...draft.labels, id];
      }
    } catch (cause) {
      createError = cause instanceof Error ? cause.message : `Could not create the ${kind}.`;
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

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!dirty || saving || confirming || creating) return;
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

{#snippet newOption(kind: OptionKind)}
  <button
    type="button"
    class="button quiet new-option"
    aria-expanded={creating === kind}
    disabled={creating !== null}
    onclick={(event) => openCreator(kind, event.currentTarget)}
  >
    + New {kind}
  </button>
{/snippet}

{#snippet inlineCreator(kind: OptionKind)}
  {#if creating === kind}
    <div class="inline-creator">
      <label>
        New {kind} name<input
          bind:this={creatorInput}
          bind:value={newName}
          maxlength={kind === 'source' ? 80 : 60}
          oninput={() => (createError = '')}
          onkeydown={(event) => {
            if (event.key === 'Enter' && !event.isComposing) {
              event.preventDefault();
              void createOption();
            }
          }}
        />
      </label>
      <p class="muted">Creates a reusable {kind}. Save changes to apply it here.</p>
      {#if createError}<p class="error" role="alert">{createError}</p>{/if}
      <div class="editor-buttons">
        <button
          type="button"
          class="button"
          aria-label={`Cancel new ${kind}`}
          onclick={closeCreator}
        >
          Cancel
        </button>
        <button
          type="button"
          class="button primary"
          disabled={!newName.trim()}
          onclick={createOption}
        >
          {creatingBusy ? 'Creating…' : 'Create & select'}
        </button>
      </div>
    </div>
  {/if}
{/snippet}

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
      <fieldset disabled={saving || confirming || creatingBusy}>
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
          <div>
            <label>
              Source<select bind:value={draft.source}>
                <option value="">No source</option>
                {#each sources as source (source.id)}
                  <option value={source.id}>{source.name}</option>
                {/each}
              </select>
            </label>
            {@render newOption('source')}
          </div>
        </div>
        {@render inlineCreator('source')}
        <div>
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
          {@render newOption('category')}
        </div>
        {@render inlineCreator('category')}
        <fieldset class="label-options">
          <legend>Labels</legend>
          {@render newOption('label')}
          {@render inlineCreator('label')}
          {#each labels as item (item.id)}
            <label>
              <input type="checkbox" bind:group={draft.labels} value={item.id} />
              <span>{item.name}{item.archived ? ' · Archived' : ''}</span>
            </label>
          {:else}
            <p class="muted">No labels yet.</p>
          {/each}
        </fieldset>
        <span class="sr-only" role="status">{createdNotice}</span>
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
            disabled={saving || creating !== null}
            onclick={requestClose}
          >
            Cancel
          </button>
          <button class="button primary" disabled={!dirty || saving || creating !== null}>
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
    align-items: start;
  }
  .editor-pair label,
  .editor-pair input {
    min-width: 0;
  }
  .label-options {
    gap: 0;
  }
  .label-options > label {
    display: flex;
    align-items: center;
    gap: 0.55rem;
    min-height: 44px;
    overflow-wrap: anywhere;
  }
  .label-options > label input {
    width: 1rem;
    min-height: 1rem;
    accent-color: var(--accent);
  }
  .label-options > p {
    margin: 0.4rem 0;
  }
  .new-option {
    justify-self: start;
    padding-inline: 0;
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
