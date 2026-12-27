<script lang="ts">
  let { name }: { name: string } = $props();
  const paths: Record<string, string> = {
    housing: 'M3 11 12 3l9 8v10H3zM10 21v-7h4v7',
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
  const key = $derived(name.trim().toLowerCase());
</script>

<svg
  viewBox="0 0 24 24"
  width="21"
  height="21"
  aria-hidden="true"
  fill="none"
  stroke="currentColor"
  stroke-width="1.7"
  stroke-linecap="round"
  stroke-linejoin="round"
>
  <circle fill="var(--icon-foil)" stroke="none" cx="13" cy="13" r="8" /><path
    d={paths[key === 'travel' ? 'vacation' : key] ?? 'M3 6h7l2 3h9v11H3Z'}
  />
</svg>

<style>
  svg {
    flex: none;
  }
</style>
