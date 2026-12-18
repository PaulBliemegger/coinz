<script lang="ts">
  import { page } from '$app/state';
  import './palettes.css';
  import './app.css';
  import App from '#lib/App.svelte';
  let { children } = $props();
</script>

{#if page.data.view}
  <App view={page.data.view} />
{/if}
{@render children()}
