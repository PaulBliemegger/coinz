<script lang="ts">
  import Favourites from './Favourites.svelte';
  import { rankCategories, readPins } from './shortcuts.ts';
  import { reviewGroups } from './groups.ts';
  import Advice from './Advice.svelte';
  import RuleEditor from '../rules/RuleEditor.svelte';
  import type { RuleSeed } from '../rules/types.ts';
  import ReviewList from './ReviewList.svelte';
  import CategoryIcon from '../classification/CategoryIcon.svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { onMount, tick } from 'svelte';
  import { resolve } from '$app/paths';
  import { api, type EntriesPage, type Source, type Transaction } from '#lib/api.ts';
  import { money, dateLabel } from '#lib/money.ts';
  import type { ClassificationCatalog } from '../classification/types.ts';
  let {
    owner,
    catalog,
    query,
    scope,
    sources,
    oncatalogchanged,
  }: {
    owner: string;
    catalog: ClassificationCatalog;
    query: string;
    scope: string;
    sources: Source[];
    oncatalogchanged: () => Promise<void>;
  } = $props();
  type Draft = Omit<RuleSeed, 'label_ids'> & { support: number };
  let draft = $state<Draft | null>(null);
  let editor = $state<HTMLDialogElement>();
  let editing = $state(false);
  let locked = $state(false);
  $effect(() => {
    if (editing && editor && !editor.open) editor.showModal();
  });
  const categories = $derived(catalog.categories.filter((c) => !c.archived));
  let pins = $state<string[]>([]);
  let ranking = $state<string[]>([]);
  let frequency = $state<Record<string, number>>();
  // Snapshot once per visit, including when the catalog arrives after the queue.
  $effect(() => {
    if (!ranking.length && frequency && categories.length) {
      ranking = rankCategories(categories, frequency);
      pins = readPins(owner).filter((id) => ranking.includes(id));
    }
  });
  const quick = $derived(
    [...new Set([...pins, ...ranking])]
      .map((id) => categories.find((c) => c.id === id))
      .filter((c) => c !== undefined)
      .slice(0, 6),
  );
  function pin(ids: string[]) {
    pins = ids;
    try {
      localStorage.setItem('coinz.focus.' + owner, JSON.stringify(ids));
    } catch {
      status = 'Favourites changed for this visit only.';
    }
  }

  let search = $state('');
  let field = $state<HTMLInputElement>();
  const results = $derived(
    categories.filter((c) => c.name.toLowerCase().includes(search.trim().toLowerCase())),
  );
  let list = $state(false);
  let pageNumber = $state(1);
  let pages = $state(1);
  let rows = $state<Transaction[]>([]);
  let skipped = $state<string[]>([]);
  const passRows = $derived(rows.filter((e) => !skipped.includes(e.id)));
  const current = $derived(passRows[0]);
  let reviewing = $state('');
  const similar = $derived(
    !list && current && !current.advice?.conflict
      ? reviewGroups(passRows).find(
          (group) =>
            !group.individual &&
            group.rows.includes(current) &&
            group.rows.filter((e) => !e.advice?.conflict).length > 1,
        )
      : undefined,
  );
  let total = $state(0);
  let pendingLabel = $state('');
  let undoLabel = $state('');
  let undoPage = $state(1);
  const availableLabels = $derived(
    catalog.labels.filter(
      (label) => !label.archived && !current?.labels.some((existing) => existing.id === label.id),
    ),
  );
  let remaining = $state<number>();
  let undo = $state<Transaction[]>([]);
  let busy = $state(false);
  let error = $state('');
  let unavailable = $state(false);
  let status = $state('');
  const filters = $derived(new SvelteURLSearchParams(query));
  const detail = $derived(
    [
      filters.get('start'),
      filters.get('end'),
      filters.get('months'),
      filters.get('q'),
      filters.get('label_ids') ? 'Selected labels' : null,
      filters.get('unlabeled') ? 'Without labels' : null,
      filters.get('entry_type') === 'all' ? null : filters.get('entry_type'),
    ]
      .filter(Boolean)
      .join(' · '),
  );

  onMount(() => {
    void load();
  });
  // List keeps its page (clamped by the API). Focus starts from the front. Only advance a page past
  // still-outstanding skips, which haven't changed the result offsets.
  async function load(start = list ? pageNumber : 1) {
    pendingLabel = '';
    reviewing = '';
    busy = true;
    error = '';
    try {
      const params = new SvelteURLSearchParams(query);
      params.set('unsorted', 'true');
      params.set('evidence', 'true');
      params.set('page_size', '100');
      for (let page = start; ; page++) {
        params.set('page', String(page));
        const result = await api<EntriesPage>('/entries?' + params);
        pageNumber = result.page;
        pages = result.pages;
        rows = result.entries;
        remaining = result.unsorted_count;
        total = Math.max(total, remaining);
        frequency ??= result.category_frequency;
        if (list || current || page >= result.pages) break;
      }
      unavailable = false;
    } catch (cause) {
      unavailable = true;
      error = cause instanceof Error ? cause.message : 'Could not refresh entries.';
    } finally {
      busy = false;
    }
  }
  let queue = $state<HTMLElement>();
  async function returnToFocus() {
    list = false;
    rows = [];
    await load();
    await tick();
    const target = queue?.querySelector<HTMLElement>('.receipt, .end, [role="alert"]');
    target?.focus({ preventScroll: true });
    target?.scrollIntoView({ block: 'nearest' });
  }
  function showFailure(node: HTMLElement) {
    if (list) node.focus();
  }
  function skip() {
    if (!current || busy) return;
    pendingLabel = '';
    skipped.push(current.id);
    search = '';
    status = 'Skipped for now.';
    if (!current) void load();
  }
  async function save(
    entries: Transaction[],
    category: string | null,
    phrase?: string,
    suggestion = false,
  ) {
    if (busy || !entries.length || unavailable) return;
    busy = true;
    error = '';
    status = '';
    const ids = entries.map((e) => e.id);
    try {
      if (category) {
        const result = await api<{ revisions: Record<string, number>; draft: Draft | null }>(
          '/transactions/categorise',
          'POST',
          {
            ids,
            category_id: category,
            add_label_id: !list && pendingLabel ? pendingLabel : undefined,
            phrase,
            intent: suggestion ? 'suggestion' : list ? 'review' : 'manual',
          },
          entries,
        );
        undo = entries.map((e) => ({ ...e, revision: result.revisions[e.id] }));
        draft = result.draft;
        undoLabel = list ? '' : pendingLabel;
        undoPage = pageNumber;
        status = undoLabel ? 'Category and label saved. Undo reverses both.' : 'Category saved.';
      } else {
        await api(
          '/transactions/classify',
          'POST',
          undoLabel
            ? { ids, action: 'undo_category', added_label_id: undoLabel }
            : { ids, action: 'set_category', category_id: null },
          entries,
        );
        undo = [];
        undoLabel = '';
        draft = null;
        status = 'Undone.';
      }
      search = '';
      window.dispatchEvent(new Event('coinz-sorted'));
      if (reviewing) await returnToFocus();
      else await load(list && !category ? undoPage : undefined);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save this category.';
    } finally {
      busy = false;
    }
  }
  function shortcut(event: KeyboardEvent) {
    if (
      list ||
      event.defaultPrevented ||
      event.repeat ||
      event.isComposing ||
      event.altKey ||
      event.metaKey ||
      event.ctrlKey ||
      !current ||
      busy ||
      unavailable ||
      document.querySelector('dialog[open],.user-menu[open],nav.more') ||
      field?.closest('[hidden]')
    )
      return;
    const target = event.target;
    if (
      target instanceof HTMLElement &&
      (target.isContentEditable || target.closest('input,textarea,select,[role="textbox"]'))
    )
      return;
    const suggested = categories.find((c) => c.id === current?.advice?.category_id);
    if (
      event.key === 'Enter' &&
      !search.trim() &&
      suggested &&
      !(target instanceof HTMLElement && target.closest('a,button,summary'))
    ) {
      event.preventDefault();
      void save([current], suggested.id, undefined, true);
    } else if (/^[1-6]$/.test(event.key) && quick[Number(event.key) - 1]) {
      event.preventDefault();
      void save([current], quick[Number(event.key) - 1].id);
    } else if (/^\p{L}$/u.test(event.key) && field) {
      event.preventDefault();
      field.focus();
      search = event.key;
    }
  }
