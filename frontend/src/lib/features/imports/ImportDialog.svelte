<script lang="ts">
  import { onMount, tick } from 'svelte';
  import { resolve } from '$app/paths';
  import {
    api,
    ApiError,
    type Source,
    type ImportRow,
    type ImportOutcome,
    type ImportProfile,
    type CsvSample,
  } from '#lib/api.ts';
  import type { RuleSuggestions } from '#lib/features/rules/types.ts';
  import { money } from '#lib/money.ts';
  import ImportPatterns from './ImportPatterns.svelte';
  import { importPatterns, type ImportPattern } from './patterns.ts';
  import ImportMapping from './ImportMapping.svelte';
  import ImportReviewRow from './ImportReviewRow.svelte';
  import { descriptionHeaders } from './layout.ts';
  import { importSelection } from './selection.ts';
  import type {
    ClassificationCatalog,
    ClassificationChange,
  } from '#lib/features/classification/types.ts';
  import {
    mergeRuleSuggestions,
    updateClassificationDraft,
    selectedClassificationDrafts,
    type ImportClassificationDraft,
  } from './classification.ts';
  import { duplicateExplanation } from './duplicate-explanation.ts';

  let {
    sources,
    catalog,
    oncatalogchanged,
    initialSource,
    restoreEntries = false,
    onclose,
    onimported,
  }: {
    sources: Source[];
    catalog: ClassificationCatalog;
    oncatalogchanged: () => Promise<void>;
    initialSource: string;
    restoreEntries?: boolean;
    onclose: () => void;
    onimported: (result: ImportOutcome, source: string) => Promise<void>;
  } = $props();
  const formId = $props.id();
  const fileStage = $derived(restoreEntries ? 'Entry CSV' : 'File & profile');
  let nativeFile = $state(false);
  let fileInput = $state<HTMLInputElement>();
  let previewHeading = $state<HTMLHeadingElement>();
  let choices = $state<Source[]>([]);
  let sourceId = $state('');
  let sourceName = $state('');
  let newSource = $state(false);
  let file = $state<File | null>(null);
  let csv = $state('');
  let rows = $state<ImportRow[] | null>(null);
  let decisions = $state<Record<number, string>>({});
  let profiles = $state<ImportProfile[]>([]);
  let profileId = $state('');
  let mapping = $state(false);
  let mappingSaving = $state(false);
  let rulesRevision = $state(0);
  let suggestionRecords = $state<number[]>([]);
  let failedSuggestions = $state<number[]>([]);
  let reviewGeneration = 0;
  const suggestionRequests: Record<number, number> = {};
  let classifications = $state<Record<number, ImportClassificationDraft>>({});
  let discardedClassifications = $state<Record<number, boolean>>({});
  let classificationRecords = $state<number[]>([]);
  let bulkAction = $state('');
  let patternStatus = $state('');
  let patternBusy = $state(false);
  let patternStatusElement = $state<HTMLElement>();
  let bulkCategory = $state('');
  let bulkLabels = $state<string[]>([]);
  let descriptions = $state<Record<number, string>>({});
  let discardedDescriptions = $state<Record<number, string>>({});
  let viewingFile = $state(false);
  let reviewed = $state<{
    file: File | null;
    csv: string;
    source: string;
    profile: string;
    revision?: number;
    idMapped: boolean;
  }>();
  let savedProfileName = $state('');
  let commitUncertain = $state(false);
  let confirmedReceipt = $state<ImportOutcome | null>(null);
  let loadingProfiles = $state(true);
  let readingFile = $state(false);
  let checkingFile = $state(false);
  let matchedProfiles = $state<string[]>([]);
  let compatibilityError = $state('');
  let profileChosen = false;
  const profile = $derived(profiles.find((p) => p.id === profileId) ?? null);
  const canResume = $derived(
    reviewed &&
      file === reviewed.file &&
      sourceId === reviewed.source &&
      profileId === reviewed.profile &&
      profile?.revision === reviewed.revision,
  );
  const reviewing = $derived(rows !== null && !mapping && !viewingFile);
  const allKnown = $derived(!!rows?.length && rows.every((row) => row.status === 'known'));
  const compatible = $derived(profile !== null && matchedProfiles.includes(profile.id));
  const displayRows = $derived(
    (rows ?? []).map((row) => ({
      ...row,
      description: descriptions[row.record] ?? row.description,
      description_error:
        descriptions[row.record] ||
        row.status === 'known' ||
        decisions[row.record]?.startsWith('match:')
          ? null
          : row.description_error,
    })),
  );
  let busy = $state(false);
  let error = $state('');
  const working = $derived(
    busy ||
      mappingSaving ||
      patternBusy ||
      classificationRecords.length > 0 ||
      suggestionRecords.length > 0,
  );
  let selected = $state<number[]>([]);
  let editingRecords = $state<number[]>([]);
  function setClassificationBusy(record: number, value: boolean) {
    classificationRecords = value
      ? [...new Set([...classificationRecords, record])]
      : classificationRecords.filter((id) => id !== record);
  }
  async function editClassification(record: number, change: ClassificationChange) {
    classifications = {
      ...classifications,
      [record]: updateClassificationDraft(classifications[record], change),
    };
  }
  function bulkClassify(event: SubmitEvent) {
    event.preventDefault();
    const change: ClassificationChange =
      bulkAction === 'set_category'
        ? { action: 'set_category', category_id: bulkCategory || null }
        : {
            action: bulkAction === 'add_labels' ? 'add_labels' : 'remove_labels',
            label_ids: bulkLabels,
          };
    const next = { ...classifications };
    for (const row of selection.additions)
      next[row.record] = updateClassificationDraft(next[row.record], change);
    classifications = next;
    bulkAction = '';
    bulkLabels = [];
  }
  async function applyPattern(pattern: ImportPattern, categoryId: string) {
    const next = { ...classifications };
    for (const row of pattern.rows) {
      next[row.record] = {
        ...updateClassificationDraft(next[row.record], {
          action: 'set_category',
          category_id: categoryId,
        }),
        rule_pattern: pattern.phrase,
      };
    }
    classifications = next;
    patternStatus = `Category applied to ${pattern.rows.length} entries matching “${pattern.phrase}”.`;
    await tick();
    patternStatusElement?.focus();
  }
  function setEditing(record: number, editing: boolean) {
    editingRecords = editing
      ? [...new Set([...editingRecords, record])]
      : editingRecords.filter((id) => id !== record);
  }
  const selection = $derived(importSelection(displayRows, selected, decisions));
  const patterns = $derived(nativeFile ? [] : importPatterns(selection.additions, classifications));
  const ruleConflicts = $derived(
    selection.additions.filter(
      (row) => row.rule_suggestions?.conflict && !classifications[row.record]?.category_confirmed,
    ),
  );
  const duplicateRows = $derived(displayRows.filter((row) => row.status === 'review'));
  const undecidedCount = $derived(duplicateRows.filter((row) => !decisions[row.record]).length);
  const excludedRows = $derived(
    displayRows.filter((row) => row.status === 'invalid' || row.status === 'conflict'),
  );
  const allExcluded = $derived(!!rows?.length && excludedRows.length === rows.length);
  const rowsToFix = $derived(
    displayRows.filter((row) => row.status === 'new' && !!row.description_error),
  );
  const readyRows = $derived(
    displayRows.filter((row) => row.status === 'new' && !row.description_error),
  );
  const knownRows = $derived(displayRows.filter((row) => row.status === 'known'));
  const eligible = $derived([
    ...readyRows,
    ...duplicateRows.filter((row) => decisions[row.record] === 'keep' && !row.description_error),
  ]);
  $effect(() => {
    const selectedFile = file;
    const savedProfiles = profiles;
    matchedProfiles = [];
    compatibilityError = '';
    if (!selectedFile || nativeFile || readingFile || loadingProfiles || !savedProfiles.length) {
      checkingFile = false;
      return;
    }
    let active = true;
    checkingFile = true;
    void checkProfiles(selectedFile, savedProfiles, () => active);
    return () => {
      active = false;
    };
  });

  async function checkProfiles(
    selectedFile: File,
    savedProfiles: ImportProfile[],
    isActive: () => boolean,
  ) {
    try {
      if (selectedFile.size > 256 * 1024) throw new Error('CSV files must be at most 256 KiB.');
      const text = new TextDecoder('utf-8', { fatal: true }).decode(
        await selectedFile.arrayBuffer(),
      );
      if (!isActive()) return;
      const delimiters = [...new Set(savedProfiles.map((item) => item.layout.delimiter))];
      const samples = await Promise.allSettled(
        delimiters.map(async (delimiter) => {
          const sample = await api<CsvSample>('/imports/sample', 'POST', { csv: text, delimiter });
          return [delimiter, sample.headers] as const;
        }),
      );
      if (!isActive()) return;
      const checkedHeaders = Object.fromEntries(
        samples.flatMap((sample) => (sample.status === 'fulfilled' ? [sample.value] : [])),
      );
      const matches = savedProfiles.filter(({ layout }) => {
        const headers = checkedHeaders[layout.delimiter];
        const required = [
          layout.date,
          layout.amount,
          ...descriptionHeaders(layout),
          layout.external_id,
        ];
        return (
          headers &&
          required.every(
            (header) => !header || headers.filter((value) => value === header).length === 1,
          )
        );
      });
      matchedProfiles = matches.map(({ id }) => id);
      if (!profileChosen) profileId = matches.length === 1 ? matches[0].id : '';
    } catch (cause) {
      if (isActive())
        compatibilityError =
          cause instanceof Error ? cause.message : 'Could not check file headers.';
    } finally {
      if (isActive()) checkingFile = false;
    }
  }

  function chooseProfile(id: string) {
    profileChosen = true;
    profileId = id;
  }
  function select(record: number, checked: boolean) {
    selected = checked
      ? [...new Set([...selected, record])]
      : selected.filter((id) => id !== record);
  }
  function decide(record: number, choice: string) {
    decisions = { ...decisions, [record]: choice };
    if (choice.startsWith('match:') && descriptions[record] !== undefined) {
      discardedDescriptions = { ...discardedDescriptions, [record]: descriptions[record] };
      const remaining = { ...descriptions };
      delete remaining[record];
      descriptions = remaining;
    }
    if (choice.startsWith('match:') && classifications[record]) {
      discardedClassifications = { ...discardedClassifications, [record]: true };
      const next = { ...classifications };
      delete next[record];
      classifications = next;
    }
    if (choice === 'keep') {
      const plan = rows?.find((row) => row.record === record)?.rule_suggestions;
      if (plan?.matched_rules.length)
        classifications = {
          ...classifications,
          [record]: mergeRuleSuggestions(plan, classifications[record]),
        };
    }
    select(record, choice === 'keep');
  }
  onMount(() => {
    choices = [...sources];
    sourceId = initialSource;
    fileInput?.focus();
    if (restoreEntries) loadingProfiles = false;
    else void loadProfiles();
  });

  async function loadProfiles() {
    error = '';
    loadingProfiles = true;
    try {
      profiles = await api<ImportProfile[]>('/imports/profiles');
    } catch (cause) {
      fail(cause);
    } finally {
      loadingProfiles = false;
    }
  }
  async function editDescription(record: number, value: string) {
    descriptions = { ...descriptions, [record]: value.trim() };
    const request = (suggestionRequests[record] ?? 0) + 1;
    suggestionRequests[record] = request;
    const generation = reviewGeneration;
    suggestionRecords = [...new Set([...suggestionRecords, record])];
    failedSuggestions = failedSuggestions.filter((id) => id !== record);
    try {
      const plan = await api<RuleSuggestions>('/rules/suggest', 'POST', {
        description: value.trim(),
        source_id: nativeFile ? null : sourceId || null,
      });
      if (generation !== reviewGeneration || suggestionRequests[record] !== request) return;
      if (plan.revision !== rulesRevision)
        throw new Error('Rules changed. Review the file again before importing.');
      rows =
        rows?.map((row) => (row.record === record ? { ...row, rule_suggestions: plan } : row)) ??
        null;
      if (!decisions[record]?.startsWith('match:'))
        classifications = {
          ...classifications,
          [record]: mergeRuleSuggestions(plan, classifications[record]),
        };
    } catch (cause) {
      if (generation === reviewGeneration) {
        failedSuggestions = [...new Set([...failedSuggestions, record])];
        fail(cause);
      }
    } finally {
      if (suggestionRequests[record] === request)
        suggestionRecords = suggestionRecords.filter((id) => id !== record);
    }
    await tick();
    document.getElementById(`import-description-${record}`)?.focus();
  }
  async function review(chosen: ImportProfile | null) {
    const result = await api<{ rows: ImportRow[]; rules_revision: number }>(
      nativeFile ? '/imports/restore/preview' : '/imports/preview',
      'POST',
      {
        source_id: nativeFile ? null : sourceId || null,
        csv,
        profile_id: chosen?.id,
        profile_revision: chosen?.revision,
      },
    );
    ++reviewGeneration;
    suggestionRecords = [];
    failedSuggestions = [];
    rows = result.rows;
    commitUncertain = false;
    editingRecords = [];
    rulesRevision = result.rules_revision;
    descriptions = {};
    classifications = Object.fromEntries(
      result.rows
        .filter((row) => row.status === 'new' && row.rule_suggestions?.matched_rules.length)
        .map((row) => [row.record, mergeRuleSuggestions(row.rule_suggestions!)]),
    );
    discardedClassifications = {};
    bulkAction = '';
    patternStatus = '';
    discardedDescriptions = {};
    decisions = {};
    reviewed = {
      file,
      csv,
      source: sourceId,
      profile: chosen?.id ?? '',
      revision: chosen?.revision,
      idMapped: !!chosen?.layout.external_id,
    };
    viewingFile = false;
    mapping = false;
    selected = result.rows
      .filter((row) => row.status === 'new' && !row.description_error)
      .map((row) => row.record);
    await tick();
    previewHeading?.focus();
  }
  async function backToFile() {
    mapping = false;
    viewingFile = true;
    error = '';
    await tick();
    fileInput?.focus();
  }

  async function resumeReview() {
    if (reviewed) csv = reviewed.csv;
    mapping = false;
    viewingFile = false;
    error = '';
    await tick();
    previewHeading?.focus();
  }

  function confirmNewReview() {
    return (
      !rows ||
      allKnown ||
      window.confirm(
        'Start a new review? This will clear the current review selections and draft edits.',
      )
    );
  }
  function fail(cause: unknown) {
    error = cause instanceof Error ? cause.message : 'Could not import this file.';
  }

  async function createSource(event: SubmitEvent) {
    event.preventDefault();
    busy = true;
    error = '';
    try {
      const result = await api<{ id: string }>('/sources', 'POST', { name: sourceName });
      choices = [
        ...choices,
        { id: result.id, name: sourceName.trim(), latest_transaction_date: null },
      ];
      sourceId = result.id;
      newSource = false;
      sourceName = '';
    } catch (cause) {
      fail(cause);
    } finally {
      busy = false;
    }
  }

  async function chooseFile(chosen: File | null) {
    if (!profileChosen) profileId = '';
    readingFile = chosen !== null;
    file = chosen;
    nativeFile = false;
    error = '';
    if (!chosen) return;
    busy = true;
    try {
      const header = (await chosen.slice(0, 512).text()).split(/\r?\n/, 1)[0];
      if (
        file === chosen &&
        header === 'date,amount,description,category,labels,source,entry_ref,source_ref,origin'
      ) {
        nativeFile = true;
        profileId = '';
        sourceId = '';
        compatibilityError = '';
      } else if (restoreEntries) {
        error = 'Choose an Entry CSV downloaded from Coinz. Use Import CSV for a bank file.';
      }
    } catch (cause) {
      fail(cause);
    } finally {
      readingFile = false;
      busy = false;
    }
  }
  async function preview(event: SubmitEvent) {
    event.preventDefault();
    if (!file || (restoreEntries && !nativeFile)) return;
    if (canResume) {
      await resumeReview();
      return;
    }
    if ((nativeFile || profile) && !confirmNewReview()) return;
    error = '';
    busy = true;
    csv = '';
    try {
      if (file.size > (nativeFile ? 16 * 1024 * 1024 : 256 * 1024))
        throw new Error(
          nativeFile
            ? 'Coinz exports must be at most 16 MiB.'
            : 'CSV files must be at most 256 KiB.',
        );
      csv = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
      if (nativeFile || profile) await review(profile);
      else mapping = true;
    } catch (cause) {
      fail(cause);
      if (csv && profile && cause instanceof ApiError && cause.status === 422) mapping = true;
    } finally {
      busy = false;
    }
  }

  async function commit() {
    if (commitUncertain || confirmedReceipt) return;
    busy = true;
    error = '';
    let result: ImportOutcome | undefined;
    try {
      result = await api<ImportOutcome>(
        nativeFile ? '/imports/restore/commit' : '/imports/commit',
        'POST',
        {
          source_id: nativeFile ? null : sourceId || null,
          csv,
          filename: file?.name,
          profile_id: nativeFile ? undefined : profile?.id,
          profile_revision: nativeFile ? undefined : profile?.revision,
          descriptions: Object.fromEntries(
            selection.additions
              .filter((row) => descriptions[row.record] !== undefined)
              .map((row) => [row.record, descriptions[row.record]]),
          ),
          rules_revision: nativeFile ? undefined : rulesRevision,
          classifications: selectedClassificationDrafts(classifications, selection.additions),
          selected_records: selection.records,
          decisions: selection.decisions,
        },
      );
      await onimported(result, sourceId);
    } catch (cause) {
      if (result) {
        confirmedReceipt = result;
        await tick();
        document.getElementById(`${formId}-commit-receipt`)?.focus();
      } else if (!(cause instanceof ApiError) || cause.status === 0 || cause.status >= 500) {
        commitUncertain = true;
        await tick();
        document.getElementById(`${formId}-commit-uncertain`)?.focus();
      } else fail(cause);
    } finally {
      busy = false;
    }
  }
