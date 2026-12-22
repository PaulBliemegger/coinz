import type { ImportDuplicateReason, ImportRow } from '#lib/api.ts';

export function duplicateExplanation(
  reason: ImportDuplicateReason,
  row: ImportRow,
  idMapped: boolean,
): string {
  switch (reason.kind) {
    case 'same_file_fields':
      return `CSV row ${reason.other_record} has the same date, description, and amount. ${
        idMapped
          ? 'This row’s mapped transaction ID is blank.'
          : 'This row has no mapped transaction ID.'
      }`;
    case 'recorded_entry':
      if (row.more_candidates)
        return 'More than 20 entries resemble this row. Only the first 20 are shown. Leave it out if you cannot identify a match.';
      return row.candidates.length > 1
        ? `This row resembles ${row.candidates.length} entries already in Coinz. Compare their dates, descriptions, and amounts in the list below.`
        : 'This row resembles an entry already in Coinz.';
    case 'same_file_id':
      return `Transaction ID “${row.external_id}” also appears in CSV row ${reason.other_record}.`;
    case 'recorded_id_conflict':
      return `Transaction ID “${row.external_id}” was already imported for this source with a different date, description, or amount.`;
    case 'same_file_entry_reference':
      return 'This Coinz entry reference appears more than once in the CSV.';
    case 'recorded_entry_reference_conflict':
      return 'This Coinz entry reference was already restored with different details.';
    case 'recorded_file_row_conflict':
      return 'The same file and row number were previously reviewed with different mapped details.';
  }
}
