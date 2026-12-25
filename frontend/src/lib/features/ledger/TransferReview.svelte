<script lang="ts">
  import { onMount } from 'svelte';
  import { api, type Transaction } from '#lib/api.ts';
  import TransferImpactView, { type TransferImpact } from './TransferImpact.svelte';
  let {
    entries,
    mark,
    onclose,
    onsaved,
  }: { entries: Transaction[]; mark: boolean; onclose: () => void; onsaved: () => Promise<void> } =
    $props();
  let dialog: HTMLDialogElement;
  let preview = $state<(TransferImpact & { token: string }) | null>(null);
  let error = $state('');
  let saving = $state(false);
  const selection = $derived({ ids: entries.map((entry) => entry.id), is_transfer: mark });
  onMount(() => {
    dialog.showModal();
    api<TransferImpact & { token: string }>(
      '/transactions/transfer-preview',
      'POST',
      selection,
      entries,
    )
      .then((result) => (preview = result))
      .catch(
        (cause) => (error = cause instanceof Error ? cause.message : 'Could not review transfers.'),
      );
  });
  async function confirm() {
    if (!preview || saving) return;
    saving = true;
    try {
      await api('/transactions/transfer', 'POST', { ...selection, token: preview.token }, entries);
    } catch (cause) {
      error =
        cause instanceof Error
          ? cause.message
          : 'Could not change transfers. Reload Ledger to review again.';
      preview = null;
      saving = false;
      return;
    }
    dialog.close();
    await onsaved();
  }
</script>

<dialog
  bind:this={dialog}
  aria-labelledby="transfer-title"
  oncancel={(event) => {
    if (saving) event.preventDefault();
  }}
  {onclose}
>
  <h2 id="transfer-title">{mark ? 'Mark as internal transfer' : 'Remove transfer status'}</h2>
  <p>
    {entries.length} selected. {mark
      ? 'Each marked entry stays in Ledger and is excluded from recorded totals and Budget.'
      : 'Each restored entry counts towards recorded totals and Budget again.'}
  </p>
  {#if error}<p role="alert" class="error">{error}</p>
  {:else if preview}
    <TransferImpactView impact={preview} />
    <p class="muted">
      To undo, select these entries in Ledger and choose {mark
        ? 'Remove transfer status'
        : 'Mark as internal transfer'}.
    </p>
  {:else}<p role="status">Checking entries…</p>{/if}
  <div>
    <button class="button" disabled={saving} onclick={() => dialog.close()}>Cancel</button>
    {#if preview?.affected_entries}
      <button class="button primary" disabled={saving} onclick={confirm}>
        Confirm {preview.affected_entries}
        {preview.affected_entries === 1 ? 'change' : 'changes'}
      </button>
    {/if}
  </div>
</dialog>

<style>
  div {
    display: flex;
    gap: 0.5rem;
    flex-wrap: wrap;
    justify-content: end;
  }
</style>
