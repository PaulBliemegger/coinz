<script lang="ts">
  import { api, ApiError, type EntriesPage, type Transaction } from '#lib/api.ts';
  import { money, dateLabel } from '#lib/money.ts';
  let {
    date,
    entry,
    selected,
    onchange,
    onunauthorized,
  }: {
    date: string;
    entry?: Transaction;
    selected: string;
    onchange: (id: string) => void;
    onunauthorized: () => void;
  } = $props();
  let open = $state(false);
  let trigger = $state<HTMLElement>();
  export function dismissPicker() {
    if (!open || selected) return false;
    open = false;
    trigger?.focus();
    return true;
  }
  let search = $state('');
  let page = $state(1);
  let results = $state<EntriesPage>();
  let error = $state('');
  let chosen = $state<Transaction>();
  $effect(() => {
    if (!open || selected || !date) return;
    const params = new URLSearchParams({
      q: search.trim(),
      end: date,
      entry_type: 'purchase',
      page: String(page),
      page_size: '10',
    });
    error = '';
    results = undefined;
    let active = true;
    const timer = setTimeout(() => {
      api<EntriesPage>(`/entries?${params}`)
        .then((value) => {
          if (active) results = value;
        })
        .catch((cause) => {
          if (!active) return;
          if (cause instanceof ApiError && cause.status === 401) onunauthorized();
          else error = 'Could not load purchases. Reopen the list to retry.';
        });
    }, 200);
    return () => {
      active = false;
      clearTimeout(timer);
    };
  });
</script>

{#if selected}
  <section aria-label="Linked refund">
    <strong>Refund for {chosen?.description ?? entry?.purchase_description}</strong>
    <p>
      Reduces spending in the purchase category on the refund date. Unlinking restores ordinary
      income and its own category.
    </p>
    <button
      class="button"
      type="button"
      onclick={() => {
        chosen = undefined;
        open = false;
        onchange('');
      }}
    >
      Unlink refund
    </button>
  </section>
{:else}
  <details bind:open>
    <summary bind:this={trigger}>Link as a refund</summary>
    {#if open}
      <label>
        Find a purchase<input
          maxlength="200"
          bind:value={search}
          oninput={() => (page = 1)}
          onkeydown={(e) => {
            if (e.key === 'Enter') e.preventDefault();
          }}
        />
      </label>
      {#if !date}<p>Choose the refund date first.</p>
      {:else if error}<p role="alert">{error}</p>
      {:else if results}
        {#each results.entries as purchase (purchase.id)}
          {#if purchase.id !== entry?.id}
            <button
              type="button"
              class="button purchase"
              onclick={() => {
                chosen = purchase;
                onchange(purchase.id);
              }}
            >
              {purchase.description} · {dateLabel(purchase.date)} · {money(purchase.amount_cents)} · {purchase
                .category?.name ?? 'Uncategorized'} · {purchase.source_name ?? 'No source'}
            </button>
          {/if}
        {:else}<p>No matching purchases on or before the refund date.</p>{/each}
        {#if results.pages > 1}
          <button class="button" type="button" disabled={page <= 1} onclick={() => page--}>
            Previous purchases
          </button>
          <button
            class="button"
            type="button"
            disabled={page >= results.pages}
            onclick={() => page++}
          >
            Next purchases
          </button>
        {/if}
      {:else}<p role="status">Finding purchases…</p>{/if}
    {/if}
  </details>
{/if}

<style>
  .purchase {
    display: block;
    width: 100%;
    margin-block: 0.4rem;
    white-space: normal;
    text-align: start;
    overflow-wrap: anywhere;
  }
  section {
    overflow-wrap: anywhere;
  }
</style>
