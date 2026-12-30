<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { dateLabel } from '#lib/regional.ts';
  import { onDestroy, tick } from 'svelte';
  import { api, ApiError, type Source } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  import TransferImpactView, { type TransferImpact } from '../ledger/TransferImpact.svelte';
  import LabelChip from '#lib/features/classification/LabelChip.svelte';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import RuleEditor from './RuleEditor.svelte';
  import HistoryRuleSuggestions from './HistoryRuleSuggestions.svelte';
  import {
    operatorNames,
    type HistoryRuleSuggestion,
    type LabelRule,
    type RuleSnapshot,
    type RuleExample,
    type RuleLink,
  } from './types.ts';
  let {
    catalog,
    sources,
    onchanged,
    oncatalogchanged,
    onbusy = () => {},
    onunauthorized = () => {},
  }: {
    catalog: ClassificationCatalog;
    sources: Source[];
    onchanged: (notice: string) => Promise<void>;
    oncatalogchanged: () => Promise<void>;
    onbusy?: (value: boolean) => void;
    onunauthorized?: () => void;
  } = $props();
  let snapshot = $state<RuleSnapshot | null>(null);
  let search = $state('');
  const query = $derived(search.trim().toLowerCase());
  const visibleRules = $derived(
    (snapshot?.rules ?? []).filter(
      (rule) =>
        !query ||
        [
          rule.name,
          rule.pattern,
          operatorNames[rule.operator],
          sources.find((source) => source.id === rule.source_id)?.name,
          catalog.categories.find((category) => category.id === rule.category_id)?.name,
          ...catalog.labels
            .filter((label) => rule.label_ids.includes(label.id))
            .map((label) => label.name),
          rule.mark_transfer ? 'Internal transfer' : '',
        ].some((value) => value?.toLowerCase().includes(query)),
    ),
  );
  let error = $state('');
  let loading = $state(true);
  let busy = $state(false);
  let editing = $state<LabelRule | null>(null);
  let creating = $state(false);
  let draft = $state<HistoryRuleSuggestion | null>(null);
  const editorOpen = $derived(creating || editing !== null || draft !== null);
  let suggestions = $state<HistoryRuleSuggestion[] | null>(null);
  let scanning = $state(false);
  let scanRequest = 0;
  let scanError = $state('');
  let scanButton: HTMLButtonElement;
  let editorAnchor = $state<HTMLDivElement>();
  let historyHeading = $state<HTMLHeadingElement>();
  let returnTo: HTMLButtonElement | null = null;
  let retry = $state(0);
  let deletion = $state<string | null>(null);
  let review = $state<{
    rule: RuleLink;
    data: {
      affected_entries: number;
      token: string;
      transfers: TransferImpact;
      examples: {
        mark_transfer: boolean;
        entry: RuleExample;
        category_id: string | null;
        label_ids: string[];
      }[];
    };
  } | null>(null);
  $effect(() => {
    void retry;
    let active = true;
    loading = true;
    error = '';
    api<RuleSnapshot>('/rules')
      .then((result) => {
        if (active) snapshot = result;
      })
      .catch((cause) => {
        if (active) {
          snapshot = null;
          if (cause instanceof ApiError && cause.status === 401) onunauthorized();
          error = cause instanceof Error ? cause.message : 'Could not load rules.';
        }
      })
      .finally(() => {
        if (active) loading = false;
      });
    return () => {
      active = false;
    };
  });
  onDestroy(() => {
    scanRequest++;
  });
  function setBusy(value: boolean) {
    busy = value;
    onbusy(value);
  }
  async function changed(notice = 'Rule saved. Existing entries stay unchanged.') {
    review = null;
    scanRequest++;
    scanning = false;
    suggestions = null;
    scanError = '';
    retry++;
    await onchanged(notice);
  }
  async function findSuggestions() {
    if (busy || scanning) return;
    const request = ++scanRequest;
    scanning = true;
    suggestions = null;
    scanError = '';
    try {
      const result = await api<HistoryRuleSuggestion[]>('/rules/history-suggestions');
      if (request === scanRequest) suggestions = result;
    } catch (cause) {
      if (request !== scanRequest) return;
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      scanError = cause instanceof Error ? cause.message : 'Could not find rule suggestions.';
    } finally {
      if (request === scanRequest) scanning = false;
    }
  }
  async function editDraft(suggestion: HistoryRuleSuggestion, trigger: HTMLButtonElement) {
    editing = null;
    creating = false;
    review = null;
    draft = suggestion;
    returnTo = trigger;
    await tick();
    editorAnchor?.focus();
  }
  function closeEditor() {
    creating = false;
    editing = null;
    draft = null;
    restoreSuggestionFocus();
  }
  function restoreSuggestionFocus() {
    const trigger = returnTo;
    returnTo = null;
    if (trigger) void tick().then(() => (trigger.isConnected ? trigger : scanButton)?.focus());
  }
  async function toggle(rule: LabelRule) {
    setBusy(true);
    error = '';
    try {
      await api(`/rules/${rule.id}`, 'PUT', {
        name: rule.name,
        operator: rule.operator,
        pattern: rule.pattern,
        source_id: rule.source_id,
        category_id: rule.category_id,
        label_ids: rule.label_ids,
        mark_transfer: rule.mark_transfer,
        enabled: !rule.enabled,
        revision: rule.revision,
      });
      await changed(rule.enabled ? 'Rule paused.' : 'Rule enabled.');
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not update the rule.';
    } finally {
      setBusy(false);
    }
  }
  async function remove(rule: LabelRule) {
    setBusy(true);
    error = '';
    try {
      await api(`/rules/${rule.id}`, 'DELETE', { revision: rule.revision });
      deletion = null;
      await changed('Rule deleted. Existing entries stay unchanged.');
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not delete rule.';
    } finally {
      setBusy(false);
    }
  }
  async function previewHistory(rule: RuleLink, trigger?: HTMLButtonElement) {
    setBusy(true);
    error = '';
    try {
      review = { rule, data: await api(`/rules/${rule.id}/apply-preview`) };
      returnTo = trigger ?? null;
      if (trigger) {
        await tick();
        historyHeading?.focus();
      }
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not preview history.';
    } finally {
      setBusy(false);
    }
  }
  async function applyHistory() {
    if (!review) return;
    setBusy(true);
    error = '';
    try {
      await api(`/rules/${review.rule.id}/apply`, 'POST', { token: review.data.token });
      review = null;
      await changed('Rule applied to the reviewed existing entries.');
    } catch (cause) {
      review = null;
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error =
        cause instanceof Error ? cause.message : 'Could not apply rule. Preview history again.';
    } finally {
      setBusy(false);
      restoreSuggestionFocus();
    }
  }
