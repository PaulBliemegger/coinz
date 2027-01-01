<script lang="ts">
  import { MediaQuery } from 'svelte/reactivity';
  import Pictogram from './Pictogram.svelte';
  import type { Snippet } from 'svelte';
  import { escapeToCancel } from '../features/ledger/escape.ts';

  let {
    username,
    settingsActive,
    children,
  }: { username: string; settingsActive: boolean; children: Snippet } = $props();
  const compact = new MediaQuery('(max-width: 1000px)');
  const current = $derived(settingsActive && !compact.current);
  let trigger: HTMLButtonElement;
  let panel: HTMLElement;

  function position() {
    const rect = trigger.getBoundingClientRect();
    const beside = trigger.closest('nav.collapsed') !== null && window.innerWidth > 1000;
    panel.style.setProperty('--anchor-left', `${beside ? rect.right + 12 : rect.left}px`);
    panel.style.setProperty(
      '--anchor-bottom',
      `${window.innerHeight - (beside ? rect.bottom : rect.top - 8)}px`,
    );
  }

  function dismissOnFocus(event: FocusEvent) {
    if (
      event.target instanceof Node &&
      !trigger?.contains(event.target) &&
      !panel?.contains(event.target)
    )
      panel?.hidePopover();
  }
  function resize() {
    if (!panel?.matches(':popover-open')) return;
    if (trigger.getClientRects().length) position();
    else panel.hidePopover();
  }
</script>

<svelte:window onresize={resize} onfocusin={dismissOnFocus} />
<button
  type="button"
  id="account-trigger"
  class="account-trigger"
  title={username}
  aria-label={current ? `Settings, account controls for ${username}` : username}
  aria-current={current ? 'page' : undefined}
  popovertarget="account-menu"
  bind:this={trigger}
>
  <Pictogram name={current ? 'settings' : 'account'} destination foil={current} size={20} />
  <span>{current ? 'Settings' : username}</span>
  <svg
    class="chevron"
    viewBox="0 0 16 16"
    fill="none"
    stroke="currentColor"
    stroke-width="1.5"
    aria-hidden="true"
  >
    <path d="m4 10 4-4 4 4" />
  </svg>
</button>
<section
  id="account-menu"
  class="user-menu"
  popover="auto"
  aria-label="Account controls"
  bind:this={panel}
  onbeforetoggle={(event) => {
    if (event.newState === 'open') position();
  }}
  use:escapeToCancel={() => {
    panel.hidePopover();
    trigger.focus();
  }}
>
  {@render children()}
</section>

<style>
  .account-trigger {
    display: flex;
    align-items: center;
    gap: 0.45rem;
    width: 100%;
    padding: 0.45rem 0.5rem;
    border: 0;
    background: transparent;
    color: var(--ink);
    text-align: left;
    font-size: 0.94rem;
  }
  .account-trigger:hover,
  .account-trigger[aria-current],
  .account-trigger:has(+ :popover-open) {
    background: var(--soft);
  }
  .account-trigger span {
    flex: 1;
    min-width: 0;
    overflow: hidden;
    text-overflow: ellipsis;
    white-space: nowrap;
  }
  .account-trigger .chevron {
    width: 16px;
  }
  .user-menu {
    display: none;
    position: fixed;
    inset: auto auto max(8px, var(--anchor-bottom)) clamp(8px, var(--anchor-left), 100vw - 15.5rem);
    width: min(15rem, 100vw - 16px);
    max-height: max(0px, calc(100dvh - var(--anchor-bottom) - 8px));
    margin: 0;
    padding: 0.75rem;
    overflow: auto;
    border: 1px solid var(--line);
    border-radius: 0.75rem;
    background: var(--paper);
    color: var(--ink);
    box-shadow: 0 0.5rem 1.5rem #0002;
  }
  .user-menu :global(button.button) {
    display: flex;
    align-items: center;
    justify-content: flex-start;
    gap: 0.55rem;
    text-align: left;
  }
  .user-menu:popover-open {
    display: grid;
    gap: 0.5rem;
  }
  @media (min-width: 1001px) {
    :global(nav.collapsed) .account-trigger {
      justify-content: center;
    }
    :global(nav.collapsed) .account-trigger :is(span, .chevron) {
      display: none;
    }
  }
</style>
