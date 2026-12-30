---
# The design tokens: the only place a design value is written. The app reads this front matter at start
# (crates/kbx-app/src/ui/design.rs). Sizes are points.
# The theme kbx uses when config.toml names none. Colours live in theme files:
# crates/kbx-app/assets/themes/<id>.yaml, seeded into ~/.config/kbx/themes/.
theme: kbx
typography:
  ui: Inter
  mono: JetBrains Mono
  roles:
    search: { family: ui, size: 15, weight: 400 }
    title: { family: ui, size: 13, weight: 500 }
    description: { family: ui, size: 12, weight: 400 }
    label: { family: ui, size: 12, weight: 500 }
    section: { family: ui, size: 10, weight: 600 }
    footer: { family: ui, size: 11, weight: 400 }
    count: { family: mono, size: 11, weight: 400 }
    keycap: { family: ui, size: 10, weight: 400, line_height: 16 }
    heading: { family: ui, size: 15, weight: 600, line_height: 24 }
    body: { family: ui, size: 13, weight: 400, line_height: 20 }
    empty_title: { family: ui, size: 15, weight: 500 }
    empty_text: { family: ui, size: 13, weight: 400 }
    notice: { family: ui, size: 13, weight: 500 }
rounded:
  window: 14
  row: 6
  chip: 4
  tile: 4
  pill: 6
  popover: 14
spacing:
  scale: { xxs: 2, xs: 4, sm: 8, md: 12, lg: 16, xl: 24, xxl: 32 }
  header: { gap: 12 }
  list: { pad: 8, gap: 4 }
  row: { pad_x: 12, gap: 12, trailing_gap: 12, tags_gap: 8 }
  pane: { split_pad_y: 16, gap: 12, header_gap: 8 }
  footer: { gap: 16, item_gap: 8, left_gap: 8 }
  panel: { pad: 4, row_pad_x: 8, row_gap: 8, section_pad_top: 8, section_pad_x: 8, section_pad_bottom: 4, rule_margin: 4, search_pad_x: 12, search_gap: 8, crumb_pad_x: 12, crumb_gap: 4, swatch_gap: 2 }
  pill: { pad_x: 8, pad_y: 4, gap: 8 }
  chip: { link_gap: 4 }
  keycap: { gap: 2 }
  empty: { pad_x: 16, icon_gap: 12, title_gap: 4 }
  notice: { gap: 12, hint_gap: 8, bottom: 48 }
components:
  window: { width: 860, height: 520 }
  header: { height: 56, icon: 20, pill_icon: 15, pill_max_width: 220, pill_min_width: 160 }
  row: { struck_alpha: 0.6 }
  keycap: { height: 20, width: 20, word_width: 28 }
  tile: { small_icon: 13, mini: 18, mini_icon: 12, alpha: 0.15 }
  panel: { width: 220, filter_width: 230, row: 28, search: 36, crumb: 26, max_height: 300, chevron: 14, search_icon: 16, crumb_icon: 12, check: 14, swatch: 8 }
  footer: { height: 40, dot: 6, dot_glow: 6, dot_glow_alpha: 0.7 }
  split: { details: 0.36 }
  shortcuts: { row: 36, heading: 32, heading_gap_top: 8, heading_gap_bottom: 4, group: 24, app_icon: 20, status_icon: 12, chevron: 14 }
  empty: { icon: 56, text_max_width: 420 }
  notice: { width: 340, icon: 20, check: 13, ring_fill: 0.2, ring_border: 0.4 }
  border: { hairline: 1 }
---

# Design system

How kbx looks. The **approved pages** ([docs/guides/design/](docs/guides/design/README.md)) are the visual contract:
where this text and a page differ, the page wins and this text is fixed. Page 22 is the shortcuts panel; 01, 02, 03, 18
and 19 show the look it keeps, on the old knowledge base. [PRODUCT.md](PRODUCT.md) says what kbx is for; Raycast is the
reference for behaviour. Read this file before any UI change.

Every value lives in one place:

