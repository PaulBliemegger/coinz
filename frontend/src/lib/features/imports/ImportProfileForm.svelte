<script lang="ts">
  import { currency } from '#lib/regional.ts';
  import { onMount, tick, untrack } from 'svelte';
  import { api, ApiError, type ImportLayout, type ImportProfile } from '#lib/api.ts';
  import { escapeToCancel } from '#lib/features/ledger/escape.ts';
  let {
    profile,
    onsaved,
    oncancel,
    onunauthorized,
  }: {
    profile: ImportProfile | null;
    onsaved: (profile: ImportProfile) => void;
    oncancel: () => void;
    onunauthorized: () => void;
  } = $props();
  const formId = $props.id();
  const original = untrack(() => profile);
  let name = $state(original?.name ?? '');
  let layout = $state<ImportLayout>(
    original
      ? { ...original.layout }
      : {
          date: '',
          amount: '',
          description: '',
          external_id: null,
          delimiter: ',',
          date_format: 'YYYY-MM-DD',
          decimal: '.',
          grouping: '',
        },
  );
  let categoryHeader = $state(original?.layout.category ?? '');
  let externalId = $state(original?.layout.external_id ?? '');
  let extraDescriptions = $state(
    (original?.layout.description_extra ?? []).map((header, id) => ({ id, header })),
  );
  let nextDescriptionId = original?.layout.description_extra?.length ?? 0;
  let addDescriptionButton: HTMLButtonElement;
  let busy = $state(false);
  let error = $state('');
  let nameInput: HTMLInputElement;
  onMount(() => nameInput.focus());
  function descriptionInputId(id: number) {
    return `${formId}-extra-description-${id}`;
  }
  async function addDescription() {
    const id = nextDescriptionId++;
    extraDescriptions.push({ id, header: '' });
    await tick();
    document.getElementById(descriptionInputId(id))?.focus();
  }
  async function removeDescription(id: number, index: number) {
    extraDescriptions = extraDescriptions.filter((column) => column.id !== id);
    await tick();
    const next = extraDescriptions[index];
    if (next) document.getElementById(descriptionInputId(next.id))?.focus();
    else addDescriptionButton.focus();
  }
  async function save(event: SubmitEvent) {
    event.preventDefault();
    if (busy) return;
    busy = true;
    error = '';
    try {
      const result = await api<ImportProfile>(
        original ? `/imports/profiles/${original.id}` : '/imports/profiles',
        original ? 'PUT' : 'POST',
        {
          name,
          layout: {
            ...layout,
            description_extra: extraDescriptions.map(({ header }) => header),
            category: categoryHeader.trim() ? categoryHeader : null,
            external_id: externalId.trim() ? externalId : null,
          },
          ...(original ? { revision: original.revision } : {}),
        },
      );
      onsaved(result);
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      else error = cause instanceof Error ? cause.message : 'Could not save profile.';
    } finally {
      busy = false;
    }
  }
</script>

<form
  class="profile-form"
  aria-labelledby="profile-form-title"
  aria-busy={busy}
  onsubmit={save}
  use:escapeToCancel={() => {
    if (!busy) oncancel();
  }}
