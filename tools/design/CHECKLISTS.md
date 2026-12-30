# Design System Checklists

Review of the app against its approved page, [22-shortcuts.html](../../docs/guides/design/22-shortcuts.html), from the
screenshots `mise run design:shots` takes of the real app on the sample shortcuts (`tools/design/shots/`). Every row was
checked by opening the screenshot and the page's same state (2026-12-29).

Legend: ✓ as the page · ✗ differs (see Note).

| State          | Item                                                                                | Seen | Note                                                                                            |
| -------------- | ----------------------------------------------------------------------------------- | ---- | ----------------------------------------------------------------------------------------------- |
| All            | 860 × 520, hairlines, the filter pill, the status line and the keys that apply      | ✓    |                                                                                                 |
| All            | Weights: headings and the pane's title semibold, names medium                       | ✗    | all draw as regular; older than this page (TODO.md)                                             |
| `01-list`      | The front app first, _In Front_, its totals per status and its count                | ✓    |                                                                                                 |
| `01-list`      | One-line rows; the first is selected by a fill, without a bar                       | ✓    |                                                                                                 |
| `02-search`    | Matched keys in mauve; zsh, neovim and VS Code with `layers`                        | ✓    |                                                                                                 |
| `03-free-keys` | The Free Keys band first, then the keys in even rows, then the matches              | ✓    |                                                                                                 |
| `04-details`   | Clash, other uses, where it works, where it is defined, how to change it            | ✓    | _How to Change_ gives Keyclash's advice, as the spec says; the page shows Ghostty's config file |
| `05-move`      | Old → new keys, _Free_, a row of eight free keys for each of four modifier sets     | ✓    | the page leaves out a set with none free; the sample's `fn` has some                            |
| `06-plan`      | Old keys struck, new keys after them, _Copy Change List_ and _Remove_ in the footer | ✓    |                                                                                                 |
| `07-filter`    | Statuses with icons and counts, then the apps by group, search at the bottom        | ✓    | says _Active Now_, as the headings do; the page says _Around It_                                |
| `08-collapsed` | One band per app, 4 apart, _Expand_ and _Expand All_                                | ✓    | the apps after the active ones follow what is running on the machine                            |

## Sign-off

Not signed off. The owner writes this line after reviewing every screenshot.
