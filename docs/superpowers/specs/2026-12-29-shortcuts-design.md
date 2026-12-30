# kbx becomes the shortcuts app — design

- Status: approved (owner, 2026-12-29)
- Date: 2026-12-29
- Look and behaviour: settled with the owner on a working mockup, `tmp/design/shortcuts-mockup.html`. It holds real
  shortcuts, so it is not committed. The first task of the plan redraws it with sample data as the approved page.

"My call" marks a choice the owner has not made themselves.

## Intent

One place on the Mac to see, search and reorganise every keyboard shortcut: the owner's own, macOS's and those of the
apps. Raycast's Hotkeys screen shows about nine rows and only the `fn` layer. Keyclash finds clashes and free keys, but
does not read zsh or neovim, does not know which shortcuts can be active together, and has no wide list.

The knowledge base moved to Raycast for good, because keeping it in two apps cost too much. kbx drops it and does only
this.

## Goals

- Answer "what can I press here?" at once: the front app's shortcuts come first, then those active around it.
- Find any shortcut by its name or by its keys.
- Show which shortcuts clash, judged by where each one is active.
- Find free keys, plan moves, and get a list of the changes to make.
- Load without being asked, and keep working when one source fails.

## Non-goals

- Editing any app's settings or config file. kbx plans; the owner or an agent applies.
- Running a shortcut. Keyclash's Peek and Raycast already do.
- A second window size, lanes, or a drawn keyboard (first version).
- Reading Raycast's hotkeys: they are encrypted. They come from a `raycast` section in the notes file.
- Changing the Raycast extension in the `kb` repository.

**It fails if** upkeep grows, if a key it calls free turns out to be used by a source it reads, or if it is slower than
typing.

## Approaches

