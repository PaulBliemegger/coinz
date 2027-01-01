<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { tick } from 'svelte';
  import { api, ApiError, type Source } from '#lib/api.ts';
  import RulesManager from '#lib/features/rules/RulesManager.svelte';
  import CategoryActions from './CategoryActions.svelte';
  import { untrack } from 'svelte';
  import LabelChip from './LabelChip.svelte';
  import StarterChoices from './StarterChoices.svelte';
  import {
    labelColors,
    suggestedCategories,
    type ClassificationCatalog,
    type ClassificationItem,
    type ClassificationKind,
  } from './types.ts';
  let {
    section,
    catalog,
    sources,
    onchanged,
    oncatalogchanged,
    onunauthorized = () => {},
  }: {
    section: ClassificationKind | 'rules';
    catalog: ClassificationCatalog;
    sources: Source[];
    onchanged: (notice: string) => Promise<void>;
    oncatalogchanged: () => Promise<void>;
    onunauthorized?: () => void;
  } = $props();
  const formId = $props.id();
  let kind = $state<ClassificationKind>('category');
  let showDefaults = $state(false);
  let showRules = $state(false);
  let deletion = $state<{
    item: ClassificationItem;
    entry_count: number;
    rule_count: number;
    budget_month_count: number;
    token: string;
  } | null>(null);
  let search = $state('');
  const query = $derived(search.trim().toLowerCase());
  let includeArchived = $state(false);
  let nameInput = $state<HTMLInputElement>();
  let name = $state('');
  let color = $state('sage');
  const activeLabels = $derived(catalog.labels.filter((item) => !item.archived));
  let creating = $state(false);
  let editId = $state<string | null>(null);
  let busy = $state(false);
  let error = $state('');
  let categoryDefaults = $state<string[]>([...suggestedCategories]);
  let labelDefaults = $state<string[]>([]);
  const items = $derived(
    (kind === 'category' ? catalog.categories : catalog.labels).filter(
      (i) => (includeArchived || !i.archived) && i.name.toLowerCase().includes(query),
    ),
  );
  const showFallback = $derived(kind === 'category' && 'uncategorized'.includes(query));
  function reset() {
    deletion = null;
    creating = false;
    editId = null;
    name = '';
    color = 'sage';
    error = '';
  }
  $effect(() => {
    const view = section;
    untrack(() => chooseView(view));
  });
  function chooseView(view: ClassificationKind | 'rules') {
    if (view === (showRules ? 'rules' : kind)) return;
    showDefaults = false;
    showRules = view === 'rules';
    if (view !== 'rules') kind = view;
    reset();
  }
  async function edit(item: ClassificationItem) {
    editId = item.id;
    name = item.name;
    color = item.color;
    error = '';
    await tick();
    nameInput?.focus();
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    const action = editId ? 'updated' : 'created';
    try {
      if (editId) {
        const item = (kind === 'category' ? catalog.categories : catalog.labels).find(
          (i) => i.id === editId,
        );
        if (!item) return;
        await api(`/classification/${editId}`, 'PUT', { name, color, archived: item.archived });
      } else await api('/classification', 'POST', { kind, name, color });
      reset();
      await onchanged(`${kind === 'category' ? 'Category' : 'Label'} ${action}.`);
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not save this item.';
    } finally {
      busy = false;
    }
  }
  async function archive(item: ClassificationItem) {
    busy = true;
    error = '';
    try {
      await api(`/classification/${item.id}`, 'PUT', {
        ...item,
        id: undefined,
        archived: !item.archived,
      });
      reset();
      await onchanged(
        item.archived ? 'Restored.' : 'Archived. Existing entries keep their assignments.',
      );
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not update this item.';
    } finally {
      busy = false;
    }
  }
  async function previewDeletion(item: ClassificationItem) {
    busy = true;
    error = '';
    deletion = null;
    try {
      deletion = {
        item,
        ...(await api<{
          entry_count: number;
          rule_count: number;
          budget_month_count: number;
          token: string;
        }>(`/classification/${item.id}/deletion-preview`)),
      };
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not review deletion.';
    } finally {
      busy = false;
    }
  }
  async function deleteItem() {
    if (!deletion) return;
    busy = true;
    error = '';
    try {
      await api(`/classification/${deletion.item.id}`, 'DELETE', { token: deletion.token });
      reset();
      await onchanged('Deleted. Entry amounts and other classifications are preserved.');
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error =
        cause instanceof Error
          ? cause.message
          : 'Could not delete this item. Review deletion again.';
      deletion = null;
    } finally {
      busy = false;
    }
  }
  async function setup(skip: boolean) {
    busy = true;
    error = '';
    try {
      await api('/classification/setup', 'POST', {
        categories: skip ? [] : categoryDefaults,
        labels: skip ? [] : labelDefaults,
      });
      showDefaults = false;
      await onchanged(
        skip ? 'Start with your own categories and labels.' : 'Selected defaults added.',
      );
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not save setup.';
    } finally {
      busy = false;
    }
  }
