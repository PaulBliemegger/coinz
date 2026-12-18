<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Session } from '#lib/api.ts';
  import { currency, symbols, type Currency } from '#lib/regional.ts';
  let {
    onboarding = false,
    saving = $bindable(false),
    disabled = false,
  }: { onboarding?: boolean; saving?: boolean; disabled?: boolean } = $props();
  let locked = $state<boolean | null>(null);
  let error = $state('');
  onMount(() => {
    api<Session>('/session')
      .then(({ user }) => {
        if (!user || user.currency !== currency.current)
          throw new Error('Account changed. Reload before continuing.');
        locked = user.currency_locked;
      })
      .catch((cause) => (error = cause.message));
  });
  async function change(select: HTMLSelectElement) {
    const next = select.value as Currency;
    select.value = currency.current;
    if (
      !onboarding &&
      !window.confirm(
        'Change currency to ' + next + ' and reload? Unsaved drafts will be discarded.',
      )
    )
      return;
    saving = true;
    error = '';
    try {
      await api('/currency', 'PUT', { currency: next });
      if (onboarding) currency.current = next;
      else window.location.reload();
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Could not save currency.';
    } finally {
      saving = false;
    }
  }
</script>

<label>
  Account currency
  <select
    value={currency.current}
    disabled={locked !== false || saving || disabled}
    onchange={(event) => change(event.currentTarget)}
  >
    {#each Object.keys(symbols) as code (code)}<option>{code}</option>{/each}
  </select>
</label>
<p class="muted">
  {locked
    ? 'Currency is locked because financial data has been saved.'
    : 'Choose before saving entries, budgets or imports. Coinz does not convert amounts.'}
</p>
{#if error}<p class="error" role="alert">{error}</p>{/if}
