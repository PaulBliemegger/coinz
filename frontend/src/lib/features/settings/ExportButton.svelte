<script lang="ts">
  import { downloadExport } from '#lib/api.ts';
  let { filename, label }: { filename: string; label: string } = $props();
  let busy = $state(false);
  let error = $state('');
  async function download() {
    busy = true;
    error = '';
    try {
      await downloadExport(filename);
    } catch (cause) {
      error = cause instanceof Error ? cause.message : 'Download failed.';
    } finally {
      busy = false;
    }
  }
</script>

<button type="button" class="button" disabled={busy} onclick={download}>
  {busy ? 'Downloading…' : label}
</button>
{#if error}<p role="alert">{error}</p>{/if}
