<script lang="ts">
  import { tick } from 'svelte';
  import { api, ApiError } from '#lib/api.ts';

  let {
    disabled,
    busy = $bindable(false),
    onreplaced,
    onunauthorized,
    username,
  }: {
    disabled: boolean;
    busy?: boolean;
    onreplaced: () => void;
    onunauthorized: () => void;
    username: string;
  } = $props();
  type Preview = {
    token: string;
    current_entries: number;
    entries: number;
    sources: number;
    classifications: number;
    profiles: number;
    rules: number;
    months: number;
    receipts: number;
    batches: number;
  };
  let picker: HTMLInputElement;
  let heading = $state<HTMLHeadingElement>();
  let file = $state<File | null>(null);
  let contents = '';
  let preview = $state<Preview | null>(null);
  let confirmed = $state(false);
  let error = $state('');
  let progress = $state('');

  function reset() {
    preview = null;
    confirmed = false;
    contents = '';
    error = '';
  }

  function fail(cause: unknown) {
    if (cause instanceof ApiError && cause.status === 401) onunauthorized();
    error = cause instanceof Error ? cause.message : 'Could not complete the backup operation.';
  }

  async function check() {
    if (!file || busy || disabled) return;
    reset();
    busy = true;
    progress = 'Checking backup…';
    try {
      if (file.size > 32 * 1024 * 1024) throw new Error('Choose a backup of at most 32 MiB.');
      contents = new TextDecoder('utf-8', { fatal: true }).decode(await file.arrayBuffer());
      preview = await api<Preview>('/backup/preview', 'POST', { file: contents });
      await tick();
      heading?.focus();
    } catch (cause) {
      fail(cause);
    } finally {
      busy = false;
      progress = '';
    }
  }
  async function restore() {
    if (!preview || !confirmed || busy || disabled) return;
    busy = true;
    progress = 'Replacing account data…';
    try {
      await api('/backup/restore', 'POST', {
        file: contents,
        token: preview.token,
        confirm_replace: confirmed,
      });
    } catch (cause) {
      reset();
      fail(cause);
      if (cause instanceof ApiError && cause.status === 0)
        error += ' Check your account before trying again. The restore may have completed.';
      return;
    } finally {
      busy = false;
      progress = '';
    }
    onreplaced();
  }
</script>

<section aria-labelledby="account-backup">
  <h3 id="account-backup">Account backup</h3>
  <p>
    Save all recorded entries, setup, budgets and import history in one file. Your login stays
    separate.
  </p>
  <p>
    <strong>This file contains private financial data.</strong> Coinz does not encrypt it. Store it securely.
  </p>
  <!-- eslint-disable-next-line svelte/no-navigation-without-resolve -- Axum serves the attachment. -->
  <a class="button" href="/api/exports/backup.json" download>Download account backup</a>
  <details>
    <summary>Restore an account backup</summary>
    <p>
      Restoring replaces all saved data for <strong>{username}</strong>. You can download a copy
      above first. Only use a backup you trust.
    </p>
    <label>
      Account backup JSON<input
        type="file"
        accept=".json,application/json"
        bind:this={picker}
        disabled={disabled || busy}
        onchange={(e) => {
          reset();
          file = e.currentTarget.files?.[0] ?? null;
        }}
      />
    </label>
    {#if !preview}
      <button class="button" disabled={!file || disabled || busy} onclick={check}>
        Preview backup
      </button>
    {:else}
      <h4 tabindex="-1" bind:this={heading}>Backup preview</h4>
      <p>
        {preview.entries} entries, {preview.sources} sources, {preview.classifications} categories and
        labels, {preview.profiles} CSV profiles, {preview.rules} rules, {preview.months} monthly plans,
        {preview.receipts} linked receipts and {preview.batches} import batches.
      </p>
      <p>
        This will remove all {preview.current_entries} current entries and replace your setup and history,
        including unsaved drafts. Your login stays the same. Close other Coinz tabs first.
      </p>
      <label class="confirm">
        <input type="checkbox" disabled={busy || disabled} bind:checked={confirmed} />Replace all my
        financial data with this backup
      </label>
      <button
        class="button destructive"
        disabled={busy || disabled || !confirmed}
        onclick={restore}
      >
        Replace account data
      </button>
      <button
        class="button quiet"
        disabled={busy}
        onclick={() => {
          reset();
          picker.value = '';
          file = null;
          picker.focus();
        }}
      >
        Cancel replacement
      </button>
    {/if}
    {#if progress}<p role="status">{progress}</p>{/if}
    {#if error}<p class="error" role="alert">{error}</p>{/if}
  </details>
</section>

<style>
  section {
    margin-top: 1.5rem;
    overflow-wrap: anywhere;
  }
  summary {
    margin-top: 0.65rem;
  }
  label {
    margin-block: 0.75rem;
  }
  input {
    min-width: 0;
    max-width: 100%;
  }
  .confirm {
    display: flex;
    align-items: center;
    gap: 0.65rem;
  }
  .confirm input {
    width: 1.2rem;
    flex-shrink: 0;
  }
</style>