| What                                   | Where                                                                                                              | Read by                                                          |
| -------------------------------------- | ------------------------------------------------------------------------------------------------------------------ | ---------------------------------------------------------------- |
| Type, radii, spacing, sizes            | This file's front matter (the design tokens)                                                                       | the app (`ui/design.rs`)                                         |
| Colours                                | Theme files: [`crates/kbx-app/assets/themes/`](crates/kbx-app/assets/themes/), seeded into `~/.config/kbx/themes/` | the app (`theme.rs`); the front matter names the default, `kbx`  |
| Actions, keys, words, app icons        | [`crates/kbx-app/assets/catalog.toml`](crates/kbx-app/assets/catalog.toml)                                         | the app (`catalog.rs`); `~/.config/kbx/config.toml` overrides it |
| GPUI Kit's theme                       | Built from the active theme by `theme::gpui`                                                                       | GPUI Kit's own components                                        |
| What reaches what when a value changes | [`tools/design/CHANGE-MAP.md`](tools/design/CHANGE-MAP.md)                                                         | whoever changes a value                                          |

`theme::legibility` checks every shipped theme's contrast in a test; `mise run design:validate` scores the comparison
palettes; `mise run design:shots` captures the app on the sample shortcuts for comparison with page 22.

## 1. Visual Theme & Atmosphere

A calm, dark launcher in Catppuccin Macchiato: a navy panel with 14 pt corners floating over the desktop, flat
surfaces close in tone, hairlines only under the header and above the footer. Hierarchy comes from the apps' heading
bands, type weight and the selected row's fill, never from boxes. Colour is reserved for meaning: a status, the keys that
match the search, and the footer's dot. Always dark.

## 2. Color Palette & Roles

The roles, by name. Their values come from the active theme (below); kbx's are kbx's own:

| Role       | Job                                                                                                                                                                          |
| ---------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `window`   | The panel                                                                                                                                                                    |
| `mantle`   | Keycaps; popovers                                                                                                                                                            |
| `crust`    | A darker layer the themes define; no surface uses it                                                                                                                         |
| `selected` | The selected row, heading and panel row; popover borders                                                                                                                     |
| `hover`    | A hovered row or heading                                                                                                                                                     |
| `badge`    | The heading bands; the filter pill; keycaps on the darker popover and notice surfaces                                                                                        |
| `code`     | GPUI Kit's muted and editor backgrounds                                                                                                                                      |
| `edge`     | Hairlines (faint at 10 %)                                                                                                                                                    |
| `ring`     | The panel's 1 pt outline (text at 8 %)                                                                                                                                       |
| `text`     | Names, the query, values                                                                                                                                                     |
| `muted`    | Descriptions, labels, keycap text                                                                                                                                            |
| `faint`    | Tertiary text: placeholders, counts, group labels, a row's detail; icons in the header                                                                                       |
| accents    | `red` (Clashes Here), `peach` (Clashes in Another App), `yellow` (May Clash), `mauve` (Planned, matched keys, caret), `green` (free, ready), `blue` (an app without an icon) |

- **Statuses** each have their own icon, never a colour alone, and a tooltip with the name and what it means:
  `triangle-alert` Clashes Here, `layers` Clashes in Another App, `circle-question-mark` May Clash, `pencil` Planned.
  The headings, the rows, the details and the filter use the same four.
- **App icons:** an app's own icon; zsh, neovim, the `fn` layer, macOS and Raycast have the catalog's Lucide icon on a
  mauve tile. An app without an icon gets a blue tile.

**Themes**: the colours come from a theme file, a base24 (or base16) scheme in
`~/.config/kbx/themes/`, where kbx seeds its eight (kbx, Neon Dusk, Archwave, Azure Glow, Aetheria, Monokai,
Sapphire, Nagai Poolside; page 19) and never overwrites one. kbx maps a scheme onto the roles by each colour's base24
meaning (base00 window, base01 badge, base02 selected, base03 faint, base04 muted, base05 text, base10 and base11 the
darker layers, base08–base0E the accents, base0E the main accent `mauve`); a file's `kbx:` section pins any role
exactly. config.toml names the theme (`theme = "neon-dusk"`, kbx without one) and may override single roles in
`[colors]`. ⌘K → Theme… lists the files and previews each as the selection moves; ↵ keeps and saves one, Esc
restores the one in use. A theme below the legibility rules still loads, with a notice saying why.

## 3. Typography Rules

Inter for the interface and keycaps, JetBrains Mono for counts; both bundled (`crates/kbx-app/assets/fonts`), ligatures
off wherever mono text is drawn. Small, dense type: names 13 medium, details and descriptions 12, labels 12 medium, the
footer 11, group labels 10 semibold uppercase; the query 15; the pane's heading 15 semibold. The type roles are the front
matter's `typography.roles`.

