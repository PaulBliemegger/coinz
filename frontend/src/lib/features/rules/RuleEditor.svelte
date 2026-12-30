<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { dateLabel } from '#lib/regional.ts';
  import { onMount } from 'svelte';
  import { api, ApiError, type Source } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  import ClassificationEditor from '#lib/features/classification/ClassificationEditor.svelte';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import {
    operatorNames,
    type LabelRule,
    type RuleDefinition,
    type RuleMatchPreview,
    type RuleOperator,
    type RuleSeed,
  } from './types.ts';
  let {
    catalog,
    sources,
    initial = null,
    seed = null,
    historySuggestion = false,
    requirePreview = false,
    oncatalogchanged,
    onsaved,
    onclose,
    onbusy = () => {},
    onunauthorized = () => {},
  }: {
    catalog: ClassificationCatalog;
    sources: Source[];
    initial?: LabelRule | null;
    seed?: RuleSeed | null;
    historySuggestion?: boolean;
    requirePreview?: boolean;
    oncatalogchanged: () => Promise<void>;
    onsaved: () => Promise<void>;
    onclose: () => void;
    onbusy?: (busy: boolean) => void;
    onunauthorized?: () => void;
  } = $props();
  const formId = $props.id();
  let name = $state('');
  let pattern = $state('');
  let operator = $state<RuleOperator>('contains');
  let categoryId = $state('');
  let labelIds = $state<string[]>([]);
  let sourceId = $state('');
  let transfer = $state(false);
  let enabled = $state(true);
  let pending = $state<'preview' | 'save' | null>(null);
  let classificationBusy = $state(false);
  const locked = $derived(pending !== null || classificationBusy);
  const ready = $derived(
    Boolean(name.trim() && pattern.trim() && (transfer || categoryId || labelIds.length)),
  );
  const category = $derived(catalog.categories.find((item) => item.id === categoryId) ?? null);
  const labels = $derived(catalog.labels.filter((item) => labelIds.includes(item.id)));
  let error = $state('');
  let preview = $state<RuleMatchPreview | null>(null);
  const previewExamples = $derived(
    historySuggestion ? (preview?.uncategorized_examples ?? []) : (preview?.examples ?? []),
  );
  const definition: RuleDefinition = $derived({
    name,
    operator,
    pattern,
    category_id: categoryId || null,
    label_ids: labelIds,
    mark_transfer: transfer,
    source_id: sourceId || null,
    enabled,
    revision: initial?.revision,
  });
  const previewKey = $derived(JSON.stringify(definition));
  let shownKey = $state('');
  const canSave = $derived(ready && (!requirePreview || (!!preview && shownKey === previewKey)));
  onMount(() => {
    name =
      initial?.name ??
      Array.from(seed?.description ?? '')
        .slice(0, 60)
        .join('');
    pattern = initial?.pattern ?? seed?.description ?? '';
    operator = initial?.operator ?? seed?.operator ?? (seed ? 'equals' : 'contains');
    categoryId = initial?.category_id ?? seed?.category_id ?? '';
    labelIds = [...(initial?.label_ids ?? seed?.label_ids ?? [])];
    sourceId = initial?.source_id ?? seed?.source_id ?? '';
    transfer = initial?.mark_transfer ?? seed?.mark_transfer ?? false;
    enabled = initial?.enabled ?? true;
  });
  async function classify(change: ClassificationChange) {
    if (change.action === 'set_category') categoryId = change.category_id ?? '';
    else if (change.action === 'add_labels')
      labelIds = [...new Set([...labelIds, ...change.label_ids])];
    else labelIds = labelIds.filter((id) => !change.label_ids.includes(id));
  }

  async function showPreview() {
    if (locked || !ready) return;
    pending = 'preview';
    onbusy(true);
    error = '';
    const key = previewKey;
    preview = null;
    try {
      preview = await api('/rules/preview', 'POST', definition);
      shownKey = key;
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not preview this rule.';
    } finally {
      pending = null;
      onbusy(false);
    }
  }

  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (locked || !canSave) return;
    pending = 'save';
    onbusy(true);
    error = '';
    try {
      await api(initial ? `/rules/${initial.id}` : '/rules', initial ? 'PUT' : 'POST', definition);
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not save this rule.';
      return;
    } finally {
      pending = null;
      onbusy(false);
    }
    onclose();
    await onsaved();
  }
</script>