| Approach                                 | Trade-off                                                                                |
| ---------------------------------------- | ---------------------------------------------------------------------------------------- |
| **A. Turn kbx into it** (owner's choice) | Reuses the panel, filter, actions, key caps, themes, packaging and gate. Keeps GPUI Kit. |
| B. A new, small Rust app                 | A clean start that ends close to A, after rebuilding packaging, checks and releases.     |
| C. A native Swift app                    | The least upkeep over the years; nothing carries over, and it reverses ADR 0008.         |

## The screen

The panel keeps its size (860 × 520), its hotkey (⌥K), its header, its footer and its look.

```text
┌──────────────────────────────────────────────────────────────┐
│ ⌕ Search Shortcuts or Keys…                  [ All Apps ⌘P ] │
├──────────────────────────────────────────────────────────────┤
│ ⌄ ▣ Ghostty  In Front                          ⚠ 2  ? 2   63 │
│   New Window  File                                    ⌃ ⌥ N  │
│   Toggle Full Screen  Window                     ⚠    fn F   │
│ › ▣ zsh  Active Now                                 ≋ 3   24 │
│ › ▣ Finder                                          ≋ 1  105 │
├──────────────────────────────────────────────────────────────┤
│ ● Ready • 2906 results     Details ↵  Move… ⌘E  Actions ⌘K   │
└──────────────────────────────────────────────────────────────┘
```

**Rows** are one line: the name, then its menu or description in `faint`, status icons, key caps. The key caps are
today's; keys that match the search turn mauve. The selected row is a fill only, without the mauve bar. A tooltip shows
the full name only when it is cut off.

**App headings** are filled bands with a chevron, the app's own icon, its name, _In Front_ or _Active Now_, a total per
status (zeros left out) and the number of shortcuts. The heading stays at the top while its rows scroll. Groups inside an
app ("Windows", "Search") are small labels. zsh, neovim, the `fn` layer and macOS get Lucide icons on a mauve tile.

**Order:** the front app, then what is active around it, then other apps: running ones first, then by name.

**Collapsing:** ← collapses the selected shortcut's app, → expands it, ⌘. toggles all, and a click on a heading toggles
that one. While the search has text, ← and → move its cursor instead. A
collapsed heading is a row: ↑↓ reach it, ↵ expands it. kbx opens with everything expanded, and a new search expands the
apps with matches; ⌘. still works on the results.

**Details (↵)** opens a pane on the right: clashes by status and who gets the keys, other uses of the same keys that do
no harm, where the shortcut works, where it is defined, how to change it, and a note when it is a macOS default that was
not read from the settings. Each heading has the icon the rows use.

**Statuses** each have their own icon, never a colour alone, with a tooltip saying what it means:

| Status                 | Icon (Lucide)    | Meaning                                                           |
| ---------------------- | ---------------- | ----------------------------------------------------------------- |
| Clashes Here           | `triangle-alert` | Shares its keys with a shortcut active at the same time, now      |
| Clashes in Another App | `layers`         | The same, but only while another app is in front                  |
| May Clash              | `circle-help`    | It depends on something kbx cannot see, such as the focused panel |
| Planned                | `pencil`         | A move is in the plan                                             |

**Filter (⌘P)** lists All Apps, the four statuses with their totals, then the apps in the list's order. It starts on All
Apps every time kbx opens.

**Actions (⌘K):** Details, Move…, Copy Keys, Copy Name, Open Where Defined (when it is a file), Collapse, Collapse All,
Copy Change List, Refresh (⌘R), Theme…, Quit. (My call: the copy and open actions.)

## Search

- Words are separated by spaces or `+`; every word must match, in any order.
- `cmd`, `shift`, `opt`, `ctrl`, `fn`, their other names (`alt`, `command`…) and their symbols match only keys.
- One character matches a key. A longer word matches a key's name, the shortcut's name, its app or its group.
- When the search is only modifiers, a **Free Keys** section comes first: the keys free with those modifiers in the
  filtered app, or else the front app.

## Contexts and clashes

Shortcuts clash only if they can be active together. The catalog declares the layers, and `config.toml` can override
them:

| Layer      | Members                         | Active                                   |
| ---------- | ------------------------------- | ---------------------------------------- |
| Everywhere | `fn` layer, then macOS, Raycast | Always; they get the keys before any app |
| App        | Every other app                 | While it is in front                     |
| Inside     | zsh, neovim                     | Inside a host: Ghostty or VS Code        |

An outer layer gets the keys before an inner one. For two shortcuts with the same keys, the first rule that fits wins:

1. They have the same name, or are one of the standard pairs macOS lists under its own name (⌘M, ⇧⌘/, and ⌘ with the backtick): **the
   same result**, no mark.
2. They belong to two different apps of the App layer, or one is in zsh and the other in neovim: **never active together**, no mark.
3. They are in the same app: **May Clash** for the apps the owner configures (VS Code, Ghostty, neovim, zsh, the `fn`
   layer, macOS). In any other app they are usually variants of one menu item: no mark, listed in Details.
4. The app where both are active (for zsh and neovim, the host) is not the one in front: **Clashes in Another App**.
5. VS Code gets the keys before zsh or neovim: **May Clash**, because Keyclash does not say when a VS Code shortcut
   applies.
6. Otherwise: **Clashes Here**.

A shortcut can carry more than one status. Keyclash's own list of conflicts is not used: 10 of its 18 clashes between
apps and system-wide shortcuts are false, because it drops `fn` from arrow keys.

Keys are compared as a set of modifiers plus a key. Sequences (`⌃X ⌃E`, `space s d`) compare in order. An outer
layer's shortcut on a sequence's first combination clashes with it, because the sequence can then never start. neovim tells `d` from `D`.

**Free** means that no source kbx reads uses the keys in any place where that app's shortcuts can be active. The text
says "Nothing kbx knows of uses these keys", because unread sources exist. Candidates are letters, digits and
punctuation.

## Planning a move

1. ⌘E on a shortcut opens the move in the details pane. Pressing a combination with ⌘, ⌃ or ⌥ captures it. Plain typing
   is text, so `fn g` or `space s d` can be typed: the `fn` layer and macOS take some keys before kbx sees them. (My call.)
2. The pane says at once whether the keys are free or what they clash with, in every place, and offers free keys to click.
3. ↵ adds the move to the plan and Esc cancels. A clash does not prevent it.
4. The row shows the old keys struck through, then the new ones. Every status and free key is computed as if the plan
   were applied.
5. In the Planned filter, ⌘↵ copies the change list and ⌘⌫ removes the selected move.

The change list is Markdown: app, shortcut, old keys, new keys, and where to change it. It takes the place from Keyclash's
`how_to_change`, or from the catalog for the owner's own sources.

A row that stands for spaces 1 to 10 moves as one: its modifiers change and its digits stay. After a refresh, a move whose
shortcut now has the new keys leaves the plan; one whose shortcut is gone stays, marked "Not found". (My calls.)

The plan is saved in `plan.json` in kbx's support directory. kbx writes only there, to its cache, and the chosen theme to
`config.toml`.

## Sources

Each source is read on its own, with a 10 s limit, off the main thread:

| Source     | How                                                                     | Gives                                      |
| ---------- | ----------------------------------------------------------------------- | ------------------------------------------ |
| Keyclash   | `keyclash --report --json`                                              | macOS and every app                        |
| `fn` layer | `~/.config/dots/hotkeys.json`                                           | The layer, with groups and descriptions    |
| Ghostty    | `ghostty +list-keybinds`                                                | Its shortcuts beyond its menus             |
| neovim     | `nvim --headless`, printing its global mappings that have a description | Mappings loaded at start                   |
| Notes      | the `_shortcuts` section of `~/.config/kodexb/sources/shortcuts.yaml`   | zsh, Raycast, and names for the other apps |

- **Keyclash:** its Karabiner rows are dropped, because the `fn` layer file replaces them. `--deep` is not used: it found
  34 more shortcuts out of 2,740 and needs the Accessibility permission. Only known arguments are ever passed, because an
  unknown one opens its window and never returns. A `schema_version` other than 1 is an error, not a guess.
- **Ghostty:** a combination that is also in its menus keeps the menu's name.
- **VS Code:** when an internal id and a label share the same keys, they are one row with the label. An id with no label
  uses the notes' name for those keys, or else its last words made readable, with the id in Details. (My call.)
- **`fn` layer:** the three actions repeated for spaces 1 to 10 are one row each.
- **Notes:** for an app that has a live source, a note only adds a name or group to a shortcut with the same keys; other
  notes for that app are not shown, because the live source is right. zsh and Raycast are shown from the notes. A section
  for an app that is not installed is left out. `bindings` may be a list or a map; one broken binding is skipped, not the
  file. `✦` is ⌃⌥⌘ and `⏺` is `fn`, as the file says. (My calls.)
- `shortcuts.yaml` is used, not `shortcuts.yml`: it has the same sections and more. Paths can be set in `config.toml`.

**Loading:** kbx shows the last scan from its cache at once and refreshes in the background at start, on ⌘R, and when it
is shown with a scan older than an hour. The selection, the search and the collapsed apps survive a refresh.

**When a source fails,** its last good shortcuts stay, the others load, and the footer says which failed (`● Keyclash
Missing`); ⌘K → Refresh retries. The reason is in a notice.

**The front app** is read before the panel takes the focus. If it has no known shortcuts, the list starts with what is
active everywhere. zsh and neovim count as _Active Now_ only when a host is in front.

## What goes

Tag the last knowledge-base version `knowledge-base` first.

- From `kbx-domain`: entries, YAML sources, Skills, notes compiled to Markdown, SQLite, sync and its report, goldens and
  the sample corpus.
- From `kbx-app`: the refresh screens and report, entry view, command card, tag images and favicons, the size toggle, the
  `--sync` command.
- Dependencies: `rusqlite`, `fmt-rs`, `base64`, `walkdir`, GPUI Kit's `tree-sitter` features (and the hold on
  `tree-sitter-sequel`), and the patched `gpui_platform_macos`, which exists only for the size toggle.