>
  <h3 id="profile-form-title">{original ? 'Edit import profile' : 'New import profile'}</h3>
  <p class="muted">
    Enter column names exactly as they appear in the CSV header, including spaces and capital
    letters. No file is needed here; the layout is checked when you import.
  </p>
  <label>
    Profile name<input
      bind:this={nameInput}
      bind:value={name}
      required
      maxlength="80"
      disabled={busy}
    />
  </label>
  <fieldset disabled={busy}>
    <legend>CSV column names</legend>
    <div class="profile-fields">
      <label>Date column<input bind:value={layout.date} required maxlength="200" /></label>
      <label>Amount column<input bind:value={layout.amount} required maxlength="200" /></label>
      <label>
        <span id={`${formId}-description`}>Description column</span><input
          aria-labelledby={`${formId}-description`}
          aria-describedby={`${formId}-description-hint`}
          bind:value={layout.description}
          required
          maxlength="200"
        /><span id={`${formId}-description-hint`} class="muted">
          A name, counterparty or reference column is suitable. Additional columns are joined in the
          order shown.
        </span>
      </label>
      <label>Category column (optional)<input bind:value={categoryHeader} maxlength="200" /></label>
      <label>External ID column (optional)<input bind:value={externalId} maxlength="200" /></label>
    </div>
    {#each extraDescriptions as column, index (column.id)}
      <div class="extra-description">
        <label for={descriptionInputId(column.id)}>
          Description column {index + 2}
          <input
            id={descriptionInputId(column.id)}
            bind:value={column.header}
            required
            maxlength="200"
          />
        </label>
        <button
          type="button"
          class="button quiet"
          aria-label={`Remove description column ${index + 2}`}
          onclick={() => removeDescription(column.id, index)}
        >
          Remove
        </button>
      </div>
    {/each}
    <button
      type="button"
      class="button quiet add-description"
      bind:this={addDescriptionButton}
      onclick={addDescription}
    >
      Add description column
    </button>
  </fieldset>
  <fieldset disabled={busy}>
    <legend>Reading the values</legend>
    <p class="muted">
      {currency.current} only, with one signed amount column: positive is income, negative is spending.
      No rounding or format guessing.
    </p>
    <div class="profile-fields">
      <label>
        <span id={`${formId}-delimiter`}>Delimiter</span><select
          aria-labelledby={`${formId}-delimiter`}
          bind:value={layout.delimiter}
        >
          <option value=",">Comma</option><option value=";">Semicolon</option>
        </select>
      </label>
      <label>
        <span id={`${formId}-date-format`}>Date format</span><select
          aria-labelledby={`${formId}-date-format`}
          bind:value={layout.date_format}
        >
          <option>YYYY-MM-DD</option><option>DD.MM.YYYY</option><option>DD/MM/YYYY</option>
        </select>
      </label>
      <label>
        <span id={`${formId}-decimal`}>Decimal separator</span><select
          aria-labelledby={`${formId}-decimal`}
          bind:value={layout.decimal}
        >
          <option value=".">Dot</option><option value=",">Comma</option>
        </select>
      </label>
      <label>
        <span id={`${formId}-grouping`}>Grouping separator</span><select
          aria-labelledby={`${formId}-grouping`}
          bind:value={layout.grouping}
        >
          <option value="">None</option><option value=".">Dot</option><option value=",">
            Comma
          </option><option value=" ">Space</option>
        </select>
      </label>
    </div>
  </fieldset>
  <p class="muted">
    Changes apply to future imports only. Saving adds no entries and never changes earlier imports
    or their original evidence.
  </p>
  {#if error}<p class="error" role="alert">{error}</p>
    <p class="muted">
      If this profile changed elsewhere, cancel, reload profiles and reopen it to use the latest
      saved version.
    </p>{/if}
  <div class="profile-actions">
    <button type="button" class="button quiet" disabled={busy} onclick={oncancel}>
      Cancel
    </button><button class="button primary" disabled={busy}>
      {busy ? 'Saving…' : original ? 'Save profile changes' : 'Create profile'}
    </button>
  </div>
</form>

<style>
  .profile-form {
    display: grid;
    gap: 1.25rem;
    padding: 1.5rem 0;
    border-top: 1px solid var(--line);
  }
  h3,
  p {
    margin: 0;
  }
  fieldset {
    min-width: 0;
    border: 1px solid var(--line);
    border-radius: 0.75rem;
    padding: 1rem;
  }
  legend {
    font-weight: 500;
    padding: 0 0.4rem;
  }
  fieldset p {
    margin-bottom: 1rem;
  }
  .profile-fields {
    display: grid;
    grid-template-columns: repeat(2, minmax(0, 1fr));
    gap: 1rem;
    align-items: start;
  }
  label > .muted {
    font-size: 0.875rem;
    font-weight: 400;
  }
  .extra-description {
    display: flex;
    align-items: end;
    gap: 0.75rem;
    margin-top: 1rem;
  }
  .extra-description label {
    flex: 1;
    min-width: 0;
  }
  .add-description {
    margin-top: 0.75rem;
  }
  .profile-actions {
    display: flex;
    gap: 0.75rem;
    justify-content: flex-end;
    flex-wrap: wrap;
  }
  @media (max-width: 620px) {
    .profile-fields {
      grid-template-columns: minmax(0, 1fr);
    }
  }
</style>
