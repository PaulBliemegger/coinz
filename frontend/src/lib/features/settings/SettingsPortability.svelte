<script lang="ts">
  import { api, ApiError } from '#lib/api.ts';
  let {
    importInProgress,
    onrestored,
    onunauthorized,
    onrestoreentries,
  }: {
    importInProgress: boolean;
    onrestored: () => Promise<void>;
    onunauthorized: () => void;
    onrestoreentries: () => void;
  } = $props();
  type Summary = {
    categories: number;
    labels: number;
    sources: number;
    profiles: number;
    rules: number;
    budgets: number;
    receipt_links: number;
  };
  let file = $state<File | null>(null);
  let fileInput = $state<HTMLInputElement>();
  let snapshot = $state<unknown>(null);
  let summary = $state<Summary | null>(null);
  let busy = $state(false);
  let error = $state('');
  let notice = $state('');
  function failed(cause: unknown) {
    if (cause instanceof ApiError && cause.status === 401) onunauthorized();
    error = cause instanceof Error ? cause.message : 'Could not restore settings.';
  }
  async function preview() {
    if (!file || busy) return;
    busy = true;
    error = '';
    notice = '';
    summary = null;
    snapshot = null;
    try {
      if (file.size > 8 * 1024 * 1024)
        throw new Error('Choose a settings file no larger than 8 MiB.');
      const settings: unknown = JSON.parse(await file.text());
      const next = await api<Summary>('/settings/restore/preview', 'POST', settings);
      snapshot = settings;
      summary = next;
    } catch (cause) {
      failed(cause);
    } finally {
      busy = false;
    }
  }
  async function restore() {
    if (!summary || !snapshot || busy) return;
    busy = true;
    error = '';
    try {
      await api('/settings/restore/commit', 'POST', snapshot);
      summary = null;
      snapshot = null;
      file = null;
      // Clearing the native input lets choosing the same file trigger change again.
      if (fileInput) fileInput.value = '';
      notice = 'Settings restored. You can now restore your Entry CSV.';
      try {
        await onrestored();
      } catch {
        error = 'Settings were restored, but the screen could not refresh. Reload the page.';
      }
    } catch (cause) {
      failed(cause);
    } finally {
      busy = false;
    }
  }
</script>

<section class="settings-portability" aria-labelledby="settings-data-title">
  <h3 id="settings-data-title">Export and Restore</h3>
  <p>Download both files to move your ledger and setup to a fresh Coinz account.</p>
  <div class="download">
    <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- Axum serves this download outside SvelteKit routes. -->
    <a class="button" href="/api/exports/entries.csv" download>Download Entry CSV</a>
    <p>All recorded entries with their saved categories, labels and sources.</p>
  </div>
  <div class="download">
    <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- Axum serves this download outside SvelteKit routes. -->
    <a class="button" href="/api/exports/settings.json" download>Download Settings JSON</a>
    <p>Category and label setup, sources, CSV profiles, rules and budgets.</p>
  </div>
  <p class="muted">The files exclude logins and original import history.</p>
  <h4>Restore into a fresh account</h4>
  <p>
    Restore Settings JSON first, then Entry CSV. Settings restore requires an empty account: no
    entries, categories, labels, sources, profiles, rules or budgets. An empty ledger can still
    contain setup.
  </p>
  <label>
    Settings JSON file<input
      type="file"
      bind:this={fileInput}
      accept=".json,application/json"
      disabled={busy}
      onchange={(event) => {
        file = event.currentTarget.files?.[0] ?? null;
        summary = null;
        snapshot = null;
        error = '';
        notice = '';
      }}
    />
  </label>
  <button class="button" disabled={!file || busy} onclick={preview}>Preview settings</button>
  {#if summary}
    <div role="region" aria-label="Settings restore preview">
      <p>
        Ready to restore {summary.categories} categories, {summary.labels} labels, {summary.sources} sources,
        {summary.profiles} profiles, {summary.rules} rules and {summary.budgets} monthly budgets.
      </p>
      <p>
        {summary.receipt_links} income receipt links will reconnect when their CSV entries are restored.
        Import history and account credentials are excluded.
      </p>
      <button class="button primary" disabled={busy} onclick={restore}>Restore settings</button>
      <button
        class="button quiet"
        disabled={busy}
        onclick={() => {
          summary = null;
          snapshot = null;
        }}
      >
        Cancel restore
      </button>
    </div>
  {/if}
  {#if busy}<p role="status">{summary ? 'Restoring settings…' : 'Checking settings…'}</p>{/if}
  {#if notice}<p class="notice" role="status">{notice}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="restore-entries">
    <button class="button" disabled={busy || importInProgress} onclick={onrestoreentries}>
      Restore Entry CSV
    </button>
    {#if importInProgress}
      <p>Finish or close the open import before starting another.</p>
    {:else}
      <p>Review saved entries before adding them. You can also restore just this file.</p>
    {/if}
  </div>
  <p class="muted">Adding transactions from your bank? Use Import CSV in Transactions.</p>
</section>

<style>
  .settings-portability {
    display: grid;
    gap: 0.75rem;
    margin-top: 2rem;
  }
  .download,
  .restore-entries {
    display: grid;
    gap: 0.375rem;
    padding: 0.65rem;
    border: 1px solid var(--line);
    border-radius: 0.65rem;
    background: var(--canvas);
  }
  .download .button,
  .restore-entries .button {
    justify-self: start;
  }
  h3,
  h4,
  p {
    margin: 0;
  }
  h4 {
    margin-top: 0.75rem;
  }
  input {
    max-width: 100%;
    min-width: 0;
  }
  label {
    min-width: 0;
  }
</style>
