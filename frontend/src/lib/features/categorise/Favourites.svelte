<script lang="ts">
  import type { ClassificationItem } from '../classification/types.ts';
  let {
    categories,
    pins,
    change,
    restoreFocus,
    busy,
  }: {
    categories: ClassificationItem[];
    pins: string[];
    restoreFocus: () => void;
    change: (pins: string[]) => void;
    busy: boolean;
  } = $props();
  let dialog = $state<HTMLDialogElement>();
  let filter = $state('');
</script>

<button
  class="button quiet"
  disabled={busy}
  onclick={() => {
    filter = '';
    dialog?.showModal();
  }}
>
  Favourites
</button>
<dialog bind:this={dialog} onclose={restoreFocus} aria-label="Pin favourite categories">
  <form method="dialog">
    <div><strong>Favourites · {pins.length}/6</strong><button class="button">Done</button></div>
    <p>Pin in shortcut order on this browser. Frequent categories fill the remaining slots.</p>
    <input
      type="search"
      aria-label="Find favourites"
      placeholder="Find a category"
      bind:value={filter}
    />
    <section>
      {#each categories.filter((c) => c.name
          .toLowerCase()
          .includes(filter.trim().toLowerCase())) as category (category.id)}
        {@const position = pins.indexOf(category.id)}
        <label>
          <input
            type="checkbox"
            checked={position >= 0}
            disabled={position < 0 && pins.length === 6}
            onchange={() =>
              change(
                position < 0 ? [...pins, category.id] : pins.filter((id) => id !== category.id),
              )}
          />
          {category.name}
          {#if position >= 0}<kbd>{position + 1}</kbd>{/if}
        </label>
      {:else}<p>No matching categories.</p>{/each}
    </section>
  </form>
</dialog>

<style>
  dialog {
    width: min(26rem, 94vw);
    padding: 1rem;
    background: var(--paper);
    color: var(--ink);
    border: 1px solid var(--line);
    border-radius: 1rem;
  }
  div,
  label {
    display: flex;
    gap: 0.6rem;
    align-items: center;
    min-height: 44px;
  }
  div {
    justify-content: space-between;
  }
  section {
    max-height: 48dvh;
    overflow: auto;
    margin-top: 0.5rem;
  }
  label {
    overflow-wrap: anywhere;
    cursor: pointer;
  }
  input[type='checkbox'] {
    width: 20px;
    min-height: 20px;
    flex: none;
  }
  kbd {
    margin-left: auto;
  }
</style>