</script>

<section aria-labelledby="import-title" class="import-workspace">
  <div class="dialog-heading">
    <div>
      <p class="eyebrow">TRANSACTIONS</p>
      <h1 id="import-title">{restoreEntries ? 'Restore Entry CSV' : 'Import CSV'}</h1>
    </div>
    <button
      type="button"
      class="button quiet"
      disabled={working}
      onclick={() => {
        if (
          confirmedReceipt ||
          !file ||
          allKnown ||
          window.confirm('Leave import and discard the current file and review?')
        )
          onclose();
      }}
      aria-label="Close import"
    >
      Close
    </button>
  </div>
  {#if confirmedReceipt}
    <div class="notice" role="status" id={`${formId}-commit-receipt`} tabindex="-1">
      <p>Import complete. Open import history to see the saved batch.</p>
      <a class="button" href={resolve('/imports')}>View import history</a>
    </div>
  {:else if error}<p class="error" role="alert">{error}</p>{/if}
  {#snippet stageLabel(number: number, label: string)}
    <span class="stage-number" aria-hidden="true">{number}</span>
    <span>{label}</span>
  {/snippet}
  <ol
    class="stages"
    class:restore-stages={restoreEntries}
    role="list"
    aria-label="Import stages"
    hidden={confirmedReceipt !== null}
  >
    <li aria-current={!mapping && !reviewing ? 'step' : undefined}>
      {#if mapping || reviewing}
        <button type="button" class="stage" disabled={working} onclick={backToFile}>
          {@render stageLabel(1, fileStage)}
        </button>
      {:else}
        <span class="stage">{@render stageLabel(1, fileStage)}</span>
      {/if}
    </li>
    {#if !restoreEntries}
      <li aria-current={mapping ? 'step' : undefined}>
        {#if reviewing && !nativeFile}
          <button type="button" class="stage" disabled={working} onclick={() => (mapping = true)}>
            {@render stageLabel(2, 'Map columns')}
          </button>
        {:else}
          <span class="stage">{@render stageLabel(2, 'Map columns')}</span>
        {/if}
      </li>
    {/if}
    <li aria-current={reviewing ? 'step' : undefined}>
      {#if !reviewing && canResume}
        <button type="button" class="stage" disabled={working} onclick={resumeReview}>
          {@render stageLabel(restoreEntries ? 2 : 3, 'Review entries')}
        </button>
      {:else}
        <span class="stage">{@render stageLabel(restoreEntries ? 2 : 3, 'Review entries')}</span>
      {/if}
    </li>
  </ol>
  {#if !confirmedReceipt && mapping}
    <div class="review-scroll">
      <p class="muted">
        {file?.name} · {nativeFile
          ? 'Saved per-entry sources'
          : (choices.find((source) => source.id === sourceId)?.name ?? 'No source')}
      </p>
      <ImportMapping
        {csv}
        {sourceId}
        {profile}
        onback={backToFile}
        beforeSave={confirmNewReview}
        onbusy={(saving) => (mappingSaving = saving)}
        onsaved={async (saved) => {
          profiles = [...profiles.filter((p) => p.id !== saved.id), saved];
          chooseProfile(saved.id);
          savedProfileName = saved.name;
          await review(saved);
        }}
      />
    </div>
  {:else if !confirmedReceipt && !reviewing}
    {#if restoreEntries}
      <p>Choose the Entry CSV you downloaded from Coinz to review and restore its saved entries.</p>
    {:else}
      <p>
        For a bank CSV, choose a reusable layout or map the Date, Amount and Description columns.
      </p>
    {/if}
    {#if newSource}
      <form onsubmit={createSource}>
        <label>
          New source name<input
            bind:value={sourceName}
            required
            maxlength="80"
            disabled={working}
          />
        </label>
        <div class="import-actions">
          <button class="button" disabled={working}>Create import source</button><button
            type="button"
            class="button quiet"
            disabled={working}
            onclick={() => (newSource = false)}
          >
            Cancel source
          </button>
        </div>
      </form>
    {:else}
      <form onsubmit={preview}>
        <label>
          {restoreEntries ? 'Entry CSV file' : 'CSV file'}<input
            bind:this={fileInput}
            type="file"
            accept=".csv,text/csv"
            required={!file}
            disabled={working}
            onchange={(event) => void chooseFile(event.currentTarget.files?.[0] ?? null)}
          />
        </label>
        {#if file}<p class="muted">Selected file: {file.name}</p>{/if}
        {#if !nativeFile && !restoreEntries}<details>
            <summary>Optional source</summary>
            <label>
              <span id={`${formId}-source`}>Import source</span><select
                aria-labelledby={`${formId}-source`}
                bind:value={sourceId}
                disabled={working}
              >
                <option value="">No source</option>{#each choices as source (source.id)}<option
                    value={source.id}
                  >
                    {source.name}
                  </option>{/each}
              </select>
            </label>
            <button
              type="button"
              class="button quiet"
              disabled={working}
              onclick={() => (newSource = true)}
            >
              + New source
            </button>
          </details>{/if}
        {#if nativeFile}<p class="notice" role="status">
            Coinz export detected. Restore saved categories, labels and sources without a profile.
            Up to 16 MiB and 50,000 entries. Missing names are created; existing setup is retained.
            Matching keeps the existing entry unchanged.
          </p>
        {:else if !restoreEntries}<p class="muted">
            Up to 256 KiB and 1,000 records. Preview first; nothing is added until you confirm.
            Sources are optional metadata and hold no bank balance.
          </p>
          <label>
            <span id={`${formId}-profile`}>Import profile</span><select
              aria-labelledby={`${formId}-profile`}
              value={profileId}
              onchange={(event) => chooseProfile(event.currentTarget.value)}
              disabled={working || loadingProfiles || checkingFile}
            >
              <option value="">Create a new profile</option>
              {#each profiles as item (item.id)}<option value={item.id}>{item.name}</option>{/each}
            </select>
          </label>
          {#if loadingProfiles}<p role="status">Loading profiles…</p>{/if}
          <button
            type="button"
            class="button quiet"
            disabled={working || loadingProfiles}
            onclick={loadProfiles}
          >
            Reload profiles
          </button>
          {#if profile}<p class="muted">
              Date: {profile.layout.date} · Amount: {profile.layout.amount} · Description: {descriptionHeaders(
                profile.layout,
              ).join(' — ')}
            </p>
            <button
              type="button"
              class="button quiet"
              disabled={working || !file}
              onclick={async () => {
                busy = true;
                error = '';
                try {
                  if (!file || file.size > 256 * 1024)
                    throw new Error('CSV files must be at most 256 KiB.');
                  csv = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
                  mapping = true;
                } catch (cause) {
                  fail(cause);
                } finally {
                  busy = false;
                }
              }}
            >
              Check column mapping
            </button>
            <button
              type="button"
              class="button quiet"
              disabled={working}
              onclick={() => chooseProfile('')}
            >
              Create a new profile
            </button>
          {/if}
          {#if file && !checkingFile && matchedProfiles.length > 1}
            <p role="status">
              Matching profiles: {profiles
                .filter(({ id }) => matchedProfiles.includes(id))
                .map(({ name }) => name)
                .join(', ')}. Choose one to review, or create a new profile.
            </p>
          {:else if compatible && !checkingFile}
            <p role="status">
              The selected profile matches these columns. Review entries to check the interpreted
              values.
            </p>
          {/if}
          {#if file && profile && !checkingFile && !compatible && !compatibilityError}
            <p class="error" role="alert">
              This profile does not match the file. Choose another profile or check column mapping.
            </p>
          {/if}
          {#if compatibilityError}<p class="error" role="alert">{compatibilityError}</p>{/if}
          <p class="muted">
            Saved mappings are checked against this file before review. Saved profiles and sources
            remain if you cancel.
          </p>
        {/if}
        <button
          class="button primary"
          disabled={working ||
            (restoreEntries && !nativeFile) ||
            (!nativeFile &&
              (loadingProfiles ||
                checkingFile ||
                (!canResume && profile !== null && !compatible))) ||
            !file}
        >
          {busy || checkingFile
            ? 'Reading…'
            : canResume
              ? 'Return to review'
              : restoreEntries || nativeFile || profile
                ? 'Review entries'
                : 'Map columns'}
        </button>
      </form>
    {/if}
  {/if}
  {#if rows && !confirmedReceipt}
    <div class="review-body" hidden={!reviewing}>
      <div class="review-scroll">
        <h3 bind:this={previewHeading} tabindex="-1">Review {rows.length} entries</h3>
        <p class="muted">
          {file?.name} · {nativeFile
            ? 'Saved per-entry sources'
            : (choices.find((source) => source.id === sourceId)?.name ?? 'No source')}
        </p>
        {#if !allKnown}<p class="review-summary">
            {eligible.length} eligible to add · {undecidedCount} possible duplicates left for later ·
            {rowsToFix.length} missing descriptions · {excludedRows.length} excluded
          </p>{/if}
        {#snippet reviewRow(row: ImportRow)}
          <ImportReviewRow
            {row}
            idMapped={reviewed?.idMapped ?? false}
            {catalog}
            {oncatalogchanged}
            classification={classifications[row.record]}
            discardedClassification={discardedClassifications[row.record]}
            onclassification={(change) => editClassification(row.record, change)}
            onclassificationbusy={(value) => setClassificationBusy(row.record, value)}
            draft={descriptions[row.record]}
            discardedDraft={discardedDescriptions[row.record]}
            ondescription={(value) => editDescription(row.record, value)}
            onediting={(editing) => setEditing(row.record, editing)}
            selected={selected.includes(row.record)}
            choice={decisions[row.record] ?? ''}
            busy={busy || patternBusy}
            onselect={(checked) => select(row.record, checked)}
            onchoice={(choice) => decide(row.record, choice)}
          />
        {/snippet}
        {#if duplicateRows.length}
          <section aria-label="Possible duplicates">
            <h3 class="group-heading">Possible duplicates · {duplicateRows.length}</h3>
            <p class="muted">
              {#if undecidedCount}
                {undecidedCount} left for later. Choose an option if you recognize the purchase.
              {:else}
                Every possible duplicate has a decision. You can still change your choices.
              {/if}
            </p>
            {#if !nativeFile && !reviewed?.idMapped}
              <p class="muted">
                CSVs without transaction IDs are supported. If your export has a stable transaction
                ID column, you can select it in Map columns.
              </p>
            {/if}
            {#if duplicateRows[0]}{@render reviewRow(duplicateRows[0])}{/if}
            {#if duplicateRows.length > 1}
              <details class="review-more">
                <summary>Show {duplicateRows.length - 1} more possible duplicates</summary>
                {#each duplicateRows.slice(1) as row (row.record)}{@render reviewRow(row)}{/each}
              </details>
            {/if}
          </section>
        {/if}
        {#if rowsToFix.length}
          <section aria-label="Missing descriptions">
            <h3 class="group-heading">Missing descriptions · {rowsToFix.length}</h3>
            <p class="muted">Add a description here to make an entry eligible.</p>
            {#each rowsToFix as row (row.record)}{@render reviewRow(row)}{/each}
          </section>
        {/if}
        <p bind:this={patternStatusElement} role="status" tabindex="-1" hidden={!patternStatus}>
          {patternStatus}
        </p>
        {#if patterns.length}
          <ImportPatterns
            {patterns}
            {catalog}
            {oncatalogchanged}
            onbusy={(value) => (patternBusy = value)}
            disabled={working || editingRecords.length > 0}
            onapply={applyPattern}
          />
        {/if}
        {#if !allKnown && eligible.length}
          <div class="group-heading select-heading">
            <h3>Additions</h3>
            <label>
              <input
                type="checkbox"
                disabled={working}
                checked={eligible.length > 0 &&
                  eligible.every((row) => selected.includes(row.record))}
                indeterminate={eligible.some((row) => selected.includes(row.record)) &&
                  !eligible.every((row) => selected.includes(row.record))}
                onchange={(event) => {
                  selected = event.currentTarget.checked ? eligible.map((row) => row.record) : [];
                }}
              /> Select all eligible additions
            </label>
          </div>
          {#if selection.additions.length && !nativeFile}
            <section
              class="import-classification-bulk"
              aria-label="Classify selected additions"
              data-entry-controls
            >
              <div class="classification-actions">
                <span class="muted">{selection.additions.length} selected additions</span>
                {#each [['set_category', 'Set category'], ['add_labels', 'Add labels'], ['remove_labels', 'Remove labels']] as [action, label] (action)}
                  <button
                    type="button"
                    class="button quiet"
                    disabled={working}
                    onclick={() => {
                      bulkAction = bulkAction === action ? '' : action;
                      bulkLabels = [];
                    }}
                  >
                    {label}
                  </button>
                {/each}
              </div>
              {#if bulkAction}
                <form class="classification-picker" onsubmit={bulkClassify}>
                  {#if bulkAction === 'set_category'}
                    <label>
                      <span id={`${formId}-bulk-category`}>
                        Category for selected additions
                      </span><select
                        aria-labelledby={`${formId}-bulk-category`}
                        bind:value={bulkCategory}
                        disabled={working}
                      >
                        <option value="">
                          Uncategorized
                        </option>{#each catalog.categories.filter((c) => !c.archived) as item (item.id)}<option
                            value={item.id}
                          >
                            {item.name}
                          </option>{/each}
                      </select>
                    </label>
                  {:else}
                    <fieldset>
                      <legend>
                        {bulkAction === 'add_labels' ? 'Add' : 'Remove'} labels on selected additions
                      </legend>{#each catalog.labels.filter((l) => bulkAction === 'remove_labels' || !l.archived) as item (item.id)}<label
                          class="setup-choice"
                        >
                          <input
                            type="checkbox"
                            value={item.id}
                            bind:group={bulkLabels}
                            disabled={working}
                          />{item.name}
                        </label>{/each}
                    </fieldset>
                  {/if}
                  <div class="classification-actions">
                    <button
                      class="button"
                      disabled={working || (bulkAction !== 'set_category' && !bulkLabels.length)}
                    >
                      Apply to {selection.additions.length} additions
                    </button><button
                      type="button"
                      class="button quiet"
                      disabled={working}
                      onclick={() => (bulkAction = '')}
                    >
                      Cancel
                    </button>
                  </div>
                </form>
              {/if}
            </section>
          {/if}
        {/if}
        {#each readyRows as row (row.record)}{@render reviewRow(row)}{/each}
        {#if allKnown}
          <p class="notice" role="status">
            You’re up to date. All {rows.length} entries in this file are already imported.
            {#if savedProfileName}
              The “{savedProfileName}” profile is saved for next time.{/if}
          </p>
        {:else if allExcluded}
          <p class="review-unavailable" role="status">
            None of the {rows.length} CSV rows can be imported. Go back to check the file or mapping,
            or choose Done to finish.
          </p>
        {:else if !selection.records.length}
          <p class="muted">
            Nothing is selected. {selection.excluded}
            {selection.excluded === 1 ? 'row will' : 'rows will'}
            be left for later if you finish now.
          </p>
        {/if}
        {#if excludedRows.length}
          <section aria-label="Excluded CSV rows">
            <h3 class="group-heading">Excluded · {excludedRows.length}</h3>
            <p class="muted">Check column mapping or correct the CSV and try again.</p>
            {#snippet excludedRow(row: ImportRow)}
              <p class="excluded-row">
                <strong>CSV row {row.record}</strong>{row.description
                  ? ` · ${row.description}`
                  : ''}
                {#if row.error}
                  <span>{row.error}</span>
                {:else}
                  {#each row.duplicate_reasons as reason (reason.kind)}
                    <span>{duplicateExplanation(reason, row, reviewed?.idMapped ?? false)}</span>
                  {/each}
                {/if}
              </p>
            {/snippet}
            {@render excludedRow(excludedRows[0])}
            {#if excludedRows.length > 1}
              <details class="review-more">
                <summary>Show {excludedRows.length - 1} more excluded rows</summary>
                {#each excludedRows.slice(1) as row (row.record)}{@render excludedRow(row)}{/each}
              </details>
            {/if}
          </section>
        {/if}
        {#if knownRows.length}<details class="known">
            <summary>
              {knownRows.length} already imported · excluded
            </summary>{#each knownRows as row (row.record)}{@render reviewRow(row)}{/each}
          </details>{/if}
      </div>
      <div class="import-bottom">
        {#if commitUncertain}
          <div class="notice" role="alert" id={`${formId}-commit-uncertain`} tabindex="-1">
            <p>
              Coinz couldn’t confirm whether the import finished. Your review is still here. Check
              import history before trying again.
            </p>
            <div class="import-actions">
              <a class="button" href={resolve('/imports')} target="_blank" rel="noopener">
                Check import history (new tab)
              </a>
              <button type="button" class="button quiet" onclick={() => (commitUncertain = false)}>
                Continue reviewing
              </button>
            </div>
          </div>
        {/if}
        {#if !allKnown && !allExcluded}
          {#if editingRecords.length}<p role="status">
              Finish or cancel pending description changes before importing.
            </p>{/if}
          {#if ruleConflicts.length}<p class="rule-conflict" role="status">
              Choose a category for {ruleConflicts.length} selected entries with conflicting rules.
            </p>{/if}
          <div class="selected-totals">
            <div>
              <span class="muted">Selected income</span><strong>{money(selection.income)}</strong>
            </div>
            <div>
              <span class="muted">Selected spending</span><strong>
                {money(selection.spending)}
              </strong>
            </div>
          </div>
          <p class="muted" role="status">
            {selection.additions.length} selected · {selection.matches.length} matches · {selection.excluded}
            left for later · {knownRows.length} already imported
          </p>
        {/if}
        <div class="import-actions">
          <button type="button" class="button" disabled={working} onclick={backToFile}>
            {restoreEntries ? 'Back to Entry CSV' : 'Back to file & profile'}
          </button>
          {#if !selection.records.length && !commitUncertain}
            <button
              type="button"
              class="button primary"
              disabled={working || editingRecords.length > 0}
              onclick={onclose}
            >
              {allKnown || allExcluded ? 'Done' : 'Finish without importing'}
            </button>
          {:else}<button
              type="button"
              class="button primary"
              disabled={working ||
                commitUncertain ||
                editingRecords.length > 0 ||
                ruleConflicts.length > 0 ||
                failedSuggestions.some((id) => selection.records.includes(id)) ||
                !selection.records.length}
              onclick={commit}
            >
              {busy
                ? 'Importing…'
                : `Import ${selection.additions.length} entries${selection.matches.length ? ` + ${selection.matches.length} matches` : ''}`}
            </button>{/if}
        </div>
      </div>
    </div>
  {/if}
</section>

<style>
  .import-workspace,
  .import-workspace > form {
    display: grid;
    min-width: 0;
    gap: 1rem;
  }
  .import-workspace > form {
    max-width: 52rem;
  }
  .stages[hidden] {
    display: none;
  }
  .stages {
    display: grid;
    grid-template-columns: repeat(3, minmax(0, 1fr));
    width: min(100%, 37rem);
    list-style: none;
    margin: 0;
    padding: 0.25rem;
    border: 1px solid var(--line);
    border-radius: 0.8rem;
    background: var(--paper);
  }
  .stages li {
    position: relative;
    min-width: 0;
  }
  .restore-stages {
    grid-template-columns: repeat(2, minmax(0, 1fr));
  }
  .stages li + li {
    margin-inline-start: 1.15rem;
  }
  .stages li + li::before {
    content: '';
    position: absolute;
    inset-inline-start: -0.75rem;
    top: 50%;
    width: 0.38rem;
    height: 0.38rem;
    border-block-start: 1.5px solid var(--muted);
    border-inline-end: 1.5px solid var(--muted);
    transform: translateY(-50%) rotate(45deg);
  }
  .stage {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    min-height: 44px;
    padding: 0.4rem 0.55rem;
    text-align: start;
    color: var(--muted);
    background: transparent;
    border: 0;
    border-radius: 0.55rem;
    font: inherit;
    font-size: 0.875rem;
    line-height: 1.25;
  }
  .stage-number {
    display: inline-grid;
    place-items: center;
    flex-shrink: 0;
    width: 1.45rem;
    height: 1.45rem;
    border-radius: 50%;
    border: 1px solid currentColor;
    font-size: 0.75rem;
    font-weight: 600;
  }
  button.stage {
    color: var(--ink);
  }
  button.stage:not(:disabled) span:last-child {
    text-decoration: underline;
    text-underline-offset: 0.18em;
  }
  button.stage:hover:not(:disabled) {
    background: var(--soft);
  }
  .stages [aria-current='step'] .stage {
    color: var(--ink);
    background: var(--soft);
    font-weight: 700;
  }
  .stages [aria-current='step'] .stage-number {
    color: var(--paper);
    background: var(--accent);
    border-color: var(--accent);
  }
  @media (max-width: 520px) {
    .stage {
      flex-direction: column;
      justify-content: center;
      gap: 0.3rem;
      min-height: 70px;
      padding-inline: 0.2rem;
      text-align: center;
    }
  }
  .review-body {
    min-width: 0;
  }
  .review-body:not([hidden]) {
    display: grid;
    gap: 1rem;
  }
  .review-summary {
    margin-top: 0.75rem;
    color: var(--muted);
  }
  .review-unavailable {
    padding: 0.65rem;
    border-radius: 0.5rem;
    background: var(--review-fill);
    color: var(--review-ink);
  }
  .excluded-row {
    border-inline-start: 2px solid var(--line);
    padding-inline-start: 0.65rem;
    margin-block: 0.55rem;
    overflow-wrap: anywhere;
  }
  .excluded-row span {
    display: block;
    color: var(--muted);
  }
  .review-more {
    margin-block: 0.5rem;
  }
  .review-more summary {
    min-height: 44px;
    align-content: center;
    cursor: pointer;
  }
  .review-scroll {
    min-width: 0;
    padding-right: 0.3rem;
  }
  .import-bottom {
    position: sticky;
    bottom: 0;
    z-index: 2;
    background: var(--paper);
    padding-bottom: 0.75rem;
    border-top: 1px solid var(--line);
    padding-top: 1rem;
    display: grid;
    gap: 0.75rem;
  }
  .selected-totals {
    display: flex;
    flex-wrap: wrap;
    gap: 1.5rem;
  }
  .selected-totals strong {
    display: block;
    font-size: 1.3rem;
    font-weight: 500;
    font-variant-numeric: tabular-nums;
  }
  .group-heading {
    margin-top: 1.5rem;
    margin-bottom: 0.75rem;
  }
  .select-heading {
    display: flex;
    align-items: center;
    justify-content: space-between;
    flex-wrap: wrap;
    gap: 0.75rem;
  }
  .select-heading label {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    min-height: 44px;
  }
  input[type='checkbox'] {
    width: 19px;
    min-height: 19px;
    accent-color: var(--accent);
  }
  .known {
    margin: 1rem 0;
  }
  summary {
    min-height: 44px;
  }
  .import-actions {
    display: flex;
    justify-content: flex-end;
    gap: 0.75rem;
    flex-wrap: wrap;
  }
  @media (max-width: 620px) {
    .import-bottom {
      position: static;
    }
    .import-actions > :global(button) {
      flex: 1;
    }
  }
</style>
