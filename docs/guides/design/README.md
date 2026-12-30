# Design system brainstorm, 2026-10-12

The approved pages of the Plan 8 design sessions with the owner, kept as the visual record behind the decisions.
Each decision is written out, with its reasons, in the comments of its task in [TODO.md](../../../TODO.md) (Plan 8
tasks). Open a page in a browser; fonts and icons load from Google Fonts and unpkg.

The owner's Stitch screens are the reference; where a page deviates, it says why. Pages after 01 load `01-list.html`
unchanged and add only their new part with a script, so the list they show is the approved one. They show the old
knowledge base: what still holds is the window, the colours, the keycaps, the action panel and the empty view. The
current screens are in 22-shortcuts.html (ADR 0009); the pages of the removed screens are in the git history.

| Page                                   | Screen     | What it settled                                                                                                                                                                                                                                                                                                                              |
| -------------------------------------- | ---------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| [01-list.html](01-list.html)           | 01 List    | The list in the owner's design: Catppuccin Macchiato, 14 pt window, hairlines, small type, tiles, the mauve bar, ⌘1–⌘9 row shortcuts                                                                                                                                                                                                         |
| [02-actions.html](02-actions.html)     | 02 Actions | One action component (Raycast layout); primary/secondary per entry type, mapped by each screen onto ↵ / ⌘↵ / ⇧⌘↵; Links… and More… submenus                                                                                                                                                                                                  |
| [03-empty.html](03-empty.html)         | 03 Empty   | Raycast's empty view as is; Refresh ↵ (also covers 10 No index)                                                                                                                                                                                                                                                                              |
| [18-keycaps.html](18-keycaps.html)     | All        | One 20 × 20 cap per key, 2 apart, Inter 10 / 400; a 42 pt row key slot; the link count an outlined pill (2026-10-19; supersedes the keycaps and link chip of 01-chips and of the pages that load 01-list)                                                                                                                                    |
| [19-colours.html](19-colours.html)     | All        | Seven omarchy community themes on the approved list: **Neon Dusk** (the owner's pick; github.com/daniel-felipe/omarchy-neon-dusk-theme), Archwave, Azure Glow, Aetheria, Monokai, Sapphire, Nagai Poolside, beside kbx's own colours. They became selectable theme files (spec 2026-10-19-themes); kbx's own colours stay the default, `kbx` |
| [22-shortcuts.html](22-shortcuts.html) | Shortcuts  | The shortcuts panel on sample data: 860 × 520, band headings (32 pt), single-line rows (36 pt), status icons, details/move split (36 %), filter popover, free keys, plan view and collapsed apps                                                                                                                                             |

`requested-*.png` are the owner's Stitch screens the proposals were compared against.
