<script lang="ts">
  import { onMount } from 'svelte';
  import { dates, dateFormat, numbers, numberFormat } from '#lib/regional.ts';
  import CurrencyChoice from '#lib/components/CurrencyChoice.svelte';
  import type { Appearance } from '#lib/appearance.ts';
  import type { Palette } from '#lib/palette.ts';
  import PaletteSelect from './PaletteSelect.svelte';
  import AccountBackup from './AccountBackup.svelte';
  import SettingsPortability from './SettingsPortability.svelte';

  let {
    username,
    palette,
    appearance,
    alwaysSelection,
    backLabel,
    notice,
    error,
    busy,
    signingOut,
    backupBusy = $bindable(false),
    portabilityBusy = $bindable(false),
    currencyBusy = $bindable(false),
    onback,
    onpalette,
    onappearance,
    onselection,
    onlogout,
    onreplaced,
    onunauthorized,
    onrestored,
    onrestoreentries,
  }: {
    username: string;
    palette: Palette;
    appearance: Appearance;
    alwaysSelection: boolean;
    backLabel: string;
    notice: string;
    error: string;
    busy: boolean;
    signingOut: boolean;
    backupBusy?: boolean;
    portabilityBusy?: boolean;
    currencyBusy?: boolean;
    onback: () => void;
    onpalette: (value: Palette) => void;
    onappearance: (value: string) => void;
    onselection: (value: boolean) => void;
    onlogout: () => void;
    onreplaced: () => void;
    onunauthorized: () => void;
    onrestored: () => Promise<void>;
    onrestoreentries: () => void;
  } = $props();

  let heading: HTMLHeadingElement;
  onMount(() => heading.focus({ preventScroll: true }));
</script>

<section class="settings-page" aria-labelledby="settings-title">
  <header>
    <button class="button quiet" disabled={busy} onclick={onback}>← {backLabel}</button>
    <h1 id="settings-title" tabindex="-1" bind:this={heading}>Settings</h1>
  </header>
  {#if notice}<p class="notice" role="status">{notice}</p>{/if}
  {#if error}<p class="error" role="alert">{error}</p>{/if}
  <div class="settings-grid">
    <section class="settings-card preferences" aria-labelledby="appearance-heading">
      <h2 id="appearance-heading">Appearance</h2>
      <label>
        Appearance mode<select
          value={appearance}
          onchange={(event) => onappearance(event.currentTarget.value)}
        >
          <option value="system">System</option>
          <option value="light">Light</option>
          <option value="dark">Dark</option>
        </select>
      </label>
      <PaletteSelect value={palette} onchange={onpalette} />
      <label class="setting-toggle">
        <input
          type="checkbox"
          checked={alwaysSelection}
          onchange={(event) => onselection(event.currentTarget.checked)}
        />
        Always show selection controls
      </label>
      <p class="muted">
        Otherwise controls appear on hover or focus. Touch screens always show them.
      </p>
    </section>
    <section class="settings-card preferences" aria-labelledby="regional-heading">
      <h2 id="regional-heading">Regional preferences</h2>
      <label>
        Date format<select
          value={dateFormat.current}
          onchange={(event) => dateFormat.select(event.currentTarget.value)}
        >
          {#each dates as format (format)}<option>{format}</option>{/each}
        </select>
      </label>
      <label>
        Number format<select
          value={numberFormat.current}
          onchange={(event) => numberFormat.select(event.currentTarget.value)}
        >
          {#each numbers as format (format)}<option>{format}</option>{/each}
        </select>
      </label>
      <p class="muted">
        Date and number formats apply in this browser. Bank files use their import profile.
      </p>
      <CurrencyChoice bind:saving={currencyBusy} disabled={busy} />
    </section>
    <section class="settings-card" aria-labelledby="account-heading">
      <h2 id="account-heading">Account</h2>
      <p class="account-name">{username}</p>
      <button class="button quiet" disabled={busy} onclick={onlogout}>
        {signingOut ? 'Signing out…' : 'Log out'}
      </button>
      <AccountBackup
        {username}
        disabled={portabilityBusy || currencyBusy || signingOut}
        bind:busy={backupBusy}
        {onreplaced}
        {onunauthorized}
      />
    </section>
    <section class="settings-card" aria-label="Data portability">
      <SettingsPortability
        bind:busy={portabilityBusy}
        disabled={backupBusy || currencyBusy || signingOut}
        importInProgress={false}
        {onrestored}
        {onunauthorized}
        {onrestoreentries}
      />
    </section>
  </div>
  {#if import.meta.env.VITE_COINZ_BUILD}<p class="muted build">
      {import.meta.env.VITE_COINZ_BUILD}
    </p>{/if}
</section>

<style>
  .settings-page {
    max-width: 70rem;
    margin-inline: auto;
  }
  header {
    display: grid;
    justify-items: start;
    gap: 0.6rem;
    margin-bottom: 1.4rem;
  }
  header button {
    padding-inline: 0.6rem;
    margin-inline-start: -0.6rem;
  }
  h1,
  h2,
  p {
    margin: 0;
  }
  .settings-grid {
    display: grid;
    gap: 1rem;
    align-items: start;
  }
  @media (min-width: 680px) {
    .settings-grid {
      grid-template-columns: repeat(2, minmax(0, 1fr));
    }
  }
  .settings-card {
    display: grid;
    justify-items: start;
    gap: 0.75rem;
    padding: clamp(0.85rem, 2.2vw, 1.5rem);
    border: 1px solid var(--line);
    border-radius: 0.9rem;
    background: var(--paper);
    min-width: 0;
  }
  .preferences {
    align-self: stretch;
    align-content: start;
    justify-items: stretch;
  }
  .settings-card :global(.settings-portability) {
    margin-top: 0;
  }
  .setting-toggle {
    display: flex;
    align-items: center;
    gap: 0.6rem;
    min-height: 44px;
  }
  .setting-toggle input {
    width: 19px;
    min-height: 19px;
    accent-color: var(--accent);
  }
  .account-name {
    overflow-wrap: anywhere;
  }
  .build {
    margin-top: 1rem;
  }
</style>