</script>

<svelte:window onkeydown={shortcut} />
<section bind:this={queue} class="queue" aria-label="Categorise entries">
  <div class="line">
    <strong>{scope}</strong><span aria-live="polite">{remaining ?? '…'} remaining</span>
  </div>
  {#if remaining !== undefined}
    <div class="progress">
      <span>{total - remaining} / {total} done</span>
      <progress aria-label="Completed in this scope" value={total - remaining} max={total || 1}
      ></progress>
    </div>
  {/if}
  {#if detail}<p class="muted">{detail}</p>{/if}
  <div class="line">
    <div class="view-switch" role="group" aria-label="Queue view">
      <button
        disabled={busy}
        aria-pressed={!list}
        onclick={() => {
          if (list) void returnToFocus();
        }}
      >
        Focus
      </button>
      <button
        disabled={busy}
        aria-pressed={list}
        onclick={() => {
          list = true;
          void load();
        }}
      >
        List
      </button>
    </div>
    <button
      class="button quiet"
      title={undoLabel ? 'Undo category and added label' : 'Undo last category assignment'}
      disabled={busy || !undo.length || unavailable}
      onclick={() => save(undo, null)}
    >
      Undo{undoLabel ? ' both' : undo.length > 1 ? ' ' + undo.length : ''}
    </button>
  </div>
  {#snippet failure()}
    {#if error}<p class="error" role="alert" tabindex="-1" use:showFailure>
        {error} <button class="button" disabled={busy} onclick={() => load()}>Refresh</button>
      </p>{/if}
  {/snippet}
  {#if list}{@render failure()}{/if}
  {#if !unavailable}
    {#if list && rows.length}
      {#key rows}
        <ReviewList
          {reviewing}
          rows={reviewing ? passRows : rows}
          {categories}
          {busy}
          {save}
          {pageNumber}
          {pages}
          {load}
        />
      {/key}
    {:else if current}
      {@const entry = current}
      {#key entry.id}<div
          tabindex="-1"
          class="receipt"
          aria-live="polite"
          role="region"
          aria-label="Current entry"
        >
          <strong class="amount">{money(entry.amount_cents, true)}</strong>
          <h3>{entry.description}</h3>
          <span>{dateLabel(entry.date)} · {entry.source_name ?? 'No source'}</span>
          {#each entry.labels as label (label.id)}<span> · {label.name}</span>{/each}
        </div>{/key}
      <div class="choices">
        {#each quick as item, i (item.id)}
          <button class="button" disabled={busy} onclick={() => save([entry], item.id)}>
            <kbd>{i + 1}</kbd><CategoryIcon name={item.name} />{item.name}
          </button>
        {/each}
      </div>
      {#if categories.length}
        <div class="line">
          <input
            type="search"
            aria-label="Search categories"
            placeholder="Search categories"
            bind:this={field}
            bind:value={search}
            onkeydown={(e) => {
              if (e.isComposing || e.repeat) return;
              if (e.key === 'Escape') {
                search = '';
                field?.blur();
              }
              if (e.key === 'Enter' && search.trim() && results.length) {
                e.preventDefault();
                void save([entry], results[0].id);
              }
            }}
          />
          <button class="button quiet" disabled={busy} onclick={skip}>Skip</button>
        </div>
        <div class="line options">
          {#if availableLabels.length}
            <select aria-label="Add label" disabled={busy} bind:value={pendingLabel}>
              <option value="">Add label</option>
              {#each availableLabels as label (label.id)}<option value={label.id}>
                  {label.name}
                </option>{/each}
            </select>
          {/if}
          <Favourites {categories} {pins} {busy} change={pin} />
        </div>
        {#if pendingLabel}<p class="muted">Label saves with the category. Skip discards it.</p>{/if}
        {#if !search.trim()}<Advice
            {entry}
            {categories}
            disabled={busy}
            accept={(id) => save([entry], id, undefined, true)}
          />{/if}
        {#if similar && !search.trim()}
          <button
            class="button similar"
            disabled={busy || !!pendingLabel}
            onclick={() => {
              reviewing = entry.id;
              list = true;
            }}
          >
            Review {similar.rows.length} similar entries
          </button>
        {/if}
        {#if search.trim()}
          {#each results as item (item.id)}<button
              class="button result"
              disabled={busy}
              onclick={() => save([entry], item.id)}
            >
              {item.name}
            </button>{:else}<p>No matching categories.</p>{/each}
        {/if}
      {:else}<a href={resolve('/organize')}>Add categories to start</a>{/if}
    {:else if busy}<p>Finding entries…</p>
    {:else if remaining}<p class="end" tabindex="-1">Only skipped entries remain.</p>
      <button
        class="button"
        onclick={() => {
          // Clearing skips would expose the last page while page one loads.
          rows = [];
          skipped = [];
          void load();
        }}
      >
        Review skipped
      </button>
    {:else}<h3 class="end" tabindex="-1">All sorted in this scope.</h3>{/if}
  {/if}
  {#if !list}{@render failure()}{/if}
  {#if draft}
    <aside class="notice" aria-label="Suggested rule">
      <strong>Use {categories.find((c) => c.id === draft?.category_id)?.name} next time?</strong>
      <p>
        {draft.operator === 'equals' ? 'Equals' : 'Contains'} “{draft.description}” · {sources.find(
          (s) => s.id === draft?.source_id,
        )?.name ?? 'All sources'} · {draft.support} recorded
      </p>
      <button class="button" disabled={busy} onclick={() => (editing = true)}>Review rule</button>
      <button class="button quiet" disabled={busy} onclick={() => (draft = null)}>
        Dismiss draft
      </button>
    </aside>
    {#if editing}
      <dialog
        bind:this={editor}
        aria-label="Create labeling rule"
        oncancel={(e) => {
          if (locked) e.preventDefault();
        }}
        onclose={() => (editing = false)}
      >
        <RuleEditor
          {catalog}
          {sources}
          seed={{ ...draft, label_ids: [] }}
          {oncatalogchanged}
          requirePreview
          onbusy={(value) => (locked = value)}
          onclose={() => editor?.close()}
          onsaved={async () => {
            editing = false;
            draft = null;
            status = 'Rule saved for future suggestions.';
            await load();
          }}
        />
      </dialog>
    {/if}
  {/if}
  {#if status}<p role="status">{status}</p>{/if}
  <p class="muted">
    Transfers and linked refunds are excluded. Change a refund’s category on the original purchase.
  </p>
</section>

<style>
  .progress {
    display: flex;
    align-items: center;
    gap: 0.8rem;
    margin-bottom: 0.75rem;
    color: var(--muted);
    font-size: 0.875rem;
    font-variant-numeric: tabular-nums;
  }
  progress {
    flex: 1;
    min-width: 0;
    height: 0.55rem;
    accent-color: var(--accent);
  }
  .options select {
    min-width: 0;
    flex: 1;
    max-width: 22rem;
  }
  .similar {
    margin-top: 0.45rem;
  }
  .queue {
    max-width: 42rem;
    margin: auto;
    overflow-wrap: anywhere;
  }
  .line,
  .choices {
    display: flex;
    align-items: center;
    justify-content: space-between;
    gap: 0.55rem;
    margin-bottom: 0.65rem;
  }
  h3 {
    margin: 0;
  }
  .receipt {
    height: 9rem;
    overflow: auto;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 1rem;
    padding: 1rem;
    margin-bottom: 1rem;
  }
  .amount {
    font-size: 1.35rem;
  }
  .choices {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .result {
    max-width: 100%;
    overflow-wrap: anywhere;
    white-space: normal;
  }
  .choices button {
    min-height: 3.25rem;
    height: 100%;
    justify-content: start;
    white-space: normal;
    text-align: left;
    overflow-wrap: anywhere;
    gap: 0.5rem;
  }
  kbd {
    color: var(--muted);
  }
  input {
    min-width: 0;
    flex: 1;
  }
  @media (max-width: 420px) {
    .choices button {
      padding: 0.35rem;
      gap: 0.3rem;
      font-size: 0.94rem;
    }
    kbd {
      display: none;
    }
  }
  @media (min-width: 700px) {
    .choices {
      grid-template-columns: repeat(3, minmax(0, 1fr));
    }
  }
</style>
