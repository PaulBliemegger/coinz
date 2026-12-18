<script lang="ts">
  import { localDate, money } from '#lib/money.ts';

  let { remaining, month }: { remaining: string; month: string } = $props();
  let over = $derived(remaining.startsWith('-'));
  let completed = $derived(month < localDate().slice(0, 7));
</script>

<strong class:over class:under={completed && !over && remaining !== '0'}>
  {#if remaining === '0'}
    At target
  {:else}
    {money(over ? remaining.slice(1) : remaining)}
    {over ? 'over' : completed ? 'under' : 'left'}
  {/if}
</strong>

<style>
  .over {
    color: var(--danger-ink);
  }
  .under {
    color: var(--status-ink);
  }
</style>
