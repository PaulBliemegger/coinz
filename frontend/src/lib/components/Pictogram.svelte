<script lang="ts">
  let {
    name,
    destination = false,
    foil = true,
    size = 21,
  }: {
    name: string;
    destination?: boolean;
    foil?: boolean;
    size?: number;
  } = $props();
  // SVG paint servers are document-scoped, even when the path is inside the same icon.
  const gradient = $props.id();
  const categoryPaths: Record<string, string> = {
    housing: 'M2 11 12 2l10 9M4 10v11h16V10M10 21v-7h4v7',
    'utilities & communication':
      'M4 10h10v4a5 5 0 0 1-10 0zM6 10V5m6 5V5M9 19v3M16 3q5 1 5 6m-5-2q2 0 2 2',
    groceries: 'M2 10h20l-3 10H5zM6 10l4-7m8 7-4-7M9 13v4m6-4v4',
    'eating out': 'M3 6h13v6a6 6 0 0 1-6 6H9a6 6 0 0 1-6-6zM16 8h3a3 3 0 0 1 0 6h-3M2 21h19',
    transport: 'M5 5h14v13H5zM5 12h14M9 2h6m-3 0v3M8 18l-3 4m11-4 3 4M8 15h1m6 0h1',
    health: 'M9 3h6v6h6v6h-6v6H9v-6H3V9h6z',
    'personal care': 'M7 9h10v12H7zM10 9V5h4v4m-2-4V2h6M10 14h4',
    shopping: 'M5 8h14l2 13H3zM9 11V6a3 3 0 0 1 6 0v5',
    leisure: 'M3 5h18v5a2 2 0 0 0 0 4v5H3v-5a2 2 0 0 0 0-4zM15 8v2m0 4v2',
    accommodation: 'M3 5v15m0-4h18v4m0-4v-5H3m3 0V8h4v3',
    vacation: 'M3 7h18v13H3zM9 7V4h6v3m-8 0v13m10-13v13',
    'gifts & donations': 'M4 11h16v10H4zM3 7h18v4H3zM12 21V7c-10 0-4-9 0 0 4-9 10 0 0 0',
    salary: 'M5 3h14v18H5zM9 8h6m-6 4h3m-3 4h6',
    'other income': 'M12 2v10L8 8m4 4 4-4M5 10a8 8 0 1 0 14 0',
    clothing: 'M10 6a2 2 0 1 1 2 2v3L2 18h20l-10-7',
    education: 'M2 9l10-5 10 5-10 5zM6 11v6q6 5 12 0v-6M22 9v8',
    'fees & taxes': 'M5 3h14v18l-4-2-3 2-3-2-4 2zM9 7h6m-6 5 2 2 4-4',
    household: 'M7 3h10l4 10H3zM12 13v8m-5 0h10m0-8v4',
    insurance: 'M4 6l8-3 8 3q0 12-8 15Q4 18 4 6zM9 11l2 3 5-5',
    'sports & fitness': 'M5 6h4v12H5zM15 6h4v12h-4zM9 12h6M2 9v6m20-6v6',
    cash: 'M2 5h20v14H2zM5 8h2m10 8h2M14 12a2 2 0 1 1-4 0 2 2 0 1 1 4 0z',
    technology: 'M5 5h14v12H5zM2 19h20',
  };
  const folder = 'M3 6h7l2 3h9v11H3Z';
  const categoryAccents: Record<string, string> = {
    housing: 'M2 11 12 2l10 9-2 2-8-7-8 7Z',
    'utilities & communication': 'M4 10h10v4a5 5 0 0 1-10 0Z',
    groceries: 'M2 10h20l-3 10H5Z',
    'eating out': 'M3 6h13v6a6 6 0 0 1-6 6H9a6 6 0 0 1-6-6Z',
    transport: 'M5 5h14v7H5Z',
    health: categoryPaths.health,
    'personal care': 'M7 9h10v12H7Z',
    shopping: 'M5 8h14l2 13H3Z',
    leisure: 'M12 5h9v5a2 2 0 0 0 0 4v5h-9Z',
    accommodation: 'M4 12h17v4H4Z',
    vacation: 'M3 7h18v13H3Z',
    'gifts & donations': 'M4 11h16v10H4Z',
    salary: 'M5 3h14v18H5Z',
    'other income': 'M5 10a8 8 0 1 0 14 0l-2 2a5 5 0 1 1-10 0Z',
    clothing: 'm12 11 10 7H2Z',
    education: 'M2 9l10-5 10 5-10 5Z',
    'fees & taxes': 'M5 3h14v18l-4-2-3 2-3-2-4 2Z',
    household: 'M7 3h10l4 10H3Z',
    insurance: 'M4 6l8-3 8 3q0 12-8 15Q4 18 4 6Z',
    'sports & fitness': 'M5 6h4v12H5zM15 6h4v12h-4Z',
    cash: 'M2 5h20v14H2Z',
    technology: 'M5 5h14v12H5Z',
  };
  const navPaths: Record<string, [string, string]> = {
    home: [categoryPaths.housing, categoryAccents.housing],
    insights: ['M3 20h18M4 20v-5h4v5m2 0V11h4v9m2 0V5h4v15', 'M16 5h4v15h-4Z'],
    budgets: ['M3 8h17v12H3zM3 8l13-4 2 4m2 4h-5v4h5', 'M3 8h17v12H3Z'],
    entries: [
      'M3 4h6l3 2 3-2h6v15h-6l-3 2-3-2H3zm9 2v15M6 9h3m-3 4h3m6-4h3m-3 4h3',
      'M12 6l3-2h6v15h-6l-3 2Z',
    ],
    categorise: ['M3 5h9l7 7-8 8-8-8zm4 4h1m8-4 5 5v4l-6 6', 'M3 5h9l7 7-8 8-8-8Z'],
    imports: [
      'M12 3v11m-4-4 4 4 4-4M7 12H5l-2 5v4h18v-4l-2-5h-2M3 17h5l1 2h6l1-2h5',
      'M3 17h5l1 2h6l1-2h5v4H3Z',
    ],
    category: ['m3 8 9-5 9 5-9 5zm0 4 9 5 9-5M3 16l9 5 9-5', 'm3 8 9-5 9 5-9 5Z'],
    label: ['M3 4h10l8 8-9 9-9-9zm4 4h1', 'M3 4h10l8 8-9 9-9-9Z'],
    rules: [
      'M4 12h5m0 0 7-7m-7 7 7 7m-7-7h7M20 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0m0 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0m0 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
      'M20 5a2 2 0 1 1-4 0 2 2 0 1 1 4 0m0 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0m0 7a2 2 0 1 1-4 0 2 2 0 1 1 4 0',
    ],
    settings: [
      'M10 3h4l1 3 3-1 2 3-2 3v2l2 3-2 3-3-1-1 3h-4l-1-3-3 1-2-3 2-3v-2L4 8l2-3 3 1Z M15 12a3 3 0 1 0-6 0 3 3 0 1 0 6 0Z',
      'M10 3h4l1 3 3-1 2 3-2 3v2l2 3-2 3-3-1-1 3h-4l-1-3-3 1-2-3 2-3v-2L4 8l2-3 3 1Z M15 12a3 3 0 1 0-6 0 3 3 0 1 0 6 0Z',
    ],
    logout: ['M10 3H4v18h6m-2-9h13m-4-4 4 4-4 4', 'M4 3h6v18H4Z'],
    account: [
      'M15 7a3 3 0 1 1-6 0 3 3 0 1 1 6 0ZM5 20v-2a7 7 0 0 1 14 0v2Z',
      'M5 20v-2a7 7 0 0 1 14 0v2Z',
    ],
  };
  const normal = $derived(name.trim().toLowerCase());
  const key = $derived(normal === 'travel' ? 'vacation' : normal);
  const fallbackAccent = 'M3 12h18v8H3Z';
  const geometry = $derived(
    destination
      ? Object.hasOwn(navPaths, key)
        ? navPaths[key]
        : [folder, fallbackAccent]
      : Object.hasOwn(categoryPaths, key)
        ? [categoryPaths[key], categoryAccents[key]]
        : [folder, fallbackAccent],
  );
</script>

<svg
  viewBox="0 0 24 24"
  width={size}
  height={size}
  aria-hidden="true"
  focusable="false"
  fill="none"
  stroke="currentColor"
  stroke-width="1.7"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  {#if foil}
    <defs>
      <linearGradient id={gradient} x1="2" y1="3" x2="22" y2="21" gradientUnits="userSpaceOnUse">
        <stop class="apricot" />
        <stop class="blush" offset=".52" />
        <stop class="sea-glass" offset="1" />
      </linearGradient>
    </defs>
    <path d={geometry[1]} fill={`url(#${gradient})`} stroke="none" fill-rule="evenodd" />
  {/if}
  <path d={geometry[0]} />
</svg>

<style>
  svg {
    flex: none;
  }
  .apricot {
    stop-color: light-dark(#f0d7b6, #aa8055);
  }
  .blush {
    stop-color: light-dark(#e6c6d6, #956c88);
  }
  .sea-glass {
    stop-color: light-dark(#bdd6d0, #577d72);
  }
</style>