</script>

<section aria-label="Labeling rules" class="rules-manager">
  <div class="section-heading">
    <h2>Saved rules</h2>
    <div class="rule-heading-actions">
      <button
        class="button"
        disabled={busy || scanning || draft !== null || review !== null}
        bind:this={scanButton}
        onclick={findSuggestions}
      >
        {scanError ? 'Retry rule suggestions' : 'Find rule suggestions'}
      </button>
      <button
        class="button primary"
        disabled={busy || scanning}
        onclick={() => {
          creating = true;
          editing = null;
          review = null;
          draft = null;
          returnTo = null;
        }}
      >
        + New rule
      </button>
    </div>
  </div>
  <p class="muted">
    Local description rules suggest categories and labels. Your choices take precedence.
  </p>
  {#if error}<p class="error" role="alert">
      {error} <button class="button quiet" onclick={() => retry++}>Reload rules</button>
    </p>{/if}
  {#if scanning}<p role="status">Finding rule suggestions…</p>{/if}
  {#if scanError}<p class="error" role="alert">{scanError}</p>{/if}
  {#if suggestions}
    <HistoryRuleSuggestions
      {catalog}
      {suggestions}
      disabled={busy || editorOpen || review !== null}
      onedit={editDraft}
      onpreview={previewHistory}
    />
  {/if}
  {#if editorOpen}
    {#key editing?.id ?? draft ?? 'new'}
      <div bind:this={editorAnchor} tabindex="-1">
        <RuleEditor
          {catalog}
          {sources}
          {oncatalogchanged}
          initial={editing}
          seed={draft
            ? {
                description: draft.pattern,
                operator: draft.operator,
                source_id: draft.source_id,
                category_id: draft.category_id,
                label_ids: [],
              }
            : null}
          historySuggestion={draft !== null}
          onbusy={setBusy}
          {onunauthorized}
          onsaved={() => changed()}
          onclose={closeEditor}
        />
      </div>
    {/key}
  {/if}
  <div class="library-search">
    <input type="search" aria-label="Search rules" placeholder="Search rules" bind:value={search} />
    {#if search}<button class="button quiet" onclick={() => (search = '')}>
        Clear search
      </button>{/if}
  </div>
  {#if loading}<p role="status">Loading rules…</p>{:else if snapshot}
    {#if query && !visibleRules.length}<p class="muted" role="status">No matching rules.</p>
    {:else if !snapshot.rules.length}<p class="muted">
        No rules yet. {#if !suggestions && !scanning && !scanError}{copy.noRules}{/if} Start with a description
        you recognize.
      </p>{/if}
    <ul class="rule-list">
      {#each visibleRules as rule (rule.id)}<li>
          <div>
            <strong>{rule.name}</strong>
            <p class="muted">
              Description {operatorNames[rule.operator]} “{rule.pattern}”{rule.source_id
                ? ` · ${sources.find((s) => s.id === rule.source_id)?.name ?? 'Source restricted'}`
                : ''}
            </p>
            <div class="classification-line">
              {#if rule.mark_transfer}<strong>
                  Internal transfer
                </strong>{/if}{#if rule.category_id}<span>
                  {catalog.categories.find((c) => c.id === rule.category_id)?.name ??
                    'Category unavailable'}
                </span>{/if}{#each catalog.labels.filter( (l) => rule.label_ids.includes(l.id) ) as item (item.id)}<LabelChip
                  {item}
                />{/each}
            </div>
            {#if rule.pause_reason}<p class="muted">Paused: {rule.pause_reason}</p>{/if}
          </div>
          <div class="classification-actions">
            <label class="setup-choice">
              <input
                type="checkbox"
                checked={rule.enabled}
                disabled={busy || scanning}
                onchange={() => toggle(rule)}
              />{rule.enabled ? 'Enabled' : 'Paused'}<span class="sr-only"> {rule.name}</span>
            </label><button
              class="button quiet"
              disabled={busy || scanning}
              onclick={() => {
                editing = rule;
                creating = false;
                review = null;
                draft = null;
                returnTo = null;
              }}
            >
              Edit<span class="sr-only"> {rule.name}</span>
            </button><button
              class="button quiet"
              disabled={busy || scanning || editorOpen || !rule.enabled}
              onclick={(event) => previewHistory(rule, event.currentTarget)}
            >
              Preview history<span class="sr-only"> {rule.name}</span>
            </button><button
              class="button quiet"
              disabled={busy || scanning}
              onclick={() => (deletion = deletion === rule.id ? null : rule.id)}
            >
              Delete<span class="sr-only"> {rule.name}</span>
            </button>
          </div>
          {#if deletion === rule.id}<div class="rule-confirmation">
              <p>Delete “{rule.name}”? Existing entry classifications will stay unchanged.</p>
              <button
                class="button destructive"
                disabled={busy || scanning}
                onclick={() => remove(rule)}
              >
                Delete rule
              </button><button class="button" disabled={busy} onclick={() => (deletion = null)}>
                Cancel
              </button>
            </div>{/if}
        </li>{/each}
    </ul>
  {/if}
  {#if review}{@const impact = review.data.transfers}
    <section class="rule-editor" aria-label="Apply rule to history">
      <h3 bind:this={historyHeading} tabindex="-1">{review.rule.name} · existing entries</h3>
      <p>
        {review.data.affected_entries} entries would change across all recorded history. Only Uncategorized
        entries receive a category; existing categories and labels are preserved. Missing labels are added.
      </p>
      {#if impact.affected_entries || impact.blocked || impact.already_correct}
        <TransferImpactView {impact} />
        <p class="muted">
          Marked entries stay in Ledger and leave recorded totals and Budget. Reverse using Remove
          transfer status in Ledger.
        </p>
      {/if}
      {#each review.data.examples as change (change.entry.id)}<div class="rule-example">
          <div>
            <span>{change.entry.description} · {dateLabel(change.entry.date)}</span>
            <p class="muted">
              {#if change.mark_transfer}Mark as internal transfer ·
              {/if}{change.category_id
                ? `Category → ${catalog.categories.find((c) => c.id === change.category_id)?.name ?? 'Unavailable'}`
                : 'Keep existing category'}{change.label_ids.length
                ? ` · Add labels: ${change.label_ids.map((id) => catalog.labels.find((l) => l.id === id)?.name ?? 'Unavailable').join(', ')}`
                : ''}
            </p>
          </div>
          <span>
            {money(change.entry.amount_cents, true)}
          </span>
        </div>{/each}
      <p class="muted">
        Showing up to 10 entries. The full affected set is rechecked before applying.
      </p>
      <div class="classification-actions">
        <button
          class="button primary"
          disabled={busy || scanning || !review.data.affected_entries}
          onclick={applyHistory}
        >
          Apply to {review.data.affected_entries} existing entries
        </button><button
          class="button"
          disabled={busy}
          onclick={() => {
            review = null;
            restoreSuggestionFocus();
          }}
        >
          Cancel
        </button>
      </div>
    </section>{/if}
</section>

<style>
  .library-search {
    display: flex;
    flex-wrap: wrap;
    gap: 0.4rem;
    margin-block: 0.5rem;
  }
  .library-search input {
    flex: 1;
    min-width: 10rem;
  }
  .rule-heading-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
</style>
