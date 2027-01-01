<script lang="ts">
  import CoinMark from './CoinMark.svelte';
  import type { Snippet } from 'svelte';
  import { resolve } from '$app/paths';

  import { MediaQuery } from 'svelte/reactivity';
  import { onMount } from 'svelte';
  import { afterNavigate } from '$app/navigation';
  import { api, type EntriesPage } from '#lib/api.ts';
  import { escapeToCancel } from '../features/ledger/escape.ts';
  let {
    view,
    month,
    settings,
    refresh,
    add,
    importcsv,
    actionsDisabled,
    account,
  }: {
    view: string;
    month: string | null;
    settings: () => void;
    refresh: number;
    add: () => void;
    importcsv: () => void;
    actionsDisabled: boolean;
    account: Snippet;
  } = $props();
  let collapsed = $state(false);
  let more = $state(false);
  let toggle = $state<HTMLButtonElement>();
  let updated = $state(0);
  let count = $state<number>();
  let menu = $state<HTMLElement>();
  function dismiss(event: Event) {
    if (more && event.target instanceof Node && !menu?.contains(event.target)) more = false;
  }
  onMount(() => {
    const update = () => updated++;
    window.addEventListener('coinz-sorted', update);
    return () => window.removeEventListener('coinz-sorted', update);
  });
  $effect(() => {
    if (!compact.current) more = false;
  });
  afterNavigate(() => {
    more = false;
  });
  function close() {
    if (more) {
      more = false;
      toggle?.focus();
    }
  }
  $effect(() => {
    void updated;
    void refresh;
    void view;
    let active = true;
    count = undefined;
    api<EntriesPage>('/entries?unsorted=true&page_size=1')
      .then((data) => {
        if (active) count = data.unsorted_count;
      })
      .catch(() => {});
    return () => {
      active = false;
    };
  });
  const compact = new MediaQuery('(max-width:1000px)');
  const addShortcut = $derived(view === 'home' || view === 'entries');
  const destinations = $derived([
    [
      'home',
      'Overview',
      resolve(month ? `/?month=${month}` : '/'),
      'M3 11 12 3l9 8v10H3Z M9 21v-7h6v7',
    ],
    [
      'insights',
      'Trends',
      resolve(month ? `/insights?month=${month}` : '/insights'),
      'M3 19V5m0 14h18M6 14l4-5 4 2 6-7',
    ],
    [
      'budgets',
      'Budget',
      resolve(month ? `/budgets?month=${month}` : '/budgets'),
      'M4 5h16v15H4zM4 10h16M8 3v4m8-4v4M8 15h4',
    ],
    ['entries', 'Ledger', resolve('/entries'), 'M4 3h16v18H4zM8 3v18m4-13h4m-4 5h4'],
    ['categorise', 'Categorise', resolve('/categorise'), 'M3 6h7l2 3h9v11H3zM8 14l3 3 6-6'],
    ['imports', 'Imports', resolve('/imports'), 'M12 3v12m-5-5 5 5 5-5M4 15v6h16v-6'],
    [
      'category',
      'Categories',
      resolve('/organize?section=category'),
      'M3 3h7v7H3zM14 3h7v7h-7zM3 14h7v7H3zM14 14h7v7h-7z',
    ],
    ['label', 'Labels', resolve('/organize?section=label'), 'M3 4h10l9 9-9 9-10-10zM8 8h1'],
    [
      'rules',
      'Rules',
      resolve('/organize?section=rules'),
      'M4 6h16M4 12h16M4 18h16M8 4v4m8 2v4m-6 2v4',
    ],
  ] as const);
  const mobileOrder = [
    'home',
    'entries',
    'categorise',
    'budgets',
    'insights',
    'imports',
    'category',
    'label',
    'rules',
  ];
  const ordered = $derived(
    compact.current
      ? [...destinations].sort((a, b) => mobileOrder.indexOf(a[0]) - mobileOrder.indexOf(b[0]))
      : destinations,
  );
</script>

