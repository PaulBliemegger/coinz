<script lang="ts">
  import { tick } from 'svelte';
  import LabelChip from '../classification/LabelChip.svelte';
  import type { ClassificationItem } from '../classification/types.ts';
  import { moveHighlight, searchNames } from './search.ts';

  let {
    items,
    pending,
    disabled,
    stage,
    restoreFocus,
  }: {
    items: ClassificationItem[];
    pending: string;
    disabled: boolean;
    stage: (id: string) => void;
    restoreFocus: () => void;
  } = $props();
  let dialog: HTMLDialogElement;
  let search = $state('');
  let index = $state(0);
  let field: HTMLInputElement;
  const matches = $derived(searchNames(items, search));
  const inline = $derived(
    items.length <= 5 ? items : items.filter((item, i) => i < 4 || item.id === pending),
  );

  export async function open() {
    if (disabled || !items.length || dialog.open) return;
    search = '';
    index = 0;
    dialog.showModal();
    await tick();
    field.focus();
  }

  function cancel() {
    dialog.close();
    restoreFocus();
  }

  function choose(id: string) {
    dialog.close();
    stage(id);
  }
  async function key(event: KeyboardEvent) {
    if (event.isComposing || event.keyCode === 229) return;
    if (event.key === 'Escape') {
      event.preventDefault();
      cancel();
    } else if (event.key === 'Enter' && matches[index]) {
      event.preventDefault();
      if (!event.repeat) choose(matches[index].id);
    } else {
      index = moveHighlight(event, matches.length, index);
      await tick();
      if (event.defaultPrevented)
        dialog.querySelector('.highlight')?.scrollIntoView({ block: 'nearest' });
    }
  }
</script>

{#if items.length}
  <div class="pills" role="group" aria-label="Add one label">
    {#each inline as item (item.id)}
      <button
        type="button"
        class="label-chip"
        data-color={item.color}
        aria-pressed={pending === item.id}
        {disabled}
        onclick={() => stage(item.id)}
      >
        {item.name}
      </button>
    {/each}
    <button
      type="button"
      class="button quiet"
      aria-keyshortcuts="@"
      aria-haspopup="dialog"
      {disabled}
      onclick={open}
    >
      {items.length > 5 ? 'More labels' : 'Find label'} <kbd>@</kbd>
    </button>
    {#if pending}<button type="button" class="button quiet" {disabled} onclick={() => stage('')}>
        Clear label
      </button>{/if}
  </div>
{/if}
<dialog
  bind:this={dialog}
  aria-label="Find label"
  oncancel={(event) => {
    event.preventDefault();
    cancel();
  }}
>
  <div class="line">
    <h3>Find label</h3>
    <button class="button quiet" onclick={cancel}>Cancel</button>
  </div>
  <input
    type="search"
    aria-label="Search labels"
    placeholder="Search labels"
    bind:this={field}
    bind:value={search}
    oninput={() => (index = 0)}
    onkeydown={key}
    role="combobox"
    aria-expanded="true"
    aria-controls="focus-label-results"
    aria-autocomplete="list"
    aria-activedescendant={matches[index] ? 'focus-label-' + index : undefined}
  />
  <div class="matches" id="focus-label-results" role="listbox" aria-label="Matching labels">
    {#each matches as item, i (item.id)}
      <button
        type="button"
        role="option"
        aria-selected={i === index}
        id={'focus-label-' + i}
        class:highlight={i === index}
        class="button option"
        onclick={() => choose(item.id)}
      >
        <LabelChip {item} />{#if pending === item.id}<span>Pending</span>{/if}
      </button>
    {:else}<p>No matching labels.</p>{/each}
  </div>
</dialog>

<style>
  .pills,
  .line {
    display: flex;
    flex-wrap: wrap;
    align-items: center;
    gap: 0.4rem;
  }
  .line {
    justify-content: space-between;
  }
  h3 {
    margin: 0;
  }
  .pills .label-chip {
    border: 2px solid transparent;
    min-height: 44px;
    text-align: left;
  }
  .pills [aria-pressed='true'] {
    border-color: currentColor;
    font-weight: 700;
  }
  input {
    width: 100%;
    margin-block: 0.6rem;
  }
  .matches {
    max-height: 47dvh;
    overflow: auto;
    display: grid;
    gap: 0.2rem;
  }
  .option {
    justify-content: flex-start;
    text-align: left;
    white-space: normal;
  }
  .highlight {
    border-color: var(--accent);
    background: var(--soft);
  }
</style>
