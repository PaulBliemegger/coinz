<script lang="ts">
  import FocusChooser from './FocusChooser.svelte';
  import { modifier } from '#lib/keyboard.ts';
  import LabelChip from '../classification/LabelChip.svelte';
  import TransactionEditor from '../ledger/TransactionEditor.svelte';
  import { rankCategories, readPins } from './shortcuts.ts';
  import { reviewGroups, type ReviewPosition } from './groups.ts';
  import RuleEditor from '../rules/RuleEditor.svelte';
  import type { RuleSeed } from '../rules/types.ts';
  import ReviewList from './ReviewList.svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { onMount, tick } from 'svelte';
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

  let twoStep = $state(false);
  function setMode(value: boolean) {
    twoStep = value;
    try {
      localStorage.setItem('coinz.focus.labels.' + owner, String(value));
    } catch {
      status = 'Choice changed for this visit only.';
    }
  }
  let chooser = $state<ReturnType<typeof FocusChooser>>();
  async function focusReceipt() {
    await tick();
    if (list || queue?.closest('[hidden]') || document.querySelector('dialog[open]')) return;
    if (chooser?.restoreSearch()) return;
    queue?.querySelector<HTMLElement>('.receipt, .end, [role="alert"]')?.focus();
  }
  let list = $state(false);
  const pageSize = 100;
  let pageNumber = $state(1);
  let pages = $state(1);
  let rows = $state<Transaction[]>([]);
  let skipped = $state<string[]>([]);
  const passRows = $derived(rows.filter((e) => !skipped.includes(e.id)));
  let preferred = $state('');
  const current = $derived(passRows.find((row) => row.id === preferred) ?? passRows[0]);
  let edited = $state<Transaction>();
  let listPosition = $state<ReviewPosition>();
  async function editorClosed(entry: Transaction, saved: boolean) {
    edited = undefined;
    if (saved) {
      const activeGroup = list
        ? reviewGroups(reviewing ? passRows : rows).find((group) =>
            group.rows.some((row) => row.id === entry.id),
          )
        : undefined;
      if (listPosition && listPosition.members.length > 1)
        listPosition.members = listPosition.members.filter((id) => id !== entry.id);
      // Changing a row can move it to a different page or outside the current scope.
      const groupToKeep = reviewing ? activeGroup?.rows.map((row) => row.id) : undefined;
      status = list
        ? 'Entry updated. Review the refreshed group before selecting again.'
        : 'Entry updated.';
      await load(list ? pageNumber : 1, entry.id, groupToKeep);
      window.dispatchEvent(new Event('coinz-sorted'));
    }
    await tick();
    if (!list) return focusReceipt();
    const target = Array.from(
      queue?.querySelectorAll<HTMLButtonElement>('[data-edit-entry]') ?? [],
    ).find((button) => button.dataset.editEntry === entry.id);
    if (target) target.focus({ preventScroll: true });
    else if (list) focusList();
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
  let undoLabels = $state<string[]>([]);
  let undoPage = $state(1);
  let remaining = $state<number>();
  const position = $derived(
    current && remaining !== undefined
      ? total - remaining + (pageNumber - 1) * pageSize + rows.indexOf(current) + 1
      : undefined,
  );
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
    try {
      twoStep = localStorage.getItem('coinz.focus.labels.' + owner) === 'true';
    } catch {
      // The per-visit choice still works with storage disabled.
    }
    void load().then(focusReceipt);
  });
  // List keeps its page (clamped by the API). Focus starts from the front. Only advance a page past
  // still-outstanding skips, which haven't changed the result offsets.
  async function load(
    start = list ? pageNumber : 1,
    keep = '',
    groupToKeep?: string[],
  ): Promise<void> {
    if (!keep) preferred = '';
    reviewing = '';
    busy = true;
    error = '';
    try {
      const params = new SvelteURLSearchParams(query);
      params.set('unsorted', 'true');
      params.set('evidence', 'true');
      params.set('page_size', String(pageSize));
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
      await tick();
      if (chooser && !chooser.reconcile())
        status = 'The category suggestion changed. Choose a category again.';
    } catch (cause) {
      unavailable = true;
      error = cause instanceof Error ? cause.message : 'Could not refresh entries.';
    } finally {
      busy = false;
    }
  }
  let queue = $state<HTMLElement>();
  function focusList() {
    queue?.querySelector<HTMLElement>('[data-active-group], .end')?.focus({ preventScroll: true });
  }
  async function changeListPage(page: number) {
    listPosition = undefined;
    await load(page);
    await tick();
    focusList();
  }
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
    skipped.push(current.id);
    preferred = '';
    status = 'Skipped for now.';
    if (!current) void load().then(focusReceipt);
    else void focusReceipt();
  }
  function reviewSkipped() {
    // Clear the visible entry before restarting at the first page.
    rows = [];
    skipped = [];
    void load().then(focusReceipt);
  }
  async function save(
    entries: Transaction[],
    category: string | null,
    phrase?: string,
    suggestion = false,
    labels: string[] = [],
  ) {
    if (busy || !entries.length || unavailable) return;
    busy = true;
    error = '';
    status = '';
    const ids = entries.map((e) => e.id);
    try {
      if (category) {
        const result = await api<{
          added_label_ids: string[];
          revisions: Record<string, number>;
          draft: Draft | null;
        }>(
          '/transactions/categorise',
          'POST',
          {
            ids,
            category_id: category,
            add_label_ids: labels,
            phrase,
            intent: suggestion ? 'suggestion' : list ? 'review' : 'manual',
          },
          entries,
        );
        skipped = skipped.filter((id) => !ids.includes(id));
        undo = entries.map((e) => ({ ...e, revision: result.revisions[e.id] }));
        draft = result.draft;
        undoLabels = result.added_label_ids;
        undoPage = pageNumber;
        status = undoLabels.length
          ? 'Category and labels saved. Undo reverses both.'
          : 'Category saved.';
      } else {
        await api(
          '/transactions/classify',
          'POST',
          undoLabels.length
            ? { ids, action: 'undo_category', added_label_ids: undoLabels }
            : { ids, action: 'set_category', category_id: null },
          entries,
        );
        undo = [];
        undoLabels = [];
        draft = null;
        status = 'Undone.';
      }
      chooser?.reset();
      window.dispatchEvent(new Event('coinz-sorted'));
      if (reviewing) await returnToFocus();
      else {
        await load(list && !category ? undoPage : undefined);
        await tick();
        if (list) focusList();
        else await focusReceipt();
      }
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save this category.';
      void focusReceipt();
    } finally {
      busy = false;
    }
  }
  function shortcut(event: KeyboardEvent) {
    if (
      list ||
      event.defaultPrevented ||
      event.isComposing ||
      event.keyCode === 229 ||
      busy ||
      unavailable ||
      queue?.closest('[hidden]') ||
      document.querySelector(
        'dialog[open],.user-menu:popover-open,nav.more,[role="dialog"]:not([hidden])',
      )
    )
      return;
    const target = event.target;
    const search = chooser?.isSearch(target);
    if (
      !search &&
      target instanceof HTMLElement &&
      (target.isContentEditable ||
        target.closest('input,textarea,select,button,a,summary,[role="textbox"],[role="menu"]'))
    )
      return;
    if (event.ctrlKey || event.metaKey) {
      if (
        !event.shiftKey &&
        !event.altKey &&
        event.key.toLowerCase() === 'z' &&
        undo.length &&
        !search
      ) {
        event.preventDefault();
        if (!event.repeat) void save(undo, null);
        return;
      }
    }
    chooser?.shortcut(event);
  }
