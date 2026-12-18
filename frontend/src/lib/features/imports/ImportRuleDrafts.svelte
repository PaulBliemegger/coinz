<script lang="ts">
  import { dateLabel } from '#lib/regional.ts';
  import type { Source } from '#lib/api.ts';
  import { money } from '#lib/money.ts';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import {
    importRuleDraftKey,
    operatorNames,
    type ImportRuleDraft,
  } from '#lib/features/rules/types.ts';

  let {
    drafts,
    catalog,
    sources,
    onedit,
    ondismiss,
  }: {
    drafts: ImportRuleDraft[];
    catalog: ClassificationCatalog;
    sources: Source[];
    onedit: (draft: ImportRuleDraft) => void;
    ondismiss: (draft: ImportRuleDraft) => void;
  } = $props();
  const headingId = $props.id();
</script>

<section class="import-rule-drafts" aria-labelledby={headingId}>
  <h2 id={headingId}>Suggested rule drafts</h2>
  <ul class="rule-list">
    {#each drafts as draft (importRuleDraftKey(draft))}
      {@const category = catalog.categories.find((item) => item.id === draft.category_id)}
      {@const labels = catalog.labels.filter((item) => draft.label_ids.includes(item.id))}
      {@const source = sources.find((item) => item.id === draft.source_id)}
      <li>
        <div>
          <strong>{draft.description}</strong>
          <p>
            <span class="condition">{operatorNames[draft.operator ?? 'equals']}</span> · {draft.source_id
              ? (source?.name ?? 'Import source')
              : 'All sources and manual entries'}
          </p>
          {#if category}<p>Set category to {category.name}</p>{/if}
          {#if labels.length}<p>
              Add {labels.length === 1 ? 'label' : 'labels'}
              {labels.map((label) => label.name).join(', ')}
            </p>{/if}
          <details class="rule-explanation">
            <summary>{draft.entry_count} matching imported entries</summary>
            {#each draft.examples as entry (entry.id)}
              <div class="rule-example">
                <span>{entry.description} · {dateLabel(entry.date)}</span>
                <span>{money(entry.amount_cents, true)}</span>
              </div>
            {/each}
            {#if draft.entry_count > draft.examples.length}
              <p>Showing {draft.examples.length} examples.</p>
            {/if}
          </details>
        </div>
        <div class="draft-actions">
          <button
            type="button"
            class="button"
            aria-label={`Edit draft for ${draft.description}`}
            onclick={() => onedit(draft)}
          >
            Edit draft
          </button>
          <button
            type="button"
            class="button quiet"
            aria-label={`Dismiss draft for ${draft.description}`}
            onclick={() => ondismiss(draft)}
          >
            Dismiss
          </button>
        </div>
      </li>
    {/each}
  </ul>
</section>

<style>
  .import-rule-drafts {
    margin-top: 1.5rem;
  }

  .condition {
    text-transform: capitalize;
  }

  .draft-actions {
    display: flex;
    flex-wrap: wrap;
    gap: 0.5rem;
  }
</style>