- `tools/design`: the showcase corpus and what depends on it; screenshots are taken again on sample shortcuts.
- `docs`: the approved pages of removed screens. `TODO.md`'s knowledge-base tasks are closed as "won't do".

`tools/tags` stays: it works on the knowledge folder that Raycast still uses, not on kbx. Where it should live is a
separate decision. The old `kbx.db` is left on disk, and the release notes say it can be deleted.

`PRODUCT.md`, `DESIGN.md`, `CONTEXT.md`, `AGENTS.md` and `README.md` are rewritten for the new purpose, and ADR 0009
records the change.

## Constraints

- `kbx-domain` holds the model, parsing, key matching, clashes, free keys and the plan, with no UI dependency.
- Tests come first and use sample data only: no real shortcuts, paths or names in the repository.
- Quality gates and thresholds stay. The size budget is measured again after the removal and lowered with the owner.
- A keystroke never waits for a source; filtering about 3,000 shortcuts fits in one frame.

## Done when

- With Ghostty in front, ⌥K lists Ghostty first, then what is active around it, then everything else.
- `cmd+shift` and `shift cmd` give the same results, free keys first.
- The sample data covers each clash rule above, and each has a test.
- A move can be planned, survives a restart, changes the statuses, and appears in the copied list.
- With Keyclash renamed away, the other sources still load and the footer says so.
- `mise run gate` passes, and nothing of the knowledge base remains outside git history and `tools/tags`.

## Left to the builder

Module layout, the cache's format, how the list draws rows of different heights, how app icons are read and cached, and
the order of the work. The app should build and pass the gate after each task.