</script>

<svelte:window onkeydown={shortcut} />
<section bind:this={queue} class="queue" class:list aria-label="Categorise entries">
  <div class="line">
    <strong>{scope}</strong><span aria-live="polite">{remaining ?? '…'} remaining</span>
  </div>
  {#if remaining !== undefined}
    <div class="progress">
      <span>{total - remaining} / {total} done</span>
      <progress aria-label="Completed in this scope" value={total - remaining} max={total || 1}
      ></progress>
    </div>
    {#if !list && !unavailable && current && position !== undefined}
      <div class="line pass-position">
        <span aria-live="polite">Entry {position} of {total}</span>
        {#if skipped.length}
          <button class="button quiet" disabled={busy} onclick={reviewSkipped}>
            Review skipped
          </button>
        {/if}
      </div>
    {/if}
  {/if}
  {#if detail}<p class="muted">{detail}</p>{/if}
  <div class="line">
    <div class="view-switch" role="group" aria-label="Queue view">
      <button
        disabled={busy}
        aria-pressed={!list}
        onclick={() => {
          if (list) void returnToFocus();
          else void focusReceipt();
        }}
      >
        Focus
      </button>
      <button
        disabled={busy}
        aria-pressed={list}
        onclick={() => {
          if (list) return;
          listPosition = undefined;
          list = true;
          void load();
        }}
      >
        List
      </button>
    </div>
    <button
      class="button quiet"
      title={undoLabels.length ? 'Undo category and added labels' : 'Undo last category assignment'}
      disabled={busy || !undo.length || unavailable}
      onclick={() => save(undo, null)}
    >
      Undo{undoLabels.length ? ' both' : undo.length > 1 ? ' ' + undo.length : ''}
    </button>
  </div>
  {#snippet failure()}
    {#if error}<p class="error" role="alert" tabindex="-1" use:showFailure>
        {error}
        <button
          class="button"
          disabled={busy}
          onclick={() =>
            load(list ? pageNumber : 1, list ? undefined : current?.id).then(focusReceipt)}
        >
          Refresh
        </button>
      </p>{/if}
  {/snippet}
  {#if list}{@render failure()}{/if}
  {#if !unavailable}
    {#if list && rows.length}
      {#key rows}
        <ReviewList
          {reviewing}
          position={listPosition}
          ongroupchanged={(position) => (listPosition = position)}
          edit={(entry) => (edited = entry)}
          rows={reviewing ? passRows : rows}
          {categories}
          {busy}
          {save}
          {pageNumber}
          {pages}
          load={changeListPage}
        />
      {/key}
    {:else if current}
      {@const entry = current}
      {#key entry.id}<div
          tabindex="-1"
          class="receipt"
          data-focus-receipt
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
        </div>
        <FocusChooser
          bind:this={chooser}
          {entry}
          {twoStep}
          {setMode}
          {categories}
          labels={catalog.labels}
          {quick}
          {pins}
          {pin}
          {busy}
          {skip}
          canUndo={!!undo.length}
          edit={() => (edited = entry)}
          assign={(id, suggestion, labels) => save([entry], id, undefined, suggestion, labels)}
          similarCount={similar?.rows.length}
          review={() => {
            listPosition = undefined;
            reviewing = entry.id;
            list = true;
          }}
        />
      {/key}
    {:else if busy}<p>Finding entries…</p>
    {:else if remaining}<p class="end" tabindex="-1">Only skipped entries remain.</p>
      <button class="button" onclick={reviewSkipped}>Review skipped</button>
    {:else}<h3 class="end" tabindex="-1">All sorted in this scope.</h3>{/if}
  {/if}
  {#if !list && !current && undo.length && !busy && !unavailable}<p class="muted keyboard-hint">
      <kbd>{modifier}+Z</kbd> Undo
    </p>{/if}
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
  .pass-position {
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
  .queue {
    max-width: 42rem;
    margin: auto;
    overflow-wrap: anywhere;
  }
  .queue.list {
    max-width: 74rem;
  }
  .line {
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
</style>
