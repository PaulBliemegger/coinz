<script lang="ts">
  import { api, ApiError } from '#lib/api.ts';

  let {
    busy = $bindable(false),
    disabled = false,
    commitPath = '/settings/restore/commit',
    onrestored,
    onunauthorized,
  }: {
    busy?: boolean;
    disabled?: boolean;
    commitPath?: '/settings/restore/commit' | '/onboarding/restore-settings';
    onrestored: () => Promise<void>;
    onunauthorized: () => void;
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
      const text = await file.text();
      let settings: unknown;
      try {
        settings = JSON.parse(text);
      } catch {
        throw new Error('Choose a valid Settings JSON file.');
      }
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
      await api(commitPath, 'POST', snapshot);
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

<div class="restore-settings">
  <label>
    Settings JSON file<input
      type="file"
      bind:this={fileInput}
      accept=".json,application/json"
      disabled={busy || disabled}
      onchange={(event) => {
        file = event.currentTarget.files?.[0] ?? null;
        summary = null;
        snapshot = null;
        error = '';
        notice = '';
      }}
    />
  </label>
  <button class="button" disabled={!file || busy || disabled} onclick={preview}>
    Preview settings
  </button>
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
      <button class="button primary" disabled={busy || disabled} onclick={restore}>
        Restore settings
      </button>
      <button
        class="button quiet"
        disabled={busy || disabled}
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
</div>

<style>
  .restore-settings {
    display: grid;
    gap: 0.75rem;
  }
  p {
    margin: 0;
  }
  .restore-settings > button {
    justify-self: start;
  }
  [role='region'] p {
    margin-bottom: 0.5rem;
  }
  input {
    max-width: 100%;
    min-width: 0;
  }
</style>
