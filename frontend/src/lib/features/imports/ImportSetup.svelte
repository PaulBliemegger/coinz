<script lang="ts">
  import { api, type Source, type ImportProfile } from '#lib/api.ts';
  import { descriptionHeaders } from './layout.ts';

  let {
    fileInput = $bindable(),
    sourceId = $bindable(),
    choices = $bindable(),
    busy = $bindable(),
    error = $bindable(),
    working,
    file,
    restoreEntries,
    nativeFile,
    profiles,
    profile,
    loadingProfiles,
    checkingFile,
    matchedProfiles,
    compatibilityError,
    chooseProfile,
    chooseFile,
    loadProfiles,
    preview,
    canResume,
    onmapping,
    fail,
  }: {
    fileInput: HTMLInputElement | undefined;
    sourceId: string;
    choices: Source[];
    busy: boolean;
    error: string;
    working: boolean;
    file: File | null;
    restoreEntries: boolean;
    nativeFile: boolean;
    profiles: ImportProfile[];
    profile: ImportProfile | null;
    loadingProfiles: boolean;
    checkingFile: boolean;
    matchedProfiles: string[];
    compatibilityError: string;
    chooseProfile: (id: string) => void;
    chooseFile: (file: File | null) => Promise<void>;
    loadProfiles: () => Promise<void>;
    preview: (event: SubmitEvent) => Promise<void>;
    canResume: boolean | undefined;
    onmapping: (csv: string) => void;
    fail: (cause: unknown) => void;
  } = $props();
  const formId = $props.id();
  let sourceName = $state('');
  let newSource = $state(false);
  const compatible = $derived(profile !== null && matchedProfiles.includes(profile.id));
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
</script>

{#if newSource}
  <form onsubmit={createSource}>
    <label>
      New source name<input bind:value={sourceName} required maxlength="80" disabled={working} />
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
        Coinz export detected. Restore saved categories, labels and sources without a profile. Up to
        16 MiB and 50,000 entries. Missing names are created; existing setup is retained. Matching
        keeps the existing entry unchanged.
      </p>
    {:else if !restoreEntries}<p class="muted">
        Up to 256 KiB and 1,000 records. Preview first; nothing is added until you confirm. Sources
        are optional metadata and hold no bank balance.
      </p>
      <label>
        <span id={`${formId}-profile`}>Import profile</span><select
          aria-labelledby={`${formId}-profile`}
          value={profile?.id ?? ''}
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
              onmapping(new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer()));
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
          (loadingProfiles || checkingFile || (!canResume && profile !== null && !compatible))) ||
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
