const lines = {
  login: [
    'Financial responsibility. Allegedly.',
    'Spreadsheets, but with a personality.',
    'Let’s see where it all went.',
    'Your money. Your business. Literally.',
    'Making cents of it all.',
  ],
  home: [
    'Your month, minus the mental maths.',
    'The numbers have called a meeting.',
    'A month in review. No slides, promise.',
  ],
  insights: [
    'The plot thickens. Literally.',
    'Let’s see what the charts have to say.',
    'Finally, a use for the x-axis.',
  ],
  entries: [
    'The receipts have entered the chat.',
    'Dear diary, but with decimals.',
    'Receipts, assemble.',
  ],
  imports: [
    'Outsource the boring bits.',
    'Give copy and paste the day off.',
    'CSV files. We speak fluent comma.',
  ],
  organize: [
    'A place for everything. In theory.',
    'A little structure for the chaos.',
    'Chaos has met its match.',
  ],
  budgets: [
    'A little optimism, expressed in numbers.',
    'Every month gets a rough draft.',
    'A plan. With an edit button.',
  ],
  settings: [
    'The fine art of fiddling with things.',
    'Make yourself at home. Move a decimal separator.',
    'Strong opinions about dates? Excellent.',
  ],
};

export function tagline(place: keyof typeof lines): string {
  const options = lines[place];
  return options[Math.floor(Math.random() * options.length)];
}

export const copy = {
  loading: 'Counting beans…',
  firstEntry: 'Even the longest ledger starts with one entry.',
  emptyLedger: 'Suspiciously peaceful in here.',
  noMatches: 'We looked everywhere. Even under the couch.',
  noImports: 'Maybe money does grow on trees. We still need the CSV.',
  noRules: 'Repetition? In this economy?',
  search: 'Find that suspicious coffee…',
  description: 'Emergency croissant',
  category: 'The snack department',
  label: 'Operation holiday',
  rule: 'The coffee situation',
  mapped: 'The columns are on speaking terms.',
  patternsFound: 'We’ve seen this episode before.',
  noPatterns: 'So much for déjà vu.',
};
