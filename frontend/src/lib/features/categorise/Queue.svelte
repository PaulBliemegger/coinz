<script lang="ts">
  import LabelChoices from './LabelChoices.svelte';
  import LabelChip from '../classification/LabelChip.svelte';
  import TransactionEditor from '../ledger/TransactionEditor.svelte';
  import { moveHighlight, searchNames } from './search.ts';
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
    onsourcecreated,
    onunauthorized,
  }: {
    owner: string;
    catalog: ClassificationCatalog;
    query: string;
    scope: string;
    sources: Source[];
    oncatalogchanged: () => Promise<void>;
    onsourcecreated: (source: Source) => void;
    onunauthorized: () => void;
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
  let index = $state(0);
  let labelChoices = $state<ReturnType<typeof LabelChoices>>();
  const searching = $derived(!!search.trim());
  const results = $derived(searchNames(categories, search));
  const choices = $derived(searching ? results.slice(0, 6) : quick);
  function clearSearch() {
    search = '';
    index = 0;
  }
  function focusReceipt() {
    queue?.querySelector<HTMLElement>('.receipt, .end')?.focus({ preventScroll: true });
  }
  async function searchKey(event: KeyboardEvent, entry: Transaction) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      clearSearch();
      focusReceipt();
    } else if (event.key === 'Enter') {
      event.preventDefault();
      if (!event.repeat && searching && results[index]) void save([entry], results[index].id);
    } else if (searching) {
      index = moveHighlight(event, results.length, index);
      if (event.defaultPrevented) {
        await tick();
        queue?.querySelector('[data-highlighted="true"]')?.scrollIntoView({ block: 'nearest' });
      }
    }
  }
  let list = $state(false);
  let pageNumber = $state(1);
  let pages = $state(1);
  let rows = $state<Transaction[]>([]);
  let skipped = $state<string[]>([]);
  const passRows = $derived(rows.filter((e) => !skipped.includes(e.id)));
  let preferred = $state('');
  const current = $derived(passRows.find((row) => row.id === preferred) ?? passRows[0]);
  let edited = $state<Transaction>();
  let listAnchor = $state('');
  async function editorClosed(entry: Transaction, saved: boolean) {
    edited = undefined;
    if (saved) {
      const label = pendingLabel;
      const activeGroup = list
        ? reviewGroups(reviewing ? passRows : rows).find((group) =>
            group.rows.some((row) => row.id === entry.id),
          )
        : undefined;
      listAnchor = activeGroup?.rows.find((row) => row.id !== entry.id)?.id ?? entry.id;
      // Changing a row can move it to a different page or outside the current scope.
      const groupToKeep = reviewing ? activeGroup?.rows.map((row) => row.id) : undefined;
      await load(list ? pageNumber : 1, entry.id, groupToKeep);
      if (!list && current?.id === entry.id && availableLabels.some((item) => item.id === label))
        pendingLabel = label;
      window.dispatchEvent(new Event('coinz-sorted'));
      if (list) status = 'Entry updated. Review the refreshed group before selecting again.';
      else status = 'Entry updated.';
    }
    await tick();
    const target = Array.from(
      queue?.querySelectorAll<HTMLButtonElement>('[data-edit-entry]') ?? [],
    ).find((button) => button.dataset.editEntry === entry.id);
    if (target) target.focus({ preventScroll: true });
    else if (list) queue?.querySelector<HTMLElement>('button[aria-expanded="true"]')?.focus();
    else focusReceipt();
  }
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
  async function load(
    start = list ? pageNumber : 1,
    keep = '',
    groupToKeep?: string[],
  ): Promise<void> {
    preferred = '';
    if (!keep) listAnchor = '';
    pendingLabel = '';
    reviewing = '';
    busy = true;
    error = '';
    try {
      const params = new SvelteURLSearchParams(query);
      params.set('unsorted', 'true');
      params.set('evidence', 'true');
      params.set('page_size', '100');
      let fallback: EntriesPage | undefined;
      for (let page = start; ; page++) {
        params.set('page', String(page));
        let result = await api<EntriesPage>('/entries?' + params);
        if (!list && keep) {
          if (!fallback && result.entries.some((row) => !skipped.includes(row.id)))
            fallback = result;
          if (result.entries.some((row) => row.id === keep)) preferred = keep;
          else if (page < result.pages) continue;
          else result = fallback ?? result;
        }
        pageNumber = result.page;
        pages = result.pages;
        if (groupToKeep) {
          const updated = reviewGroups(result.entries.filter((row) => !skipped.includes(row.id)));
          const group = updated.find(
            (item) =>
              !item.individual &&
              item.rows.some((row) => row.id !== keep && groupToKeep.includes(row.id)),
          );
          reviewing =
            group?.rows.find((row) => row.id !== keep && groupToKeep.includes(row.id))?.id ?? '';
          if (!reviewing) {
            list = false;
            return await load(1, keep);
          }
        }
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
    preferred = '';
    clearSearch();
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
      clearSearch();
      window.dispatchEvent(new Event('coinz-sorted'));
      if (reviewing) await returnToFocus();
      else {
        await load(list && !category ? undoPage : undefined);
        if (!list) {
          await tick();
          focusReceipt();
        }
      }
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save this category.';
    } finally {
      busy = false;
    }
  }
  function shortcut(event: KeyboardEvent) {
    // Some keyboard layouts produce @ with AltGr, exposed as both Ctrl and Alt.
    const labelViaAltGraph = event.key === '@' && event.getModifierState('AltGraph');
    if (
      list ||
      event.defaultPrevented ||
      event.repeat ||
      event.isComposing ||
      event.keyCode === 229 ||
      ((event.altKey || event.ctrlKey) && !labelViaAltGraph) ||
      event.metaKey ||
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
    if (event.key === '@' && availableLabels.length) {
      event.preventDefault();
      void labelChoices?.open();
    } else if (
      event.key === 'Enter' &&
      !search.trim() &&
      suggested &&
      !(target instanceof HTMLElement && target.closest('a,button,summary'))
    ) {
      event.preventDefault();
      void save([current], suggested.id, undefined, true);
    } else if (!searching && /^[1-6]$/.test(event.key) && quick[Number(event.key) - 1]) {
      event.preventDefault();
      void save([current], quick[Number(event.key) - 1].id);
    } else if (/^\p{L}$/u.test(event.key) && field) {
      event.preventDefault();
      field.focus();
      search = event.key;
      index = 0;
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
          anchor={listAnchor}
          edit={(entry) => (edited = entry)}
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
          <div class="existing">
            {#each entry.labels as label (label.id)}<LabelChip item={label} />{/each}
          </div>
        </div>{/key}
      {#snippet choice(item: (typeof categories)[number], i: number)}
        <button
          class="button result"
          id={'focus-category-' + i}
          disabled={busy}
          data-highlighted={searching && i === index}
          tabindex={searching ? -1 : undefined}
          role={searching ? 'option' : undefined}
          aria-selected={searching ? i === index : undefined}
          onclick={() => save([entry], item.id)}
        >
          {#if !searching}<kbd>{i + 1}</kbd>{/if}<CategoryIcon name={item.name} />{item.name}
        </button>
      {/snippet}
      {#if categories.length}
        <div class="line">
          <input
            type="search"
            aria-label="Search categories"
            placeholder="Search categories"
            bind:this={field}
            bind:value={search}
            oninput={() => (index = 0)}
            onkeydown={(event) => searchKey(event, entry)}
            role="combobox"
            aria-expanded={searching}
            aria-controls={searching ? 'focus-results' : undefined}
            aria-autocomplete="list"
            aria-activedescendant={searching && results[index]
              ? 'focus-category-' + index
              : undefined}
          />
          <button class="button quiet" disabled={busy} onclick={skip}>Skip</button>
        </div>
        {#if searching}<p class="muted result-count" role="status">
            {results.length ? `${results.length} matching categories` : 'No matching categories.'}
          </p>{/if}
        <div
          id="focus-results"
          role={searching ? 'listbox' : undefined}
          aria-label={searching ? 'Matching categories' : undefined}
        >
          <div class="choices">
            {#each choices as item, i (item.id)}{@render choice(item, i)}{/each}
          </div>
          {#if searching && results.length > 6}
            <div class="choices">
              {#each results.slice(6) as item, i (item.id)}{@render choice(item, i + 6)}{/each}
            </div>
          {/if}
        </div>
        <LabelChoices
          bind:this={labelChoices}
          items={availableLabels}
          pending={pendingLabel}
          disabled={busy}
          stage={(id) => {
            pendingLabel = pendingLabel === id ? '' : id;
            clearSearch();
          }}
          restoreFocus={focusReceipt}
        />
        {#if pendingLabel}<p class="muted">
            Pending: {availableLabels.find((label) => label.id === pendingLabel)?.name}. Saves with
            the category.
          </p>{/if}
        <div class="line options">
          <Favourites {categories} {pins} {busy} change={pin} />
          <button
            class="button quiet"
            disabled={busy}
            data-edit-entry={entry.id}
            onclick={() => (edited = entry)}
          >
            Edit entry
          </button>
        </div>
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
      {:else}
        <button
          class="button"
          disabled={busy}
          data-edit-entry={entry.id}
          onclick={() => (edited = entry)}
        >
          Edit entry
        </button>
        <a href={resolve('/organize')}>Add categories to start</a>
      {/if}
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
  {#if edited}
    {@const entry = edited}
    <TransactionEditor
      {entry}
      {sources}
      {catalog}
      refresh={0}
      {onsourcecreated}
      {oncatalogchanged}
      {onunauthorized}
      onclose={(saved) => editorClosed(entry, saved)}
    />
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
  .existing {
    display: flex;
    flex-wrap: wrap;
    gap: 0.25rem;
  }
  .options {
    margin-top: 0.45rem;
  }
  .result-count {
    margin: 0 0 0.4rem;
  }
  .result[data-highlighted='true'] {
    border-color: var(--accent);
    background: var(--soft);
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
