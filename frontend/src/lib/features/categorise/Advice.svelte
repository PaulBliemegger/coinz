<script lang="ts">
  import Pictogram from '#lib/components/Pictogram.svelte';
  import type { Transaction } from '#lib/api.ts';
  import type { ClassificationItem } from '../classification/types.ts';
  let {
    entry,
    categories,
    accept,
    disabled,
  }: {
    entry: Transaction;
    categories: ClassificationItem[];
    accept: (id: string) => void;
    disabled: boolean;
  } = $props();
  const advice = $derived(entry.advice);
  const category = $derived(categories.find((c) => c.id === advice?.category_id));
</script>

{#if advice?.conflict}
  <span class="conflict">
    Conflicting or archived choices · Review individually {advice.rules.join(', ')}
  </span>
{:else if category && advice}
  <button class="button suggestion" {disabled} onclick={() => accept(category.id)}>
    <Pictogram name={category.name} />
    <span>
      Use {category.name} · {advice.rules.length
        ? 'Rule · ' + advice.rules.join(', ')
        : 'History'}{advice.support ? ' · ' + advice.support + ' recorded' : ''}
    </span>
  </button>
{/if}

<style>
  .conflict {
    color: var(--review-ink);
    background: var(--review-fill);
    display: block;
    padding: 0.3rem;
  }
  .suggestion {
    display: inline-flex;
    align-items: center;
    gap: 0.4rem;
    text-align: left;
    background: var(--status-fill);
    color: var(--status-ink);
    border-color: var(--accent);
    font-weight: 600;
  }
  button {
    white-space: normal;
    overflow-wrap: anywhere;
    max-width: 100%;
    margin-top: 0.25rem;
  }
</style>
