<script lang="ts">
  import { suggestedCategories, suggestedLabels } from './types.ts';

  let {
    categories = $bindable(),
    labels = $bindable(),
    disabled = false,
  }: { categories: string[]; labels: string[]; disabled?: boolean } = $props();
</script>

<div class="setup-columns">
  <fieldset>
    <legend>Categories · choose any</legend>
    {#each suggestedCategories as item (item)}
      <label class="setup-choice">
        <input type="checkbox" value={item} bind:group={categories} {disabled} />{item}
      </label>
    {/each}
  </fieldset>
  <fieldset>
    <legend>Optional labels</legend>
    {#each suggestedLabels as item (item)}
      <label class="setup-choice">
        <input type="checkbox" value={item} bind:group={labels} {disabled} />{item}
      </label>
    {/each}
  </fieldset>
</div>
