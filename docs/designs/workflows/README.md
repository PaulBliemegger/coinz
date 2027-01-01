# Coinz visual handoff

Proposed views for [#44](https://github.com/PaulBliemegger/coinz/issues/44), [#45](https://github.com/PaulBliemegger/coinz/issues/45) and [#46](https://github.com/PaulBliemegger/coinz/issues/46). Start with the issue and the current repository guidance. These synthetic concepts illustrate intent. Keep the original `coinz-stack.svg` and use the current Coinz palettes and typography as the starting point.

## Applying the concepts

Prefer the colours in the running app when a board differs. Adapt the layout, spacing, controls and accents to make frequent actions easier. For example, a desktop selection panel can become a bottom sheet on a phone. Keep quick choices stable during a session and check that long labels, keyboard focus and contrast work in both appearances. Verify calculations, keyboard behaviour and copy against the tickets. Update affected specs and verification evidence alongside each implementation.

## Category icon guide

Use one local SVG per pictogram. Suggested treatment includes rounded plum outlines (#493742), a small foil face (#f0d7b6 through #e6c6d6 to #bdd6d0) and a contrasting light contour on dark paper. Keep text labels. Start with 16–20 px in rows, 24–32 px in quick choices and 48–96 px for illustrations.

| Category | Pictogram |
|---|---|
| Housing | House |
| Utilities & communication | Plug and signal |
| Groceries | Basket |
| Eating out | Cup and saucer |
| Transport | Tram |
| Health | Medical cross |
| Personal care | Pump bottle |
| Shopping | Bag |
| Leisure | Ticket |
| Accommodation | Bed |
| Vacation or Travel | Suitcase |
| Gifts & donations | Gift |
| Salary | Payslip |
| Other income | Incoming coin |
| Clothing | Hanger |
| Education | Graduation cap |
| Fees & Taxes | Stamped receipt |
| Household | Table lamp |
| Insurance | Shield |
| Sports & Fitness | Dumbbell |
| Technology | Laptop |
| Cash | Banknote |
| Custom fallback | Folder |

This inventory does not change starter data or merge categories. Use a presentation fallback for unmatched names. Any future MCC suggestion should resolve to a category first. Use the chosen category's icon after overrides. No automatic transfer treatment for cash.

## Compact category management · #47

Give each row an icon, a wrapping category name that opens Edit, and one trailing action menu for Edit, Archive and Delete. Keep the menu aligned at narrow widths with long names such as Utilities & communication. Give each menu a category-specific accessible name. Support keyboard activation, Escape and focus return. Preserve the existing deletion impact preview and confirmation. Verify with synthetic data at 320 and 390 CSS pixels and desktop width.

## View references

### [everyday-icons · #47](https://github.com/PaulBliemegger/coinz/issues/47)

Use the dark contour and small foil fills here over faint gradient outlines in later screens.

![everyday-icons](everyday-icons.webp)

### [illustrations · #54](https://github.com/PaulBliemegger/coinz/issues/54)

Reserve the faceless visor stack for completion and use the folded spreadsheet for progress.

![illustrations](illustrations.webp)

### [focus · #48](https://github.com/PaulBliemegger/coinz/issues/48)

Keep quick choices in fixed positions. Leave room for long names, skips and failed saves.

![focus](focus.webp)

### [list · #49](https://github.com/PaulBliemegger/coinz/issues/49)

Keep Apply to selection distinct from a rule preview. Show all matches before saving a rule (#50).

![list](list.webp)

### [mobile · #47](https://github.com/PaulBliemegger/coinz/issues/47)

Link import receipt to the scoped queue. Keep navigation labelled and check long names at 390px.

![mobile](mobile.webp)

### [progress · #54](https://github.com/PaulBliemegger/coinz/issues/54)

Hide all reward surfaces when disabled. Show verified rule outcomes only (#52, #53).

![progress](progress.webp)

### [budget · #55](https://github.com/PaulBliemegger/coinz/issues/55)

Show summary first (#51). Preview the real total including preserved targets before annual distribution (#56).

![budget](budget.webp)

### [trends · #57](https://github.com/PaulBliemegger/coinz/issues/57)

Compare matching periods. Separate spending without targets.

![trends](trends.webp)

### Implemented foil accents

Category pictograms and active navigation use the coin mark’s apricot, blush
and sea-glass gradient on details such as a basket rim, cup bowl or chart bar.
The app uses lower-luminance stops in dark appearance to keep contours legible.
Inactive navigation keeps the same outline without the fill. Cash has a note
pictogram and unmatched category names use a folder. The Overview bars and
Trends category labels share the same pictograms; chart colours retain their
existing meaning.

### Running-app references

Chromium captures from a disposable synthetic account. The short desktop
account views use a 1200×520 viewport and the phone views use 375 CSS pixels.

- Account controls [before the fix](review/account-before.webp),
  [after the fix](review/account-short-light.webp), and
  [beside the collapsed rail](review/account-collapsed-dark.webp).
- Settings in [desktop light](review/settings-desktop-light.webp) and
  [phone dark](review/settings-phone-dark.webp).
- Categorise List with [two selected on desktop](review/list-desktop-light.webp)
  and the [group index above details on phone](review/list-phone-dark.webp).
- Focus and the active Categorise icon in [light](review/focus-icons-light.webp)
  and [dark](review/focus-icons-dark.webp), and the
  [Trends category pictogram](review/trends-icons-dark.webp).
- [Label swatches and saved chips on desktop](review/label-colours-desktop-dark.webp),
  including two named labels that share Teal, and the
  [phone picker in light appearance](review/label-colours-phone-light.webp).
