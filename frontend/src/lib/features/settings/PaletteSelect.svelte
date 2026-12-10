<script lang="ts">
  import { palettes, parsePalette, type Palette } from '#lib/palette.ts';

  let { value, onchange }: { value: Palette; onchange: (palette: Palette) => void } = $props();
</script>

<label>
  Color palette
  <select
    {value}
    onchange={(event) => {
      const palette = parsePalette(event.currentTarget.value);
      if (palette) onchange(palette);
    }}
  >
    {#each Object.entries(palettes) as [id, name] (id)}
      <option value={id}>{name}</option>
    {/each}
  </select>
</label>
