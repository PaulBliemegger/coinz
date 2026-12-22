<script lang="ts">
  import type { Snippet } from 'svelte';

  let { pending, label, children }: { pending: boolean; label: string; children: Snippet } =
    $props();
</script>

<div class="report-frame" class:pending>
  <div class="report-content" inert={pending}>
    {@render children()}
  </div>
  {#if pending}<p class="muted" role="status">{label}</p>{/if}
</div>

<style>
  .report-frame {
    display: grid;
    min-width: 0;
  }
  .report-content,
  p {
    grid-area: 1 / 1;
    min-width: 0;
  }
  .pending {
    min-block-size: var(--report-loading-height, 0px);
  }
  /* Keep the last layout in flow while removing stale values and links from view. */
  .pending .report-content {
    visibility: hidden;
  }
  p {
    align-self: start;
    padding-block: 0.75rem;
  }
  @media (prefers-reduced-motion: no-preference) {
    .report-frame:not(.pending) > .report-content {
      animation: reveal-report 140ms ease-out;
    }
    @keyframes reveal-report {
      from {
        opacity: 0.75;
      }
    }
  }
</style>
