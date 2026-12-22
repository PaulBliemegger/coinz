<script lang="ts">
  import { copy } from '#lib/voice.ts';
  import { dateLabel } from '#lib/regional.ts';
  import { money } from '#lib/money.ts';
  import type { ClassificationCatalog } from '#lib/features/classification/types.ts';
  import { operatorNames, type HistoryRuleSuggestion, type RuleLink } from './types.ts';

  let {
    suggestions,
    catalog,
    disabled,
    onedit,
    onpreview,
  }: {
    suggestions: HistoryRuleSuggestion[];
    catalog: ClassificationCatalog;
    disabled: boolean;
    onedit: (suggestion: HistoryRuleSuggestion, trigger: HTMLButtonElement) => void;
    onpreview: (rule: RuleLink, trigger: HTMLButtonElement) => void;
  } = $props();
</script>

<section class="rule-suggestions" aria-label="Rule suggestions from history">
  {#if !suggestions.length}
    <p role="status">
      No repeated descriptions or shared phrases found in uncategorized entries. {copy.noPatterns}
    </p>
  {:else}
    <p class="muted" role="status">
      {suggestions.length}
      {suggestions.length === 1 ? 'suggestion' : 'suggestions'} from recorded history. {copy.patternsFound}
    </p>
    <ul class="rule-list">
      {#each suggestions as suggestion (`${suggestion.operator}:${suggestion.pattern}`)}
        {@const category = catalog.categories.find((item) => item.id === suggestion.category_id)}
        <li class="history-suggestion">
          <div>
            <h3>
              {suggestion.pattern.toUpperCase()} · {suggestion.uncategorized_count} uncategorized entries
            </h3>
            <p class="muted">
              Description {operatorNames[suggestion.operator]} “{suggestion.pattern}” · All sources
              and manual entries{suggestion.match_count > suggestion.uncategorized_count
                ? ` · ${suggestion.match_count} matches in total`
                : ''}
            </p>
            {#if suggestion.conflicting_rules.length}
              <p class="rule-conflict">
                Rules suggest different categories for this group. Review
                {suggestion.conflicting_rules.map((rule) => rule.name).join(', ')}.
              </p>
            {:else if suggestion.covered_by}
              <p>Covered by {suggestion.covered_by.name}.</p>
            {:else if category}
              <p>Suggested category · {category.name}</p>
            {/if}
            <ul class="history-samples" aria-label="Example uncategorized entries">
              {#each suggestion.examples as entry (entry.id)}
                <li class="rule-example">
                  <span>
                    {entry.description}<small class="muted"> · {dateLabel(entry.date)}</small>
                  </span>
                  <span>{money(entry.amount_cents, true)}</span>
                </li>
              {/each}
            </ul>
          </div>
          {#if suggestion.covered_by}
            {@const rule = suggestion.covered_by}
            <button
              class="button"
              {disabled}
              onclick={(event) => onpreview(rule, event.currentTarget)}
            >
              Preview history<span class="sr-only"> for {suggestion.pattern}</span>
            </button>
          {:else}
            <button
              class="button"
              {disabled}
              onclick={(event) => onedit(suggestion, event.currentTarget)}
            >
              Edit draft<span class="sr-only"> for {suggestion.pattern}</span>
            </button>
          {/if}
        </li>
      {/each}
    </ul>
  {/if}
</section>

<style>
  .history-suggestion > div {
    flex: 1 1 20rem;
  }
  h3 {
    margin: 0;
  }
  .history-samples {
    list-style: none;
    margin: 0;
    padding: 0;
  }
</style>
