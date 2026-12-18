<script lang="ts">
  import { dateLabel } from '#lib/regional.ts';
  import ClassificationEditor from '#lib/features/classification/ClassificationEditor.svelte';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import { money } from '#lib/money.ts';
  import type { ImportPattern } from './patterns.ts';

  let {
    patterns,
    catalog,
    oncatalogchanged,
    onbusy,
    disabled,
    onapply,
  }: {
    patterns: ImportPattern[];
    catalog: ClassificationCatalog;
    oncatalogchanged: () => Promise<void>;
    onbusy: (busy: boolean) => void;
    disabled: boolean;
    onapply: (pattern: ImportPattern, categoryId: string) => Promise<void>;
  } = $props();

  const id = $props.id();
</script>

<section aria-label="Suggested groups">
  <h3>Suggested groups</h3>
  <p class="muted">Review the matches and choose a category to apply to the group.</p>
  {#each patterns as pattern (pattern.phrase)}
    <details class="pattern">
      <summary>“{pattern.phrase}” · {pattern.rows.length} entries</summary>
      <ul class="rule-list">
        {#each pattern.rows as row (row.record)}
          <li class="rule-example">
            <span>{row.description} · {dateLabel(row.date)}</span>
            <span>{money(row.amount_cents, true)}</span>
          </li>
        {/each}
      </ul>
      <ClassificationEditor
        {catalog}
        {oncatalogchanged}
        {disabled}
        category={null}
        labels={[]}
        categoryOnly
        categoryFallback="Choose a category"
        name={`entries matching “${pattern.phrase}”`}
        idPrefix={`${id}-${pattern.rows[0].record}`}
        onchange={async (change) => {
          if (change.action === 'set_category' && change.category_id)
            await onapply(pattern, change.category_id);
        }}
        {onbusy}
      />
    </details>
  {/each}
</section>

<style>
  section {
    margin: 1rem 0;
  }
  .pattern {
    border-bottom: 1px solid var(--line);
    overflow-wrap: anywhere;
  }
  summary {
    display: list-item;
    align-content: center;
    min-height: 44px;
    cursor: pointer;
  }
  .rule-list {
    margin: 0;
  }
  .rule-list > li {
    padding: 0.5rem 0;
  }
  .pattern :global(.classification-editor) {
    margin: 0.75rem 0;
  }
</style>
