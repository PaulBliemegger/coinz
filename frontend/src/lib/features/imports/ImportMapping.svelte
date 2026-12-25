<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { dateLabel, currency } from '#lib/regional.ts';
  import { untrack } from 'svelte';
  import {
    api,
    type CsvSample,
    type ImportLayout,
    type ImportProfile,
    type ImportRow,
  } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  import { descriptionHeaders } from './layout.ts';
  let {
    csv,
    sourceId,
    profile,
    onsaved,
    beforeSave,
    onbusy,
    onback,
  }: {
    csv: string;
    sourceId: string;
    profile: ImportProfile | null;
    beforeSave: () => boolean;
    onbusy: (saving: boolean) => void;
    onsaved: (profile: ImportProfile) => Promise<void>;
    onback: () => void;
  } = $props();
  const formId = $props.id();
  const fields = ['date', 'amount', 'description'] as const;
  type Field = (typeof fields)[number];
  const labels = { date: 'Date', amount: 'Amount', description: 'Description' };
  let layout = $state<ImportLayout>(
    untrack(() => profile)
      ? { ...untrack(() => profile)!.layout }
      : {
          date: '',
          amount: '',
          description: '',
          category: null,
          external_id: null,
          delimiter: ',',
          date_format: 'YYYY-MM-DD',
          decimal: '.',
          grouping: '',
        },
  );
  let name = $state(untrack(() => profile?.name ?? ''));
  let saved = $state(untrack(() => profile));
  let active = $state<Field | null>(untrack(() => (profile ? null : 'date')));
  let sample = $state<CsvSample | null>(null);
  let rows = $state<ImportRow[]>([]);
  let error = $state('');
  let reading = $state(false);
  let saving = $state(false);
  let sequence = 0;
  let hoveredColumn = $state<number | null>(null);
  let focusedColumn = $state<number | null>(null);
  const descriptions = $derived(descriptionHeaders(layout));
  function example(field: Field) {
    const first = sample?.sample[0];
    if (!first || !sample) return '';
    const headers = sample.headers;
    return (field === 'description' ? descriptions : [layout[field]])
      .map((name) => first[headers.indexOf(name)]?.trim())
      .filter(Boolean)
      .join(' — ');
  }
  function fieldForHeader(header: string): Field | undefined {
    if (header === layout.date) return 'date';
    if (header === layout.amount) return 'amount';
    if (descriptions.includes(header)) return 'description';
  }
  function canChooseHeader(header: string): boolean {
    return (
      !!active &&
      !saving &&
      sample?.headers.filter((value) => value === header).length === 1 &&
      (active !== 'description' ||
        ![layout.date, layout.amount, layout.category, layout.external_id].includes(header))
    );
  }
  function highlighted(index: number): boolean {
    const header = sample?.headers[index];
    return !!header && canChooseHeader(header) && (hoveredColumn ?? focusedColumn) === index;
  }
  const complete = $derived(fields.every((field) => !!layout[field]));
  const count = $derived(fields.filter((field) => !!layout[field]).length);
  $effect(() => {
    const current = $state.snapshot(layout);
    const request = ++sequence;
    void read(current, request);
    return () => {
      sequence++;
    };
  });
  async function read(current: ImportLayout, request: number) {
    reading = true;
    error = '';
    rows = [];
    try {
      const result = await api<CsvSample>('/imports/sample', 'POST', {
        csv,
        delimiter: current.delimiter,
      });
      if (request !== sequence) return;
      sample = result;
      if (fields.every((f) => current[f])) {
        const preview = await api<{ rows: ImportRow[] }>('/imports/preview', 'POST', {
          csv,
          source_id: sourceId || null,
          layout: current,
        });
        if (request !== sequence) return;
        rows = preview.rows.slice(0, 5);
      }
    } catch (cause) {
      if (request === sequence)
        error = cause instanceof Error ? cause.message : 'Could not read this layout.';
    } finally {
      if (request === sequence) reading = false;
    }
  }
  function setDescriptions(headers: string[]) {
    layout.description = headers[0] ?? '';
    layout.description_extra = headers.slice(1);
  }
  function removeDescription(header: string) {
    setDescriptions(descriptions.filter((column) => column !== header));
  }
  function assign(header: string) {
    if (!active) return;
    const mapped = fieldForHeader(header);
    if (mapped === 'date' || mapped === 'amount') layout[mapped] = '';
    if (layout.category === header) layout.category = null;
    if (layout.external_id === header) layout.external_id = null;
    if (mapped === 'description') removeDescription(header);
    else if (active === 'description') setDescriptions([...descriptions, header]);
    if (active !== 'description') {
      layout[active] = header;
      active = fields.find((field) => !layout[field]) ?? null;
    }
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (!beforeSave()) return;
    saving = true;
    onbusy(true);
    error = '';
    try {
      saved = await api<ImportProfile>(
        saved ? `/imports/profiles/${saved.id}` : '/imports/profiles',
        saved ? 'PUT' : 'POST',
        {
          name,
          layout,
          ...(saved ? { revision: saved.revision } : {}),
        },
      );
      await onsaved(saved);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save profile.';
    } finally {
      saving = false;
      onbusy(false);
    }
  }