**Spacing** follows the GPUI Kit Design Guides' ramp, `spacing.scale`: 2 · 4 · 8 · 12 · 16 · 24 · 32. A gap is chosen
by what it separates: parts of one control 4, related controls 8 (a label and its keys), one content group 12,
separate groups 16 (footer items), sections 24, region boundaries 32; the keys of one shortcut sit 2 apart. The window
has one content edge, `content_inset()` = the list's padding 8 + a row's 12 = 20: the header, rows, footer, pane and
notice all start and end on it, so the filter pill, the rows' keys and the footer's keys line up. A control with its own
fill (a selected row, the filter pill) lets the fill reach into the margin by its padding; its contents stay on the edge.
The action panel, a separate surface, has its own 12 (4 + 8). A test fails on any spacing value off the ramp, except the
notice's clearance above the footer, 48.

## 4. Component Stylings

Each component is one file in `crates/kbx-app/src/ui/`, and matches a part of an approved page:

- **App heading** (`app_heading.rs`; 22-shortcuts): a 32 pt band with 6 pt corners on `badge`: a chevron, the app's
  20 pt icon, its name, _In Front_ or _Active Now_, a total per status (zeros left out), the number of shortcuts. A click
  collapses or expands it. The heading of the rows on screen stays at the top while they scroll.
- **Shortcut row** (`shortcut_row.rs`; 22-shortcuts): one 36 pt line: the name, its group or description in `faint`,
  status icons, key caps. The keys that match the search are mauve. A planned move strikes the old keys through and
  shows the new ones after them. The selected row is a fill, without a bar. A tooltip gives the full name only when it is
  cut off.
- **Status icon** (`status_icon.rs`; 22-shortcuts): a 12 pt icon in its status's colour, with a count on a heading.
- **Free Keys** (`shortcuts_view/list.rs`; 22-shortcuts): a band as an app's with a green check, then the free keys as
  caps. Its tooltip says that they are free as far as kbx knows.
- **Keycap** (`keycap.rs`; 18-keycaps): one 20 × 20 cap per key, 2 apart (`⌘` `K`, `⇧` `⌘` `.`); a word key
  (`esc`) 28 wide; Inter 10 / 400.
- **Header** (`header.rs`): 56 tall, a hairline under it; the magnifier; the query at 15; the filter pill (sliders, the
  filter's name, `⌘ P`), never narrower than `pill_min_width`.
- **Footer** (`footer.rs`): 40 tall, a hairline over it; left the status line (`● Ready • N results`); right the keys
  that apply to the selected line, 16 apart, each label 8 from its keys; counts in tabular digits.
- **Pane** (`shortcuts_view/details.rs`, `move_pane.rs`; 22-shortcuts): the right 36 %, a hairline on its left; the
  name, app and keys, then sections with the same icons as the rows. A move shows the new keys, what uses them and
  free keys to click.
- **Action panel** (`action_panel.rs`; 02-actions, 22-shortcuts): mantle, 14 pt corners, 220 wide (the filter 230),
  28 pt rows, search at the bottom, sections by a hairline, a `‹` header on the themes; rows take the hover fill.
- **Empty view** (`empty_view.rs`; 03-empty): one 56 pt icon, a 15 pt title, a sentence.
- **Notice** (`notice.rs`; 01-list): bottom right above the footer, _Copied to clipboard_ with a `⌘V` hint.

## 5. Layout Principles

One size, 860 × 520. The header, the list and the footer; the pane takes 36 % of the list's width when it is open. The
search has the keyboard at all times but in the move pane, so typing always searches. Esc closes the first of: the move
pane, the open panel, the details; then it hides kbx. Search fields of the panels sit at the bottom (Raycast).

## 6. Depth & Elevation

Flat. Only three things float: the panel itself (the system's window shadow and a 1 pt ring), popovers (GPUI Kit's
popover shadow) and the notice. The footer's dot glows; nothing else has a shadow.

## Adaptations

Where kbx departs from Raycast or from its own earlier pages, and why:

- **Heading bands instead of small section labels:** with some 3,000 rows, an app must stand out while scrolling (owner,
  2026-12-29).
- **No bar on the selected row:** the band and the fill are enough (owner, 2026-12-29).
- **Rows of 36 pt on one line** instead of 56 on two: more of them fit.
- **One window size:** ⌘⇧F is gone in the first version (owner, 2026-12-29).
- **Lucide icons** for Material ones: the set GPUI Kit ships.
- **Always dark** (D1).

## Evidence

`tools/design/shots/` holds the app captured on the sample shortcuts by `mise run design:shots`, one PNG per state;
`tools/design/CHECKLISTS.md` records each state's checklist against page 22.