<section class="rule-editor" aria-label={initial ? 'Edit rule' : 'New rule'}>
  <h2>{initial ? 'Edit rule' : 'New rule'}</h2>
  {#if initial?.pause_reason}<p class="rule-conflict">{initial.pause_reason}</p>{/if}
  <form onsubmit={save}>
    <div class="rule-identity">
      <label>
        Rule name<input
          placeholder={copy.rule}
          bind:value={name}
          required
          maxlength="60"
          disabled={locked}
        />
      </label>
      <div>
        <label>
          Rule status<select
            bind:value={enabled}
            disabled={locked}
            aria-describedby={`${formId}-status-help`}
          >
            <option value={true}>Active</option>
            <option value={false}>Paused</option>
          </select>
        </label>
        <p id={`${formId}-status-help`} class="muted rule-help">Controls future suggestions.</p>
      </div>
    </div>

    <fieldset class="rule-fields" disabled={locked}>
      <legend>Match transactions</legend>
      <div class="rule-condition">
        <label>
          Match condition<select bind:value={operator}>
            {#each Object.entries(operatorNames) as [value, label] (value)}
              <option {value}>{label}</option>
            {/each}
          </select>
        </label>
        <label>
          Description text to match<input bind:value={pattern} required maxlength="200" />
        </label>
      </div>
      {#if sources.length}
        <label>
          Source<select bind:value={sourceId}>
            <option value="">All sources and manual entries</option>
            {#each sources as source (source.id)}
              <option value={source.id}>{source.name}</option>
            {/each}
          </select>
        </label>
      {/if}
    </fieldset>

    <fieldset class="rule-fields">
      <legend>Apply to matches</legend>
      <label class="setup-choice">
        <input type="checkbox" disabled={locked} bind:checked={transfer} />Suggest internal transfer
      </label>
      {#if transfer}<p class="muted">
          Confirm each transfer during import to exclude it from income, spending and Budget. Use
          Preview history separately for recorded entries.
        </p>{/if}
      <ClassificationEditor
        {catalog}
        {category}
        {labels}
        categoryFallback="Leave category unchanged"
        labelSearch
        retainedCategoryId={initial?.category_id ?? seed?.category_id ?? undefined}
        retainedLabelIds={initial?.label_ids ?? seed?.label_ids ?? []}
        name="this rule"
        idPrefix={formId}
        disabled={pending !== null}
        onchange={classify}
        {oncatalogchanged}
        onbusy={(value) => {
          classificationBusy = value;
          onbusy(value);
        }}
      />
    </fieldset>

    <div class="rule-preview-action">
      <button type="button" class="button" disabled={locked || !ready} onclick={showPreview}>
        {pending === 'preview' ? 'Finding matches…' : 'Preview matching entries'}
      </button>
    </div>
    {#if preview && shownKey === previewKey}
      <section class="rule-preview" aria-label="Matching entries">
        <p role="status">
          {preview.match_count} matching {preview.match_count === 1
            ? 'entry'
            : 'entries'}{!historySuggestion && preview.match_count > previewExamples.length
            ? ` · showing ${preview.examples.length}`
            : ''}
        </p>
        {#if historySuggestion}
          <p>
            {preview.uncategorized_count} uncategorized {preview.uncategorized_count === 1
              ? 'entry'
              : 'entries'}{preview.uncategorized_count > previewExamples.length
              ? ` · showing ${previewExamples.length}`
              : ''}
          </p>
        {/if}
        {#each previewExamples as entry (entry.id)}
          <div class="rule-example">
            <span>{entry.description}<small class="muted"> · {dateLabel(entry.date)}</small></span>
            <span>{money(entry.amount_cents, true)}</span>
          </div>
        {/each}
      </section>
    {/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="rule-buttons">
      <button type="button" class="button" disabled={locked} onclick={onclose}>Cancel</button>
      <button class="button primary" disabled={locked || !canSave}>
        {pending === 'save' ? 'Saving…' : 'Save rule'}
      </button>
    </div>
  </form>
</section>

<style>
  .rule-editor {
    max-width: 42rem;
  }
  .rule-editor h2 {
    margin: 0 0 1.2rem;
  }
  form {
    display: grid;
    gap: 1.2rem;
  }
  .rule-identity,
  .rule-condition {
    display: grid;
    grid-template-columns: minmax(0, 2fr) minmax(7rem, 1fr);
    gap: 0.75rem;
    align-items: start;
  }
  .rule-condition {
    grid-template-columns: minmax(0, 1fr) minmax(0, 2fr);
  }
  .rule-fields {
    display: grid;
    gap: 0.75rem;
    min-width: 0;
    margin: 0;
    padding: 0;
    border: 0;
  }
  .rule-fields legend {
    padding: 0;
    margin-bottom: 0.35rem;
    font-weight: 600;
  }
  .rule-fields :global(.classification-editor) {
    margin-top: 0;
  }
  .rule-fields :global(.classification-picker) {
    border: 0;
    border-top: 1px solid var(--line);
    border-radius: 0;
    padding: 0.65rem 0 0;
  }
  .rule-preview-action {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.5rem 1rem;
  }
  .rule-help {
    margin: 0.3rem 0 0;
    font-size: 0.875rem;
  }
  .rule-buttons {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 0.5rem;
  }
  @media (max-width: 470px) {
    .rule-condition {
      grid-template-columns: 1fr;
    }
  }
</style>