</script>

<section class="mapping-workspace" aria-label="Map CSV columns" aria-busy={saving}>
  <h3>Map columns</h3>
  <div class="fields" aria-label="Transaction fields">
    {#each fields as field, index (field)}
      <button
        type="button"
        class="button field"
        data-field={field}
        class:active={active === field}
        aria-pressed={active === field}
        disabled={saving}
        onclick={() => (active = field)}
      >
        <span class="field-title">
          <span class="field-number">{index + 1}</span><strong>{labels[field]}</strong><span
            class="field-state"
          >
            {layout[field] ? 'Mapped' : 'Choose column'}
          </span>
        </span>
        <span class="field-column" class:empty={!layout[field]}>
          {(field === 'description' ? descriptions.join(' — ') : layout[field]) ||
            'Select a CSV header below'}
        </span>
        {#if layout[field] && example(field)}<span class="sample-value">
            Sample · {example(field)}
          </span>{/if}
      </button>
    {/each}
  </div>
  <p class="mapping-prompt" data-field={active} role="status">
    {count} of 3 mapped ·
    {#if active === 'description'}
      {#if count === 3}All three fields mapped. {copy.mapped}{/if}
      Choose Description columns in display order. Select a mapped Description column again to remove
      it.
    {:else if active}
      Choose the {labels[active]} column
    {:else}
      All three fields mapped. {copy.mapped} Select a field above to change it.
    {/if}
  </p>
  {#if sample}
    {#each descriptions.filter((header) => sample?.headers.filter((value) => value === header).length !== 1) as header (header)}
      <div class="unavailable-description">
        <p>“{header}” is missing or ambiguous in this CSV.</p>
        <button
          type="button"
          class="button quiet"
          disabled={saving}
          aria-label={`Remove ${header} from Description`}
          onclick={() => removeDescription(header)}
        >
          Remove from Description
        </button>
      </div>
    {/each}
    <p class="muted">
      Original CSV sample · {sample.sample.length} of {sample.total} rows. Empty cells say “Empty”.
    </p>
    <!-- Keyboard focus lets users scroll the sample without using a pointer. -->
    <!-- svelte-ignore a11y_no_noninteractive_tabindex -->
    <div
      class="table-scroll"
      data-active={active}
      role="region"
      aria-label="Original CSV sample"
      tabindex="0"
    >
      <table>
        <thead>
          <tr>
            {#each sample.headers as header, i (i)}
              {@const field = fieldForHeader(header)}
              {@const available =
                sample.headers.indexOf(header) === sample.headers.lastIndexOf(header)}
              <th data-field={field} class:column-hover={highlighted(i)} scope="col">
                <button
                  type="button"
                  disabled={!canChooseHeader(header)}
                  aria-pressed={active === 'description' ? field === 'description' : undefined}
                  onpointerenter={() => (hoveredColumn = i)}
                  onpointerleave={() => (hoveredColumn = null)}
                  onfocus={() => (focusedColumn = i)}
                  onblur={() => (focusedColumn = null)}
                  onclick={() => assign(header)}
                >
                  {header}
                  {#if field}
                    <span class="badge">
                      {labels[field]}{field === 'description' && descriptions.length > 1
                        ? ` ${descriptions.indexOf(header) + 1}`
                        : ''}
                    </span>
                  {/if}
                  {#if !available}<span> Duplicate header · unavailable </span>{/if}
                  {#if active && canChooseHeader(header)}
                    <span class="column-action">
                      {active === 'description'
                        ? field === 'description'
                          ? 'Remove from Description'
                          : 'Add to Description'
                        : `Do I describe ${labels[active]}?`}
                    </span>
                  {/if}
                  <span class="sr-only"> column {i + 1}</span>
                </button>
              </th>
            {/each}
          </tr>
        </thead>
        <tbody>
          {#each sample.sample as row, rowIndex (rowIndex)}<tr>
              {#each row as cell, i (i)}<td
                  data-field={fieldForHeader(sample?.headers[i] ?? '')}
                  class:column-hover={highlighted(i)}
                >
                  {cell || 'Empty'}
                </td>{/each}
            </tr>{/each}
        </tbody>
      </table>
    </div>
    <label>
      Category column (optional)
      <select disabled={saving} bind:value={layout.category}>
        <option value={null}>No category column</option>
        {#each sample.headers.filter((h) => h !== layout.external_id && !fieldForHeader(h) && sample?.headers.filter((v) => v === h).length === 1) as header (header)}
          <option value={header}>{header}</option>
        {/each}
      </select>
    </label>
    <label>
      <span id={`${formId}-external-id`}>External transaction ID (optional)</span>
      <select
        aria-labelledby={`${formId}-external-id`}
        disabled={saving}
        bind:value={layout.external_id}
      >
        <option value={null}>No stable ID column</option>
        {#each sample.headers.filter((h) => h !== layout.category && !fieldForHeader(h) && sample?.headers.filter((v) => v === h).length === 1) as header (header)}<option
            value={header}
          >
            {header}
          </option>{/each}
      </select>
    </label>
  {/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="interpretation-grid">
    <details class="reading-panel">
      <summary>Reading the values</summary>
      <p class="muted">
        {currency.current} only. Positive amounts are income; negative amounts are expenses. Dates and
        numbers use these explicit settings; values are never rounded.
      </p>
      <div class="settings">
        <label>
          <span id={`${formId}-delimiter`}>Delimiter</span><select
            aria-labelledby={`${formId}-delimiter`}
            bind:value={layout.delimiter}
            disabled={saving}
          >
            <option value=",">Comma</option><option value=";">Semicolon</option>
          </select>
        </label>
        <label>
          <span id={`${formId}-date-format`}>Date format</span><select
            aria-labelledby={`${formId}-date-format`}
            bind:value={layout.date_format}
            disabled={saving}
          >
            <option>YYYY-MM-DD</option><option>DD.MM.YYYY</option><option>DD/MM/YYYY</option>
          </select>
        </label>
        <label>
          <span id={`${formId}-decimal`}>Decimal separator</span><select
            aria-labelledby={`${formId}-decimal`}
            bind:value={layout.decimal}
            disabled={saving}
          >
            <option value=".">Dot</option><option value=",">Comma</option>
          </select>
        </label>
        <label>
          <span id={`${formId}-grouping`}>Grouping separator</span><select
            aria-labelledby={`${formId}-grouping`}
            bind:value={layout.grouping}
            disabled={saving}
          >
            <option value="">None</option><option value=".">Dot</option><option value=",">
              Comma
            </option><option value=" ">Space</option>
          </select>
        </label>
      </div>
    </details>
    <section class="preview-panel" aria-label="Interpreted entry preview">
      <h3>Entry preview</h3>
      <p class="muted">
        Check dates, signs and descriptions before confirming. Individual row problems can be left
        out or descriptions supplied in review.
      </p>
      {#if reading}<p role="status">Reading sample…</p>
      {:else if rows.length}<ul class="entry-preview">
          {#each rows as row (row.record)}<li>
              <div>
                <strong>{row.description || 'Add description in review'}</strong><span
                  class="muted"
                >
                  {dateLabel(row.date)}
                </span>{#if row.error || row.description_error}<span class="error">
                    {row.error || row.description_error}
                  </span>{/if}
              </div>
              <span>{row.amount_cents ? money(row.amount_cents, true) : 'Check amount'}</span>
            </li>{/each}
        </ul>
      {:else}<p>Map all three fields to see interpreted entries.</p>{/if}
    </section>
  </div>
  <form class="profile-save" onsubmit={save}>
    <label>Profile name<input bind:value={name} required maxlength="80" disabled={saving} /></label>
    <p class="muted">
      Saving a profile adds no entries. Saved profiles and sources remain if you cancel the import.
    </p>
    <div class="actions">
      <button type="button" class="button quiet" disabled={saving} onclick={onback}>
        Back to file & profile
      </button><button
        class="button primary"
        disabled={saving || reading || !complete || !rows.length}
      >
        {saving ? 'Saving…' : saved ? 'Save changes & review' : 'Save profile & review'}
      </button>
    </div>
  </form>
</section>

<style>
  section {
    min-width: 0;
  }
  .mapping-workspace {
    --date-fill: light-dark(#e6eff8, #24374b);
    --date-ink: light-dark(#285578, #b5d7f4);
    --amount-fill: light-dark(#f8edd4, #40341d);
    --amount-ink: light-dark(#795315, #efd091);
    --description-fill: light-dark(#f0e7f3, #392b40);
    --description-ink: light-dark(#674176, #dfbce9);
    display: grid;
    gap: 1.25rem;
  }
  .mapping-workspace > h3,
  .mapping-workspace > p {
    margin: 0;
  }
  [data-field='date'] {
    --field-fill: var(--date-fill);
    --field-ink: var(--date-ink);
  }
  [data-field='amount'] {
    --field-fill: var(--amount-fill);
    --field-ink: var(--amount-ink);
  }
  [data-field='description'] {
    --field-fill: var(--description-fill);
    --field-ink: var(--description-ink);
  }
  .fields,
  .settings {
    display: grid;
    grid-template-columns: repeat(auto-fit, minmax(min(100%, 160px), 1fr));
    gap: 1rem;
  }
  .field {
    display: grid;
    text-align: left;
    overflow-wrap: anywhere;
    background: var(--field-fill);
    color: var(--field-ink);
    border: 1px solid color-mix(in srgb, var(--field-ink) 35%, transparent);
    padding: 1rem;
    gap: 0.75rem;
    min-height: 110px;
    align-content: start;
  }
  .field-title {
    display: flex;
    align-items: center;
    gap: 0.5rem;
    flex-wrap: wrap;
  }
  .field-number {
    display: inline-grid;
    place-items: center;
    width: 1.75rem;
    height: 1.75rem;
    border-radius: 50%;
    background: var(--field-ink);
    color: var(--field-fill);
    font-weight: 700;
  }
  .field-state {
    margin-left: auto;
    font-size: 0.875rem;
  }
  .field-column {
    font-size: 1.1rem;
    font-weight: 500;
  }
  .mapping-prompt {
    padding: 1rem 1.25rem;
    border-left: 4px solid var(--field-ink, var(--accent));
    background: var(--field-fill, var(--soft));
    border-radius: 0.5rem;
  }
  .unavailable-description {
    display: flex;
    align-items: center;
    flex-wrap: wrap;
    gap: 0.75rem;
    overflow-wrap: anywhere;
  }
  .unavailable-description p {
    margin: 0;
  }
  .active {
    outline: 3px solid var(--field-ink);
    outline-offset: 2px;
  }
  .table-scroll {
    overflow-x: auto;
    max-width: 100%;
    border: 1px solid var(--line);
    border-radius: 0.6rem;
    max-height: 360px;
  }
  table {
    display: table;
    border-collapse: collapse;
    min-width: 100%;
  }
  /* Column headers are interactive controls, so keep the sample tabular on phones. */
  thead {
    display: table-header-group;
    position: static;
    width: auto;
    height: auto;
    clip: auto;
    overflow: visible;
  }
  tbody {
    display: table-row-group;
    width: auto;
  }
  tbody tr {
    display: table-row;
    padding: 0;
  }
  th,
  td {
    text-align: left;
    border-bottom: 1px solid var(--line);
    border-right: 1px solid var(--line);
    padding: 1rem;
    min-width: 180px;
    max-width: 320px;
    overflow-wrap: anywhere;
  }
  th:last-child,
  td:last-child {
    border-right: 0;
  }
  th button {
    display: block;
    width: 100%;
    min-height: 100px;
    text-align: left;
    background: transparent;
    color: inherit;
    border: 0;
    border-radius: 0;
    padding: 1rem;
    font: inherit;
    cursor: pointer;
    outline-offset: -3px;
  }
  .column-action {
    display: block;
    margin-top: 0.5rem;
    color: var(--muted);
    font-size: 0.875rem;
    font-weight: 400;
  }
  th button:not(:disabled):hover .column-action,
  th button:focus-visible .column-action {
    color: var(--hover-ink);
  }
  .table-scroll[data-active='date'] {
    --hover-ink: var(--date-ink);
  }
  .table-scroll[data-active='amount'] {
    --hover-ink: var(--amount-ink);
  }
  .table-scroll[data-active='description'] {
    --hover-ink: var(--description-ink);
  }
  th {
    padding: 0;
    position: sticky;
    top: 0;
    z-index: 1;
    background: var(--soft);
  }
  th[data-field],
  td[data-field] {
    background: var(--field-fill);
  }
  th[data-field] {
    color: var(--field-ink);
    box-shadow: inset 0 4px var(--field-ink);
  }
  th.column-hover,
  td.column-hover {
    background: color-mix(in srgb, var(--hover-ink) 14%, var(--field-fill, var(--paper)));
  }
  th.column-hover {
    box-shadow: inset 0 -3px var(--hover-ink);
  }
  th button:disabled {
    opacity: 1;
    cursor: default;
  }
  .interpretation-grid {
    display: grid;
    grid-template-columns: minmax(0, 1fr) minmax(0, 1fr);
    align-items: start;
    gap: 1.5rem;
  }
  .reading-panel,
  .preview-panel {
    padding: 1.25rem;
    border: 1px solid var(--line);
    border-radius: 0.8rem;
    background: var(--paper);
  }
  .preview-panel h3 {
    margin-top: 0;
  }
  .profile-save {
    padding-top: 1.5rem;
    border-top: 1px solid var(--line);
  }
  .profile-save input {
    max-width: 32rem;
  }
  @media (max-width: 760px) {
    .interpretation-grid {
      grid-template-columns: minmax(0, 1fr);
    }
  }
  .sample-value {
    display: none;
  }
  @media (max-width: 520px) {
    .fields {
      grid-template-columns: minmax(0, 1fr);
    }
    .field {
      min-height: 48px;
      padding: 0.45rem 0.65rem;
      gap: 0.15rem;
      grid-template-columns: minmax(0, 1fr);
      justify-items: stretch;
    }
    .fields {
      gap: 0.4rem;
    }
    .field-column {
      font-size: 0.94rem;
    }
    .field:not([aria-pressed='true']) .field-column:has(+ .sample-value),
    .sample-value {
      white-space: nowrap;
      overflow: hidden;
      text-overflow: ellipsis;
    }
    .sample-value {
      display: block;
      font-size: 0.875rem;
    }
    .field-column.empty {
      display: none;
    }
    .mapping-prompt {
      padding: 0.5rem;
      margin: 0;
    }
    .entry-preview li {
      flex-wrap: wrap;
    }
  }
  .badge {
    display: block;
    font-size: 0.875rem;
    color: var(--field-ink);
  }
  details {
    margin: 0;
  }
  summary {
    min-height: 44px;
    cursor: pointer;
  }
  .entry-preview {
    list-style: none;
    padding: 0;
  }
  .entry-preview li {
    display: flex;
    justify-content: space-between;
    gap: 1rem;
    padding: 0.75rem 0;
    border-bottom: 1px solid var(--line);
    overflow-wrap: anywhere;
    font-variant-numeric: tabular-nums;
  }
  .entry-preview li div {
    min-width: 0;
    display: grid;
  }
  .entry-preview li > span {
    flex-shrink: 0;
  }
  .actions {
    display: flex;
    justify-content: flex-end;
    flex-wrap: wrap;
    gap: 0.75rem;
  }
</style>
