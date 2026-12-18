<script lang="ts">
  import RestoreSettings from './RestoreSettings.svelte';
  let {
    busy = $bindable(false),
    disabled,
    importInProgress,
    onrestored,
    onunauthorized,
    onrestoreentries,
  }: {
    busy?: boolean;
    disabled: boolean;
    importInProgress: boolean;
    onrestored: () => Promise<void>;
    onunauthorized: () => void;
    onrestoreentries: () => void;
  } = $props();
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
  <p class="muted">
    These files exclude logins, import history, transfer marks and refund links. Use Account backup
    to preserve them.
  </p>
  <h4>Restore into a fresh account</h4>
  <p>
    Restore Settings JSON first, then Entry CSV. Settings restore requires an empty account: no
    entries, categories, labels, sources, profiles, rules or budgets. An empty ledger can still
    contain setup.
  </p>
  <RestoreSettings {disabled} bind:busy {onrestored} {onunauthorized} />
  <div class="restore-entries">
    <button
      class="button"
      disabled={disabled || busy || importInProgress}
      onclick={onrestoreentries}
    >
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
</style>
