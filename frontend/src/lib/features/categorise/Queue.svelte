<script lang="ts">
  import Advice from './Advice.svelte';
  import RuleEditor from '../rules/RuleEditor.svelte';
  import type { RuleSeed } from '../rules/types.ts';
  import ReviewList from './ReviewList.svelte';
  import CategoryIcon from '../classification/CategoryIcon.svelte';
  import { SvelteURLSearchParams } from 'svelte/reactivity';
  import { onMount } from 'svelte';
  import { resolve } from '$app/paths';
  import { api, type EntriesPage, type Source, type Transaction } from '#lib/api.ts';
  import { money, dateLabel } from '#lib/money.ts';
  import type { ClassificationCatalog } from '../classification/types.ts';
  let {
    catalog,
    query,
    scope,
    sources,
    oncatalogchanged,
  }: {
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
  // Creating a category in the rule editor must not remap shortcuts.
  let quick = $state<typeof categories>([]);
  $effect(() => {
    if (!quick.length && categories.length) quick = categories.slice(0, 6);
  });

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
  const current = $derived(rows.find((e) => !skipped.includes(e.id)));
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
  // Re-read from the front after mutations. Only advance a page past
  // still-outstanding skips, which haven't changed the result offsets.
  async function load(start = 1) {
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
  function showFailure(node: HTMLElement) {
    if (list) node.focus();
  }
  function skip() {
    if (!current || busy) return;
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
            phrase,
            intent: suggestion ? 'suggestion' : list ? 'review' : 'manual',
          },
          entries,
        );
        undo = entries.map((e) => ({ ...e, revision: result.revisions[e.id] }));
        draft = result.draft;
        status = 'Category saved.';
      } else {
        await api(
          '/transactions/classify',
          'POST',
          { ids, action: 'set_category', category_id: null },
          entries,
        );
        undo = [];
        draft = null;
        status = 'Undone.';
      }
      search = '';
      window.dispatchEvent(new Event('coinz-sorted'));
      await load();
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
      document.querySelector('dialog[open],.user-menu[open]') ||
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
<section class="queue" aria-label="Categorise entries">
  <div class="line">
    <strong>{scope}</strong><span aria-live="polite">{remaining ?? '…'} remaining</span>
  </div>
  {#if detail}<p class="muted">{detail}</p>{/if}
  <div class="line">
    <div class="view-switch" role="group" aria-label="Queue view">
      <button
        disabled={busy}
        aria-pressed={!list}
        onclick={() => {
          list = false;
          void load();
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
      disabled={busy || !undo.length || unavailable}
      onclick={() => save(undo, null)}
    >
      Undo{undo.length > 1 ? ' ' + undo.length : ''}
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
        <ReviewList {rows} {categories} {busy} {save} {pageNumber} {pages} {load} />
      {/key}
    {:else if current}
      {@const entry = current}
      {#key entry.id}<div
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
        {#if !search.trim()}<Advice
            {entry}
            {categories}
            disabled={busy}
            accept={(id) => save([entry], id, undefined, true)}
          />{/if}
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
    {:else if remaining}<p>Only skipped entries remain.</p>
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
    {:else}<h3>All sorted in this scope.</h3>{/if}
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
