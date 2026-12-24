<script lang="ts">
  import CurrencyChoice from '#lib/components/CurrencyChoice.svelte';
  import { untrack } from 'svelte';
  import { api, ApiError } from '#lib/api.ts';
  import CoinMark from '#lib/components/CoinMark.svelte';
  import StarterChoices from '#lib/features/classification/StarterChoices.svelte';
  import { suggestedCategories } from '#lib/features/classification/types.ts';
  import PaletteSelect from '#lib/features/settings/PaletteSelect.svelte';
  import RestoreSettings from '#lib/features/settings/RestoreSettings.svelte';
  import { applyPalette, palettes, type Palette } from '#lib/palette.ts';
  import type { OnboardingAction, OnboardingStatus } from './types.ts';

  let {
    progress,
    palette,
    onupdate,
    onunauthorized,
  }: {
    progress: OnboardingStatus;
    palette: Palette;
    onupdate: (next: OnboardingStatus, restoreEntries?: boolean) => Promise<void>;
    onunauthorized: () => void;
  } = $props();
  let preview = $state<Palette>(untrack(() => palette));
  let categories = $state<string[]>([...suggestedCategories]);
  let labels = $state<string[]>([]);
  let heading = $state<HTMLHeadingElement>();
  let busy = $state(false);
  let restoring = $state(false);
  let error = $state('');
  let changingCurrency = $state(false);
  const blocked = $derived(busy || restoring || changingCurrency);
  const steps = {
    appearance: { number: 1, title: 'Choose your appearance' },
    settings: { number: 2, title: 'Restore settings' },
    starters: { number: 3, title: 'Choose categories and labels' },
    restored: { number: 3, title: 'Settings restored' },
    complete: { number: 3, title: 'Setup complete' },
  };
  const current = $derived(steps[progress.step]);
  const hasExistingSetup = $derived(!progress.can_restore || progress.has_classification_setup);

  $effect(() => {
    if (current) heading?.focus();
  });

  async function advance(action: OnboardingAction, restoreEntries = false) {
    if (blocked) return;
    busy = true;
    error = '';
    try {
      const next = await api<OnboardingStatus>('/onboarding', 'POST', action);
      if (action.action !== 'appearance' && progress.step === 'appearance') applyPalette(palette);
      await onupdate(next, restoreEntries);
    } catch (cause) {
      if (cause instanceof ApiError && cause.status === 401) onunauthorized();
      error = cause instanceof Error ? cause.message : 'Could not save your setup.';
    } finally {
      busy = false;
    }
  }

  async function restored() {
    await onupdate(await api<OnboardingStatus>('/onboarding'));
  }
</script>

<main class="onboarding">
  <div class="wordmark"><CoinMark />coinz<span>.</span></div>
  <section class="workspace-card" aria-labelledby="onboarding-step">
    <p class="muted">Coinz setup · Step {current.number} of 3</p>
    <h1 id="onboarding-step" tabindex="-1" bind:this={heading}>{current.title}</h1>

    {#if progress.step === 'appearance'}
      <p>Preview a palette for your notebook. You can change it later in Settings.</p>
      <PaletteSelect
        value={preview}
        onchange={(value) => {
          preview = value;
          applyPalette(value);
        }}
      />
      <CurrencyChoice onboarding bind:saving={changingCurrency} disabled={busy} />
      <div class="actions">
        <button
          class="button primary"
          disabled={blocked}
          onclick={() => advance({ action: 'appearance', palette: preview })}
        >
          Use this palette
        </button>
        <button
          class="button"
          disabled={blocked}
          onclick={() => advance({ action: 'appearance', palette })}
        >
          Continue with {palettes[palette]}
        </button>
      </div>
    {:else if progress.step === 'settings'}
      {#if progress.can_restore}
        <p>
          Settings JSON restores categories, labels, sources, import profiles, rules, and budgets.
          Entry CSV restores transactions separately. Restore settings first if you have both files.
        </p>
        <RestoreSettings
          commitPath="/onboarding/restore-settings"
          bind:busy={restoring}
          disabled={busy}
          onrestored={restored}
          {onunauthorized}
        />
      {:else}
        <p>
          This account already has entries or settings. Settings JSON requires an empty account. You
          can skip this step and keep using your existing setup.
        </p>
      {/if}
      <div class="actions">
        <button
          class="button"
          class:primary={!progress.can_restore}
          disabled={blocked}
          onclick={() => advance({ action: 'start_fresh' })}
        >
          {progress.can_restore ? 'Start fresh' : 'Skip settings restore'}
        </button>
      </div>
    {:else if progress.step === 'starters'}
      {#if progress.has_classification_setup}
        <p>Categories and labels are already set up. You can manage them later in Organise.</p>
        <div class="actions">
          <button
            class="button primary"
            disabled={blocked}
            onclick={() => advance({ action: 'finish' })}
          >
            Finish setup
          </button>
        </div>
      {:else}
        <p>Choose the starter items you want. You can always add or change items in Organise.</p>
        <StarterChoices bind:categories bind:labels disabled={blocked} />
        <div class="actions">
          <button
            class="button primary"
            disabled={blocked}
            onclick={() => advance({ action: 'apply_starters', categories, labels })}
          >
            Use selected items and finish
          </button>
          <button
            class="button"
            disabled={blocked}
            onclick={() => advance({ action: 'apply_starters', categories: [], labels: [] })}
          >
            Start empty
          </button>
        </div>
      {/if}
    {:else if progress.step === 'restored'}
      <p>Restore your Entry CSV to bring in your transactions, or open Overview now.</p>
      <div class="actions">
        <button
          class="button primary"
          disabled={blocked}
          onclick={() => advance({ action: 'finish' }, true)}
        >
          Restore entries
        </button>
        <button class="button" disabled={blocked} onclick={() => advance({ action: 'finish' })}>
          Go to Overview
        </button>
      </div>
    {/if}

    {#if error}<p class="error" role="alert">{error}</p>{/if}
    <div class="actions secondary">
      <button class="button quiet" disabled={blocked} onclick={() => advance({ action: 'defer' })}>
        Finish later
      </button>
      {#if hasExistingSetup && (progress.step === 'appearance' || progress.step === 'settings')}
        <button
          class="button quiet"
          disabled={blocked}
          onclick={() => advance({ action: 'finish' })}
        >
          Finish setup
        </button>
      {/if}
    </div>
  </section>
</main>

<style>
  .onboarding {
    width: min(46rem, calc(100% - 2rem));
    margin: clamp(1.25rem, 7vh, 4rem) auto;
  }
  .wordmark {
    display: inline-flex;
    align-items: center;
    gap: 0.25rem;
    margin-bottom: 1rem;
  }
  .workspace-card {
    padding: clamp(1rem, 4vw, 2rem);
  }
  h1 {
    font-size: clamp(1.65rem, 5vw, 2.45rem);
    margin: 0.25rem 0 0.75rem;
    overflow-wrap: anywhere;
  }
  .muted {
    margin: 0;
  }
  .actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
    margin-top: 1rem;
  }
  .secondary {
    border-top: 1px solid var(--line);
    padding-top: 0.75rem;
    justify-content: space-between;
  }
</style>