</script>

<section aria-label="Classification management">
  <div class="organize-toolbar">
    <button
      type="button"
      class="button quiet"
      aria-expanded={showDefaults}
      disabled={busy}
      onclick={() => (showDefaults = !showDefaults)}
    >
      {showDefaults ? 'Close defaults' : 'Choose defaults'}
    </button>
  </div>
  {#if showDefaults}
    <section class="workspace-card classification-setup" aria-label="Choose your starting setup">
      <h2>A little structure, your way.</h2>
      <p>
        Choose the defaults you want. You can rename or archive them later. Existing entries stay
        Uncategorized.
      </p>
      <p class="muted">
        Housing covers your usual home; Accommodation covers hotels and temporary stays. Vacation
        can group an entire trip if you prefer that broader view.
      </p>
      <StarterChoices
        bind:categories={categoryDefaults}
        bind:labels={labelDefaults}
        disabled={busy}
      />
      <div class="classification-actions">
        <button class="button primary" disabled={busy} onclick={() => setup(false)}>
          Use selected defaults
        </button><button class="button" disabled={busy} onclick={() => setup(true)}>
          Start empty
        </button>
      </div>
    </section>
  {/if}
  {#if showRules}
    <div class="workspace-card">
      <RulesManager
        {catalog}
        {sources}
        {onchanged}
        {oncatalogchanged}
        {onunauthorized}
        onbusy={(value) => (busy = value)}
      />
    </div>
  {:else}
    <section class="workspace-card" aria-labelledby={`${formId}-library`}>
      <h2 id={`${formId}-library`}>{kind === 'category' ? 'Category library' : 'Label library'}</h2>
      <p class="muted">
        {kind === 'category'
          ? 'One category per entry. Uncategorized keeps unfinished entries in your totals.'
          : 'Optional groupings for occasions, subscriptions, and anything else you want to explore.'}
      </p>
      <p class="muted">
        {items.length}
        {kind === 'category' ? 'custom categories' : 'labels'} shown
      </p>
      {#if !creating && !editId}
        <button
          class="button"
          disabled={busy}
          onclick={async () => {
            creating = true;
            await tick();
            nameInput?.focus();
          }}
        >
          Add {kind}
        </button>
      {:else}
        <form class="classification-manage-form" onsubmit={save}>
          <label>
            {editId ? 'Rename' : 'New'}
            {kind}<input
              bind:this={nameInput}
              placeholder={editId ? undefined : kind === 'category' ? copy.category : copy.label}
              bind:value={name}
              maxlength="60"
              required
              disabled={busy}
            />
          </label>
          {#if kind === 'label'}
            <fieldset class="swatches" disabled={busy}>
              <legend>Colour</legend>
              <p>
                Preview <span class="label-chip" data-color={color}>
                  {name.trim() || 'New label'}
                </span>
              </p>
              <div class="swatch-grid">
                {#each labelColors as c (c)}
                  {@const existing = activeLabels
                    .filter((item) => item.color === c)
                    .map((item) => item.name)}
                  <label class="swatch" data-color={c}>
                    <span>
                      <input
                        type="radio"
                        name="label-colour"
                        aria-label={c}
                        value={c}
                        bind:group={color}
                      />
                      {c}
                    </span>
                    {#if existing.length}
                      <small title={existing[0]}>{existing[0]}</small>
                      {#if existing.length > 1}<small>+{existing.length - 1} more</small>{/if}
                    {/if}
                  </label>
                {/each}
              </div>
              {#if activeLabels.length}
                <label class="reuse-colour">
                  Reuse label colour
                  <select
                    value=""
                    onchange={(event) => {
                      const item = activeLabels.find(
                        (label) => label.id === event.currentTarget.value,
                      );
                      if (item) color = item.color;
                      event.currentTarget.value = '';
                    }}
                  >
                    <option value="">Choose an existing label</option>
                    {#each activeLabels as item (item.id)}<option value={item.id}>
                        {item.name}
                      </option>{/each}
                  </select>
                </label>
              {/if}
            </fieldset>
          {/if}
          <button class="button primary" disabled={busy}>
            {editId ? 'Save changes' : `Create ${kind}`}
          </button>
          <button type="button" class="button" disabled={busy} onclick={reset}> Cancel </button>
        </form>{/if}
      {#if error}<p class="error" role="alert">{error}</p>{/if}
      <label class="setup-choice">
        <input type="checkbox" bind:checked={includeArchived} />Include archived
      </label>
      <div class="library-search">
        <input
          type="search"
          aria-label={kind === 'category' ? 'Search categories' : 'Search labels'}
          placeholder={kind === 'category' ? 'Search categories' : 'Search labels'}
          bind:value={search}
        />
        {#if search}<button class="button quiet" onclick={() => (search = '')}>
            Clear search
          </button>{/if}
      </div>
      <ul class="classification-library">
        {#if showFallback}<li>
            <span>Uncategorized <span class="muted">· Built-in fallback</span></span>
          </li>{/if}
        {#each items as item (item.id)}
          <li class:editing={editId === item.id}>
            {#if kind === 'category'}
              <CategoryActions {item} {busy} {edit} {archive} {previewDeletion} />
            {:else}
              <div>
                <LabelChip {item} />{#if item.archived}<span class="muted"> · Archived</span>{/if}
              </div>
              <div class="classification-actions">
                <button class="button quiet" disabled={busy} onclick={() => edit(item)}>
                  Edit <span class="sr-only">{item.name}</span>
                </button><button class="button quiet" disabled={busy} onclick={() => archive(item)}>
                  {item.archived ? 'Restore' : 'Archive'}<span class="sr-only"> {item.name}</span>
                </button><button
                  class="button quiet"
                  disabled={busy}
                  onclick={() => previewDeletion(item)}
                >
                  Delete<span class="sr-only"> {item.name}</span>
                </button>
              </div>
            {/if}
            {#if deletion?.item.id === item.id}<div
                class="classification-delete-preview"
                role="alert"
              >
                <p>
                  Delete “{item.name}”? This affects {deletion.entry_count} entries. {kind ===
                  'category'
                    ? 'These entries will become Uncategorized.'
                    : 'This label will be removed from those entries.'} Amounts and other labels stay
                  unchanged.
                  {deletion.rule_count} affected rules will be paused and their deleted target removed.
                  {#if deletion.budget_month_count}{deletion.budget_month_count} monthly budget targets
                    will be removed. Archive instead to preserve them.{/if} This cannot be undone.
                </p>
                <div class="classification-actions">
                  <button class="button destructive" disabled={busy} onclick={deleteItem}>
                    Delete {kind}
                  </button><button class="button" disabled={busy} onclick={() => (deletion = null)}>
                    Cancel
                  </button>
                </div>
              </div>{/if}
          </li>
        {/each}
      </ul>
      {#if query && !items.length && !showFallback}<p class="muted" role="status">
          No matching {kind === 'category' ? 'categories' : 'labels'}.
        </p>
      {:else if !query && !items.length}<p class="muted">
          No {kind === 'category' ? 'custom categories' : 'labels'} yet. Create one above.
        </p>{/if}
    </section>
  {/if}
</section>

<style>
  .library-search {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
    margin-block: 0.5rem;
  }
  .library-search input {
    flex: 1;
    min-width: 10rem;
  }
  .swatches {
    flex-basis: 100%;
    min-width: 0;
    border: 0;
    padding: 0;
    margin: 0;
  }
  .swatches legend {
    margin-bottom: 0.4rem;
  }
  .swatches p {
    margin: 0.4rem 0;
  }
  .swatch-grid {
    display: grid;
    max-width: 44rem;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 8.4rem), 1fr));
    gap: 0.35rem;
  }
  @media (max-width: 600px) {
    .swatch-grid {
      grid-template-columns: repeat(auto-fit, minmax(min(100%, 5.9rem), 1fr));
    }
  }
  .swatch {
    padding: 0.35rem;
    background: var(--label-fill);
    color: var(--label-ink);
    border: 2px solid transparent;
    border-radius: 0.65rem;
    cursor: pointer;
    min-height: 44px;
    overflow-wrap: anywhere;
  }
  .reuse-colour {
    max-width: 24rem;
    margin-top: 0.65rem;
  }
  .reuse-colour select {
    width: 100%;
  }
  .swatch:has(:focus-visible) {
    outline: 2px solid currentColor;
    outline-offset: 2px;
  }
  .swatch:has(:checked) {
    border-color: currentColor;
  }
  .swatch span {
    display: flex;
    align-items: center;
    gap: 0.3rem;
    text-transform: capitalize;
  }
  .swatch input {
    min-height: 1rem;
    width: 1rem;
    accent-color: currentColor;
  }
  .swatch small {
    display: block;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
</style>