<svelte:window onpointerdown={dismiss} onfocusin={dismiss} />
<nav
  bind:this={menu}
  aria-label="Main navigation"
  class:collapsed
  class:more
  use:escapeToCancel={close}
>
  {#if !compact.current}
    <div class="brand">
      <a href={resolve(month ? `/?month=${month}` : '/')} class="wordmark" aria-label="coinz home">
        <CoinMark /><span>coinz.</span>
      </a>
      <button
        class="collapse"
        aria-expanded={!collapsed}
        aria-label={collapsed ? 'Expand sidebar' : 'Collapse sidebar'}
        onclick={() => (collapsed = !collapsed)}
      >
        {collapsed ? '»' : '«'}
      </button>
    </div>
  {/if}
  <div class="destinations">
    {#if !compact.current}
      <div class="global-actions">
        <button
          id="add-transaction"
          class="button primary"
          aria-label="Add transaction"
          title="Add transaction"
          aria-keyshortcuts={addShortcut ? 'Plus Shift+F2' : undefined}
          disabled={actionsDisabled}
          onclick={add}
        >
          {#if addShortcut && !collapsed}
            <kbd aria-hidden="true">+</kbd>
          {:else}
            <svg viewBox="0 0 24 24" aria-hidden="true"><path d="M12 5v14M5 12h14" /></svg>
          {/if}
          <span>Add transaction</span>
        </button>
        <button
          aria-label="Import CSV"
          title="Import CSV"
          disabled={actionsDisabled}
          onclick={importcsv}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M12 3v12m-5-5 5 5 5-5M4 15v6h16v-6" />
          </svg>
          <span>Import CSV</span>
        </button>
      </div>
    {/if}
    {#each ordered as [id, name, path, icon] (id)}
      {#if !compact.current && (id === 'entries' || id === 'category')}
        <div class="divider"><span>{id === 'entries' ? 'Transactions' : 'Organise'}</span></div>
      {/if}
      {#if compact.current && id === 'insights'}
        <button
          class:active={mobileOrder.indexOf(view) >= 4}
          bind:this={toggle}
          aria-expanded={more}
          onclick={() => (more = !more)}
        >
          <svg viewBox="0 0 24 24" aria-hidden="true">
            <path d="M4 12h1m6 0h1m6 0h1" stroke-width="4" />
          </svg>
          More
        </button>
      {/if}
      <!-- eslint-disable svelte/no-navigation-without-resolve -- Each destination is resolved above. -->
      <a
        href={path}
        aria-current={view === id ? 'page' : undefined}
        aria-label={name}
        title={id === 'categorise' && count !== undefined
          ? `${count} unsorted across all entries`
          : name}
        class:extra={!['home', 'entries', 'categorise', 'budgets'].includes(id)}
      >
        <svg viewBox="0 0 24 24" aria-hidden="true">
          {#if view === id}<circle class="foil" cx="12" cy="12" r="10" />{/if}<path d={icon} />
        </svg>
        <span>{name}</span>
        {#if id === 'categorise' && count !== undefined}<small aria-hidden="true">
            {count}
          </small>{/if}
      </a>
      <!-- eslint-enable svelte/no-navigation-without-resolve -->
    {/each}
  </div>
  <button
    class="extra settings"
    aria-label="Open Settings"
    title="Settings"
    onclick={() => {
      if (compact.current) close();
      settings();
    }}
  >
    <svg viewBox="0 0 24 24" aria-hidden="true">
      <circle cx="12" cy="12" r="8" /><circle cx="12" cy="12" r="3" />
    </svg><span>Settings</span>
  </button>
  <div class="extra account" inert={compact.current && !more}>{@render account()}</div>
</nav>

<style>
  nav {
    position: fixed;
    inset: 0 auto 0 0;
    z-index: 4;
    width: 12rem;
    overflow: auto;
    background: var(--paper);
    padding: 0.5rem;
    border-right: 1px solid var(--line);
  }
  nav a,
  nav button {
    display: flex;
    width: 100%;
    gap: 0.6rem;
    align-items: center;
    padding: 0.5rem;
    min-height: 44px;
    background: transparent;
    border: 0;
    border-radius: 0.65rem;
    color: var(--ink);
    text-decoration: none;
    font-size: 0.94rem;
  }
  .brand {
    display: flex;
    align-items: center;
    margin-bottom: 0.45rem;
  }
  nav .wordmark {
    font-size: 1.5rem;
    gap: 0.3rem;
    padding-inline: 0.3rem;
  }
  nav .collapse {
    width: auto;
  }
  .global-actions {
    margin-bottom: 0.5rem;
    padding-bottom: 0.5rem;
    border-bottom: 1px solid var(--line);
  }
  nav .primary {
    background: var(--accent);
    color: var(--accent-text, var(--paper));
  }
  nav .primary:hover {
    filter: brightness(1.07);
    font-weight: inherit;
  }
  .foil {
    fill: var(--icon-foil);
    stroke: none;
  }
  svg {
    flex: none;
    width: 20px;
    height: 20px;
    fill: none;
    stroke: currentColor;
    stroke-width: 1.75;
    stroke-linecap: round;
    stroke-linejoin: round;
  }
  nav .active,
  nav [aria-current],
  a:hover,
  button:hover {
    background: var(--soft);
    font-weight: 700;
  }
  small {
    font-variant-numeric: tabular-nums;
    color: var(--accent);
    margin-left: auto;
  }
  @media (min-width: 1001px) {
    nav {
      display: flex;
      flex-direction: column;
    }
    .divider {
      margin: 0.85rem 0.4rem 0.3rem;
      padding-top: 0.7rem;
      border-top: 1px solid var(--line);
      font-size: 0.875rem;
      font-weight: 600;
      color: var(--muted);
    }
    .destinations {
      flex: 1;
      min-height: 0;
      overflow-y: auto;
      scrollbar-width: thin;
    }
    .brand,
    .settings,
    .account {
      flex: none;
    }
    nav .settings {
      border-top: 1px solid var(--line);
      border-radius: 0;
    }
    .collapsed .brand {
      flex-direction: column-reverse;
    }
    .collapsed .divider {
      padding: 0;
      margin: 0.5rem;
    }

    nav.collapsed {
      width: 4rem;
    }
    .collapsed a > span,
    .collapsed button > span,
    .collapsed .divider span,
    .collapsed small {
      display: none;
    }
    .collapsed :is(a, button) {
      justify-content: center;
    }
    nav .collapse {
      justify-content: end;
      font-size: 1.4rem;
    }
    :global(.app-shell:has(nav.collapsed)) {
      padding-left: 4rem;
    }
  }
  @media (max-width: 1000px) {
    nav {
      inset: auto 0 0;
      width: 100%;
      padding: 0.35rem 0.25rem calc(0.35rem + env(safe-area-inset-bottom));
      display: flex;
      flex-wrap: wrap;
      border: 0;
      border-top: 1px solid var(--line);
      max-height: 70dvh;
    }
    .destinations {
      display: contents;
    }
    nav a,
    nav button {
      flex: 1 1 1px;
      justify-content: center;
      flex-direction: column;
      gap: 0.12rem;
      padding: 0;
      min-width: 0;
      width: auto;
      font-size: clamp(0.75rem, 3.55vw, 0.9rem);
      position: relative;
    }
    nav a:nth-of-type(3) {
      flex-grow: 1.28;
    }
    nav .collapse,
    nav:not(.more) .extra {
      display: none;
    }
    nav .extra {
      order: -1;
      flex: 0 0 33.333%;
      min-height: 56px;
    }
    nav .account {
      flex: 0 0 100%;
      min-height: 0;
      border-top: 1px solid var(--line);
    }
    nav.more::before {
      content: '';
      flex-basis: 100%;
      border-top: 1px solid var(--line);
      margin: 0.3rem 0;
    }
    small {
      position: absolute;
      top: -0.2rem;
      left: 60%;
      font-size: 0.75rem;
      background: var(--paper);
      border-radius: 0.5rem;
      padding-inline: 0.15rem;
    }
  }
</style>
