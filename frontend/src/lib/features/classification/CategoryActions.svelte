<script lang="ts">
  import { escapeToCancel } from '../ledger/escape.ts';
  import Pictogram from '#lib/components/Pictogram.svelte';
  import type { ClassificationItem } from './types.ts';
  let {
    item,
    busy,
    edit,
    archive,
    previewDeletion,
  }: {
    item: ClassificationItem;
    busy: boolean;
    edit: (item: ClassificationItem) => void;
    archive: (item: ClassificationItem) => void;
    previewDeletion: (item: ClassificationItem) => void;
  } = $props();
  let open = $state(false);
  let trigger: HTMLButtonElement;
  function close() {
    if (open) {
      open = false;
      trigger.focus();
    }
  }
</script>

<div
  class="category-row"
  use:escapeToCancel={close}
  onfocusout={(e) => {
    if (e.relatedTarget instanceof Node && !e.currentTarget.contains(e.relatedTarget)) open = false;
  }}
>
  <Pictogram name={item.name} />
  <button class="name" disabled={busy} aria-label={'Edit ' + item.name} onclick={() => edit(item)}>
    {item.name}{item.archived ? ' · Archived' : ''}
  </button>
  <button
    bind:this={trigger}
    class="button quiet"
    aria-label={'Actions for ' + item.name}
    aria-expanded={open}
    disabled={busy}
    onclick={() => (open = !open)}
  >
    •••
  </button>
  {#if open}<div class="menu">
      <button
        class="button quiet"
        disabled={busy}
        onclick={() => {
          close();
          edit(item);
        }}
      >
        Edit
      </button>
      <button
        class="button quiet"
        disabled={busy}
        onclick={() => {
          close();
          archive(item);
        }}
      >
        {item.archived ? 'Restore' : 'Archive'}
      </button>
      <button
        class="button quiet"
        disabled={busy}
        onclick={() => {
          close();
          previewDeletion(item);
        }}
      >
        Delete
      </button>
    </div>{/if}
</div>

<style>
  .category-row {
    display: grid;
    grid-template-columns: auto minmax(0, 1fr) auto;
    align-items: center;
    gap: 0.5rem;
    width: 100%;
    position: relative;
  }
  .name {
    background: none;
    color: var(--ink);
    border: none;
    overflow-wrap: anywhere;
    min-height: 44px;
    text-align: left;
  }
  .menu {
    position: absolute;
    right: 0;
    top: 100%;
    background: var(--paper);
    border: 1px solid var(--line);
    border-radius: 0.7rem;
    z-index: 2;
    display: grid;
    padding: 0.4rem;
    box-shadow: 0 0.4rem 1rem #0002;
  }
</style>
