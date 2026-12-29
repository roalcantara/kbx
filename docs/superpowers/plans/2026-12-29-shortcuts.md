# kbx, the shortcuts app — Implementation Plan

> **For agentic workers:** REQUIRED SUB-SKILL: Use superpowers:executing-plans, started through `/wip:run`. Steps use checkbox (`- [ ]`) syntax for tracking. The plan's author reviews the whole branch at the end with `/wip:review`.

**Goal:** Turn kbx into one place to see, search and plan changes to every keyboard shortcut on the Mac.

**Architecture:** `kbx-domain` gains small modules that turn each source's text into shortcuts, merge them, judge clashes, search, and lay out the list as plain lines. `kbx-app` gains a new root view, `ShortcutsView`, built beside the old `SearchView`; the panel switches to it in Task 12. The knowledge base is removed only once the new view is complete, so the app builds and passes the gate after every task.

**Tech Stack:** Rust 1.101, GPUI Kit 1.2.0 (`v_virtual_list`), saphyr, serde_json, `objc2-app-kit` 0.3.2 (already in `Cargo.lock`), mise, hk.

**Spec:** [docs/superpowers/specs/2026-12-29-shortcuts-design.md](../specs/2026-12-29-shortcuts-design.md). It decides anything this plan does not.

## Global Constraints

- `kbx-domain` never depends on `gpui*` or `kbx-app`. `unsafe_code` stays forbidden.
- Sample data only: no real shortcuts, paths or names in the repository. `tmp/design/shortcuts-mockup.html` holds real ones: read it, never commit it.
- Quality gates and thresholds stay as they are. The size budget changes only with the owner.
- kbx writes only `plan.json`, its cache (`cache.json`, `icons/`) and the chosen theme in `config.toml`. It never writes a source.
- Never edit `~/.config/dots/hotkeys.json`, `shortcuts.yaml`, `shortcuts.yml` or `~/Work/kb`.
- Keyclash gets only `--report --json`: an unknown argument opens its window and never returns.
- Each source has a 10 s limit, off the main thread. A keystroke never waits for a source; filtering 3,000 shortcuts fits in one frame (16 ms).
- The window is 860 × 520, opened by ⌥K. No second size.
- Words, keys, layers and icons live in `crates/kbx-app/assets/catalog.toml`; sizes in DESIGN.md's front matter; no literals in views.
- Before UI work read `~/.agents/skills/gpui-kit`, `gpui-kit-design-guides`, `rust-best-practices` and DESIGN.md.
- Each task ends with `mise run gate` passing, then `git add <paths>` and `git commit` (never `git commit <paths>` or `-a`). Tick the task's steps and include the ticks in that commit: one commit per task.
- Share, never copy: `hk check` runs jscpd over `crates` with a threshold of 0, so code repeated between the old and new views fails the gate. Move what both need to a shared file.
- `kbx-domain` compiles and passes its tests on Linux too (CI): nothing macOS-only in it.
- `mise run show` and `mise run install` stop the running kbx, which is the owner's. Never run them, or press ⌥K, outside an owner checkpoint.
- A task is done when its steps are ticked, every line of its _Accept when_ holds, and `mise run gate` passes with no threshold, lint or test weakened.
- Never push, open a pull request or push a tag: the owner decides that after the review.

## Decisions

The design leaves these to the builder. They are settled here; do not reopen them. What no line covers (private helpers, internal storage, test helpers) is the implementer's choice.

**Keys on each screen.** The catalog declares them (`[screens.shortcuts]`, `.heading`, `.planned`, `.move`); the footer shows the ones marked *.

| State                   | Keys                                                                                                                  |
| ----------------------- | --------------------------------------------------------------------------------------------------------------------- |
| A shortcut is selected  | ↵ Details* (again closes it), ⌘E Move…*, ⌘. Collapse*, ⌘K Actions*, ⇧⌘. , ⌘P, ⌘R                                      |
| A collapsed heading     | ↵ Expand*, ⇧⌘. Expand All*                                                                                            |
| The Planned filter      | ↵ Details*, ⌘↵ Copy Change List*, ⌘⌫ Remove*                                                                          |
| The move pane           | ↵ Add to Plan* (only with keys), Esc Cancel*                                                                          |
| Everywhere but the move | ↑↓ a line, ⌘↑ ⌘↓ the ends, Page Up/Down a page, ⌘Q quits                                                              |
| Esc closes the first of | the move pane, the open panel (filter, actions, themes), the details; then it hides kbx. It does not clear the search |

- Dropped with the old screens: ⌘1–⌘9, → and ←, ⇥, ⌘⇧F, ⌘O, ⌘⇧, (Configure), ⌘↵ outside Planned. Themes and settings stay in `config.toml`.
- The search field binds ⌘. and ⌘⌫ itself, deeper than the panel, so the view captures them on the field's wrapper, as `search_view/header.rs` does with the arrows. ⌘⌫ removes a move only in the Planned filter; elsewhere it still deletes text.
- ⇧⌘. collapses all when any shown app is expanded, else expands all. Collapsing the selected shortcut's app selects its heading; expanding a heading selects its first shortcut.

**Each time kbx is shown** (⌥K): the filter goes back to All Apps, every app is expanded and the panels close. The search text, the details and a move in progress stay. If the front app changed, the first line is selected and the list is at its top; if not, the selection stays.

**View state.** `ShortcutsView` holds two enums, `Pane { None, Details, Move }` and `Overlay { None, Filter, Actions, Themes }`. It does not use `Navigator`; `Nav` (the navigation keys) moves from `navigator.rs` to `keys.rs`.

**Refreshing.** One at a time: a request during one is ignored. Each source's result is applied as it arrives. The footer's left side is the first that fits, and always ends with `• N results`: `Refreshing…` while a source runs; `Keyclash Missing` or `Keyclash Failed` for one failed source; `2 Sources Failed`; `Ready`. A notice gives a failure's reason only when it differs from that source's last one, so an hourly refresh does not repeat it.

**Empty lists**, drawn with `ui::empty_view`:

| When                                   | Title               | Text                                        |
| -------------------------------------- | ------------------- | ------------------------------------------- |
| First start, no cache, sources running | Reading shortcuts…  |                                             |
| Nothing matches                        | No shortcuts match  |                                             |
| The plan is empty, Planned filter      | Nothing planned yet | Select a shortcut and press ⌘E to move it.  |
| No shortcuts and every source failed   | No shortcuts found  | Every source failed. Press ⌘R to try again. |

**Files.** `plan.json`: `{"version":1,"moves":[{"app","name","from","to"}]}`. `cache.json`: `{"version":1,"scanned_at":<Unix seconds>,"sources":{"keyclash":[…],"fn_layer":[…],"ghostty":[…],"neovim":[…],"notes":[…]}}`. Keys are written as `Keys`' text.

**A system-wide shortcut of an ordinary app** is judged as Everywhere, after the layer's named members; its app stays among the other apps in the list.

**Wording of a use** in Details and the move pane, after the other app and shortcut: `gets the keys first`, `is blocked` or `may get the keys first`, then ` in {app}` when that app is not in front; `depends on what is focused` (same app, May Clash); `same result`; `never active together`; `same app`. A section shows six uses, those that can be active together first, then `and N more`.

## Owner checkpoints

Stop and ask, with the evidence listed, only at these. Continue with everything else.

1. Task 12, step 8: seeing the new list on the real shortcuts.
2. Task 18, step 3: taking the screenshots.
3. Task 18, step 4: the new size budget.
4. Any gate that cannot pass without changing it, or a contradiction between this plan and the design.

## Review Focus

What the spec implies and a person is most likely to hit. Each has a test in the task named.

1. **A key pressed while planning a move is one of kbx's own** (⌘R, ⌘K, ⌘Q): it is captured as the new keys, and does not refresh, open a panel or quit. (Task 16)
2. **A refresh ends while the owner is typing, moving a shortcut or reading details**: the selection, search, collapsed apps and open pane stay. (Task 12)
3. **The same keys written differently** (`⌘?` and `⇧⌘/`, `D` and `⇧D`, `arrow_left` and `left`): they are one combination, or kbx would call a used key free. (Task 2)
4. **`plan.json` or `cache.json` is damaged or from another version**: kbx opens and says so. A damaged plan is kept as `plan.json.bad`, never overwritten. (Tasks 5 and 9)
5. **⌥K is pressed while kbx itself is in front, or the front app is unknown**: the last real front app stays first, and nothing panics. (Task 12)

## Files

| File                                                                                                             | Responsibility                                                     |
| ---------------------------------------------------------------------------------------------------------------- | ------------------------------------------------------------------ |
| `kbx-domain/src/keys.rs`                                                                                         | Modifiers, combinations, sequences; parsing each source's spelling |
| `kbx-domain/src/shortcut.rs`                                                                                     | A shortcut and where it came from                                  |
| `kbx-domain/src/contexts.rs`                                                                                     | The layers, and whether two apps' shortcuts can be active together |
| `kbx-domain/src/read.rs`, `read/{keyclash,hotkeys,ghostty,neovim,notes}.rs`                                      | Each source's text → shortcuts                                     |
| `kbx-domain/src/merge.rs`                                                                                        | All sources → one list                                             |
| `kbx-domain/src/plan.rs`                                                                                         | The planned moves, `plan.json`, the change list                    |
| `kbx-domain/src/board.rs`                                                                                        | The shortcuts with the plan applied, and each one's clashes        |
| `kbx-domain/src/free.rs`                                                                                         | Free keys                                                          |
| `kbx-domain/src/find.rs`                                                                                         | The search words and what they match                               |
| `kbx-domain/src/outline.rs`                                                                                      | The list as lines: order, headings, groups, collapsed apps, totals |
| `kbx-domain/src/scan.rs`                                                                                         | Running the sources, the cache                                     |
| `kbx-app/src/mac.rs`                                                                                             | Front app, running and installed apps, app icons                   |
| `kbx-app/src/shortcuts_view.rs`, `shortcuts_view/{list,header,footer,details,filter,actions,move_pane,theme}.rs` | The screen, one part per file                                      |
| `kbx-app/src/ui/{shortcut_row,app_heading,status_icon}.rs`                                                       | The new components                                                 |

Paths below leave out the `crates/` prefix.

---

### Task 1: The approved page, the sample shortcuts and the tokens

**Files:**

- Create: `docs/guides/design/22-shortcuts.html`; `kbx-domain/tests/fixtures/shortcuts/{keyclash.json,hotkeys.json,ghostty.txt,neovim.json,shortcuts.yaml}`
- Modify: `docs/guides/design/README.md`, `DESIGN.md` (front matter), `kbx-app/src/ui/design.rs`
- Test: `kbx-app/src/ui/design.rs`

**Interfaces:**

- Produces: the fixtures every later test reads; `design().components.shortcuts` with `row: 36, heading: 32, heading_gap_top: 8, heading_gap_bottom: 4, group: 24, app_icon: 20, status_icon: 12, chevron: 14`, and `components.split.details: 0.36`.

**Accept when:**

- Page 22 opens without a network or console error and shows the eight states: list, search, free keys, details, move, plan, filter, collapsed. You opened it in each one.
- Every clash rule and every merge rule in the spec has a row in the fixtures; list them in the commit body.
- No fixture or page contains a path under `/Users/`, or a shortcut of the owner's: a name from the mockup that is neither macOS's nor a public app's menu item.

**Steps:**

- [x] **Step 1: Mark the last knowledge-base version**: `git tag knowledge-base 0682ed7` (main before this branch; local; pushing it waits for the owner).
- [x] **Step 2: Write the fixtures**, each in its source's real shape with invented content. Apps: macOS, Ghostty, Code, Finder, Notes, Preview, plus one app with a global shortcut (`works: "system-wide"`). Include one case for every clash rule and merge rule in the spec, and:
  - `keyclash.json`: `schema_version: 1`, `all_shortcuts` with `action, app, bundle, detail, found_in, how_to_change, id, keys, typed, works` and `guess`; two `Karabiner-Elements` rows; a VS Code id and label on the same keys, and an id alone (`workbench.action.togglePanel`); one row whose `typed` is `double cmd` (a double tap).
  - `hotkeys.json`: the ten "Go to space 1…10" (`fn 1` … `fn 0`), `fn ⇧ W`, `fn F`.
  - `ghostty.txt`: `keybind = super+shift+comma=reload_config`, `super+==increase_font_size:1`, `ctrl+alt+arrow_left=goto_split:left`, `copy=copy_to_clipboard:mixed`, and one combination that is also in Ghostty's menu.
  - `neovim.json`: `[{"mode":"n","lhs":"<C-R>","desc":"Redo"}, …]` with `d` and `D`, and ` sd` (the leader is a space).
  - `shortcuts.yaml`: `_shortcuts` with `zsh` (a list, one broken binding), `raycast`, `vscode`, `macos` (a map), and `amethyst` (not installed).
- [x] **Step 3: Draw the page** from the mockup's CSS and behaviour with the fixtures' data: the list, a search, free keys, details, a move, the plan, the filter, collapsed apps. Add its row to the README.
- [x] **Step 4: Write the failing test** `reads_the_shortcut_sizes`: `design().components.shortcuts.row == 36.` and `.heading == 32.`, and `components.split.details == 0.36`.
- [x] **Step 5: Run it**: `cargo nextest run -p kbx-app reads_the_shortcut_sizes`. Expected: does not compile, no field `shortcuts`.
- [x] **Step 6: Add the tokens** to DESIGN.md and their struct to `design.rs`. Run the test: PASS.
- [x] **Step 7: Check no real data**: compare every name and path in the page and fixtures with the mockup's; only public app and macOS names may match. Run the gate.
- [x] **Step 8: Commit** `docs: Draw the shortcuts page on sample data`.

### Task 2: Keys

**Files:** Create `kbx-domain/src/keys.rs`; modify `kbx-domain/src/lib.rs`. Tests in the module.

**Interfaces:**

- Produces:

```rust
pub struct Mods(u8);                       // Copy; consts NONE, FN, CTRL, OPT, SHIFT, CMD; union, contains, is_empty
pub struct Chord { pub mods: Mods, pub key: String }   // key: canonical, lowercase: "a", "left", "space", "f5", "1-0"
pub struct Keys(Vec<Chord>);               // never empty; Clone, Eq, Ord, Hash, Display, serde as its Display string
pub enum KeysError { Empty, ModifiersOnly(String), Unknown(String) }
impl Keys {
    pub fn parse(text: &str) -> Result<Self, KeysError>;          // Keyclash, hotkeys.json, notes, typed by the owner
    pub fn parse_vim(lhs: &str) -> Result<Self, KeysError>;
    pub fn parse_ghostty(trigger: &str) -> Result<Self, KeysError>;
    pub fn chords(&self) -> &[Chord];
    pub fn expand(&self) -> Vec<Keys>;     // "fn+1-0" → its ten combinations; anything else → itself
    pub fn parts(&self) -> Vec<Vec<String>>; // per chord, in cap order: fn ctrl opt shift cmd, then the key
}
pub fn modifier(word: &str) -> Option<Mods>;   // "alt" → OPT, "⌘" → CMD, "hyper" and "✦" → CTRL|OPT|CMD, "⏺" and "🌐" → FN
```

**Accept when:**

- Every spelling in the tests gives one canonical text, and `Keys::parse(k.to_string()) == k` for every key in the fixtures.
- No parser panics: empty text, only modifiers and unknown words are errors.

**Steps:**

- [ ] **Step 1: Write the failing tests.** They compare `Display`, which joins with `+` and separates a sequence with a space:

```rust
#[test]
fn reads_every_spelling_as_the_same_keys() {
    for (text, want) in [
        ("shift cmd k", "shift+cmd+k"), ("⌘⇧K", "shift+cmd+k"), ("Command + Shift + k", "shift+cmd+k"),
        ("✦ g", "ctrl+opt+cmd+g"), ("⏺⇧W", "fn+shift+w"), ("fn g", "fn+g"),
        ("⌃X ⌃E", "ctrl+x ctrl+e"), ("space s d", "space s d"),
        ("return_or_enter", "enter"), ("cmd delete_or_backspace", "cmd+delete"),
        ("⌘?", "shift+cmd+/"), ("cmd plus", "shift+cmd+="),
    ] { assert_eq!(Keys::parse(text).unwrap().to_string(), want, "{text}"); }
}
#[test]
fn neovim_tells_d_from_shift_d() {
    for (lhs, want) in [("d", "d"), ("D", "shift+d"), ("<C-D>", "ctrl+d"), ("<C-d>", "ctrl+d"), (" sd", "space s d"),
        ("<M-j>", "opt+j"), ("<S-Tab>", "shift+tab"), ("<CR>", "enter"), ("gd", "g d"), ("<lt>", "shift+,"), ("?", "shift+/")]
    { assert_eq!(Keys::parse_vim(lhs).unwrap().to_string(), want, "{lhs}"); }
}
#[test]
fn reads_ghostty_triggers() {
    for (t, want) in [("super+shift+comma", "shift+cmd+,"), ("super+=", "cmd+="), ("ctrl+alt+arrow_left", "ctrl+opt+left"),
        ("super+digit_8", "cmd+8"), ("super+bracket_left", "cmd+["), ("ctrl+a>n", "ctrl+a n")]
    { assert_eq!(Keys::parse_ghostty(t).unwrap().to_string(), want, "{t}"); }
}
#[test]
fn a_range_stands_for_ten_keys() {
    let all = Keys::parse("fn 1-0").unwrap().expand();
    assert_eq!(all.len(), 10);
    assert_eq!(all[9].to_string(), "fn+0");
}
#[test]
fn refuses_text_without_a_key() {
    assert_eq!(Keys::parse("  "), Err(KeysError::Empty));
    assert!(matches!(Keys::parse("cmd"), Err(KeysError::ModifiersOnly(_))));
    assert!(matches!(Keys::parse("double cmd"), Err(KeysError::Unknown(_))));
}
```

Add `survives_json`: a `Keys` written and read by serde_json is equal to itself.

- [ ] **Step 2: Run** `cargo nextest run -p kbx-domain keys::`. Expected: does not compile.
- [ ] **Step 3: Implement.** One rule reads all plain text: modifiers gather until a key ends the combination, so a second key starts the next one. Shifted US symbols (`? ! @ # $ % ^ & * ( ) _ + { } | : " < > ~`) become shift plus their base key, in every parser. Letters are lowercased, except that a lone uppercase letter in `parse_vim` adds shift. The named keys, with their other spellings: `enter` (return, return_or_enter, cr, ↵), `tab` (⇥), `space` (␣), `escape` (esc, ⎋), `delete` (backspace, bs, delete_or_backspace, ⌫), `forwarddelete` (del, ⌦), `left right up down` (arrow_left…, ←→↑↓), `home`, `end`, `pageup` (page_up), `pagedown` (page_down), `f1`–`f20`, Ghostty's `digit_N`, `bracket_left`, `bracket_right`, `comma`, `period`, `slash`, `backslash`, `semicolon`, `quote`, `backquote`, `minus`, `equal`, `plus`. Case does not matter in names. Any other word longer than one character is `Unknown`.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat(domain): Read keys from every source's spelling`.

### Task 3: Shortcuts and the five readers

**Files:** Create `kbx-domain/src/shortcut.rs`, `kbx-domain/src/read.rs`, `kbx-domain/src/read/{keyclash,hotkeys,ghostty,neovim,notes}.rs`. Tests in each module, over the Task 1 fixtures.

**Interfaces:**

- Consumes: `Keys` (Task 2).
- Produces:

```rust
#[derive(Copy, Ord, Hash, Serialize, Deserialize, …)]
pub enum Source { Keyclash, FnLayer, Ghostty, Neovim, Notes }
pub struct Shortcut {                       // Clone, PartialEq, Serialize, Deserialize
    pub app: String, pub bundle: Option<String>, pub group: Option<String>,
    pub name: String, pub detail: Option<String>,      // the menu path without the app and item, or the description
    pub id: Option<String>,                            // an internal id, such as VS Code's
    pub keys: Keys,
    pub system_wide: bool,                             // works in every app
    pub unread_default: bool,                          // Keyclash's `guess`
    pub defined_in: Option<String>, pub file: Option<PathBuf>, pub change: Option<String>,
    pub source: Source,
}
pub struct ReadError(pub String);
pub struct Read { pub shortcuts: Vec<Shortcut>, pub skipped: usize }
// each reader: pure, text in, shortcuts out
pub fn keyclash::read(json: &str) -> Result<Read, ReadError>;
pub fn hotkeys::read(json: &str, file: &Path) -> Result<Read, ReadError>;
pub fn ghostty::read(text: &str) -> Read;
pub fn neovim::read(json: &str) -> Result<Read, ReadError>;
pub fn notes::read(yaml: &str, file: &Path) -> Result<Read, ReadError>;
```

**Accept when:**

- Each reader turns its fixture into the expected list, and damaged text into an error that names the problem.
- A bad entry costs one entry and is counted; it never costs the file.
- The readers do no input or output: they take text.

**Steps:**

- [ ] **Step 1: Write the failing tests**, one group per reader:
  - `keyclash_drops_karabiner_and_bad_keys`: no shortcut has app `Karabiner-Elements`; the `double cmd` row is counted in `skipped == 1`.
  - `keyclash_refuses_another_schema`: the fixture with `schema_version` 2 is an error whose text contains `schema_version 2`.
  - `keyclash_marks_system_wide_and_defaults`: `works` and `guess` reach `system_wide` and `unread_default`; a menu row's `detail` is `"File"` for `"Ghostty › File › New Window"`.
  - `spaces_are_one_row`: the ten "Go to space N" give one shortcut named `Go to space 1–10`, keys `fn+1-0`; app `fn layer`; group kept.
  - `ghostty_names_are_readable`: `goto_split:left` on `ctrl+opt+left` is named `Goto split: left`; `copy=` and `paste=` lines are left out.
  - `neovim_reads_descriptions`: `Redo` on `ctrl+r`; app `neovim`.
  - `notes_read_lists_and_maps`: the `zsh` list, `macos` map and `raycast` section are read; the broken binding adds 1 to `skipped`; the slug becomes the name only when there is no `action`.
  - `broken_text_is_an_error`: `"not json"` and `"a: [b"` give `Err` in the JSON and YAML readers.
- [ ] **Step 2: Run** `cargo nextest run -p kbx-domain read::`. Expected: does not compile.
- [ ] **Step 3: Implement** the types and readers. Keyclash's `detail` is a menu path only when `found_in` starts with `Menu`: the app and the item are cut off it. For `Config file` it is the `file`, and for the rest it is `defined_in`. A notes binding's keys come from `chord.macos`, else `chord`, else the item's own key. `zsh`'s app is `zsh`; other sections keep their section name (Task 4 maps it).
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat(domain): Read shortcuts from the five sources`.

### Task 4: Contexts and merging

**Files:** Create `kbx-domain/src/contexts.rs`, `kbx-domain/src/merge.rs`; modify `kbx-app/assets/catalog.toml`, `kbx-app/src/catalog.rs`. Tests in the modules.

**Interfaces:**

- Consumes: `Shortcut`, `Source` (Task 3).
- Produces:

```rust
#[derive(Deserialize, Clone)]
pub struct Contexts {
    pub everywhere: Vec<String>, pub inside: Vec<String>, pub hosts: Vec<String>,
    pub configured: Vec<String>,            // the apps the owner configures (rule 3)
    pub unclear: Vec<String>,               // hosts whose shortcuts' conditions are unknown (rule 5)
    pub same_result: Vec<Keys>,             // the standard pairs (rule 1)
    pub names: BTreeMap<String, String>,    // a source's app or section name → the app's name
    pub change: BTreeMap<String, String>,   // where to change an app's shortcuts
    pub icons: BTreeMap<String, String>,    // Lucide icons for what has no app icon
}
pub enum Layer { Everywhere, App, Inside }
impl Contexts {
    pub fn layer(&self, shortcut: &Shortcut) -> Layer;      // `system_wide` is Everywhere, whatever the app
    pub fn together(&self, a: &Shortcut, b: &Shortcut) -> bool;
}
pub fn app_of(shortcuts: &[Shortcut], contexts: &Contexts, name: &str, bundle: Option<&str>) -> String; // by bundle, then `names`, then the name
pub fn merge(read: &BTreeMap<Source, Vec<Shortcut>>, contexts: &Contexts, installed: &BTreeSet<String>) -> Vec<Shortcut>;
```

`Catalog` gains `pub contexts: Contexts`, from this table, which `config.toml` can override like the others:

```toml
[contexts]
everywhere = ["fn layer", "macOS", "Raycast"]
inside = ["zsh", "neovim"]
hosts = ["Ghostty", "VS Code"]
configured = ["VS Code", "Ghostty", "neovim", "zsh", "fn layer", "macOS"]
unclear = ["VS Code"]
same_result = ["cmd+m", "shift+cmd+/", "cmd+`"]
names = { Code = "VS Code", vscode = "VS Code", ghostty = "Ghostty", macos = "macOS", raycast = "Raycast" }
change = { Ghostty = "~/.config/ghostty/config", zsh = "your zsh config", neovim = "your neovim config", "fn layer" = "your dots repo, which generates hotkeys.json", Raycast = "Raycast Settings › Extensions" }
icons = { zsh = "terminal", neovim = "square-code", "fn layer" = "keyboard", macOS = "command", Raycast = "zap" }
```

**Accept when:**

- Every line of the spec's _Sources_ bullets on merging has a named test.
- No app name, host or icon is written in Rust: `git grep -nE '"(Ghostty|VS Code|zsh|Raycast)"' crates/*/src` finds them only in tests and in `read/`, where a reader names its own app.

**Steps:**

- [ ] **Step 1: Write the failing tests:**
  - `together_follows_the_layers`: Everywhere with anything is true; Finder/Notes false; zsh/neovim false; zsh/Ghostty and zsh/VS Code true; zsh/Finder false; an app with itself true.
  - `a_menu_name_beats_ghosttys_own`; `a_vs_code_label_beats_its_id` (one row, `id` set); `an_unlabelled_id_uses_the_note_or_reads_well` (`workbench.action.togglePanel` → `Toggle Panel`, `id` kept).
  - `notes_only_name_live_apps`: a `vscode` note on used keys adds its group; one on unused keys is not shown.
  - `notes_show_zsh_and_raycast`, `notes_leave_out_apps_not_installed` (no `amethyst` row).
  - `identical_rows_are_one` (the same app, name, group and keys twice); `the_front_app_is_found_by_its_bundle` (`com.microsoft.VSCode` → `VS Code`).
  - catalog: `an_unknown_context_icon_is_refused`; `contexts_can_be_overridden`: `[contexts] hosts = ["Ghostty"]` in the overrides keeps the other shipped lists.
- [ ] **Step 2: Run** `cargo nextest run contexts merge`. Expected: does not compile.
- [ ] **Step 3: Implement.** An app with rows from any source but Notes is live. `installed` holds lowercase app names; `zsh`, `neovim` and live apps need no entry in it. Merge keeps source order, so the result does not change between runs.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: Merge the sources into one list of shortcuts`.

### Task 5: The plan

**Files:** Create `kbx-domain/src/plan.rs`. Tests in the module.

**Interfaces:**

- Consumes: `Shortcut`, `Keys`, `Contexts`.
- Produces:

```rust
pub struct Move { pub app: String, pub name: String, pub from: Keys, pub to: Keys }
pub struct Plan { /* moves, in the order added */ }     // Default
impl Plan {
    pub fn load(path: &Path) -> (Self, Option<String>);   // the text says why a damaged file was set aside
    pub fn save(&self, path: &Path) -> io::Result<()>;    // a temporary file in the same folder, then a rename
    pub fn set(&mut self, shortcut: &Shortcut, to: Keys); // replaces its move; `to == shortcut.keys` removes it
    pub fn remove(&mut self, planned: &Move);
    pub fn target(&self, shortcut: &Shortcut) -> Option<&Keys>;
    pub fn settle(&mut self, shortcuts: &[Shortcut]);     // after a refresh: applied moves leave
    pub fn missing(&self, shortcuts: &[Shortcut]) -> Vec<&Move>;
    pub fn change_list(&self, shortcuts: &[Shortcut], contexts: &Contexts) -> String;
}
```

**Accept when:**

- A plan saved by one `Plan` loads equal in another, and a damaged one is kept as `plan.json.bad`.
- The change list matches the expected text exactly.

**Steps:**

- [ ] **Step 1: Write the failing tests:**
  - `survives_a_restart`: set, save, load gives the same moves.
  - `sets_a_damaged_plan_aside`: a file holding `{oops` loads as empty with a message, and `plan.json.bad` holds `{oops`; a missing file loads as empty without one.
  - `an_applied_move_leaves_the_plan`: after `settle` with the shortcut now on `to`, it is gone; with the shortcut absent it stays and `missing` returns it.
  - `a_range_moves_as_one`: `fn+1-0` with the keys `ctrl+opt+3` typed becomes `ctrl+opt+1-0`.
  - `writes_the_change_list`:

```rust
assert_eq!(list, "# Shortcut changes\n\n- Ghostty: New Window\n  ⌃ ⌥ N → ⌃ ⌥ M\n  Change in: ~/.config/ghostty/config\n");
```

- [ ] **Step 2: Run** `cargo nextest run -p kbx-domain plan::`. Expected: does not compile.
- [ ] **Step 3: Implement.** A move matches by app, name and `from`. "Change in" is the shortcut's `change`, else `contexts.change[app]`, else `defined_in`, else `System Settings › Keyboard › Keyboard Shortcuts… › App Shortcuts`; a missing move's line ends with ` (Not found)`.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat(domain): Keep a plan of moves`.

### Task 6: Clashes and free keys

**Files:** Create `kbx-domain/src/board.rs`, `kbx-domain/src/free.rs`. Tests in the modules.

**Interfaces:**

- Consumes: Tasks 2–5.
- Produces:

```rust
pub enum Status { ClashesHere, ClashesElsewhere, MayClash, Planned }   // Copy, Ord; ALL: [Status; 4]
pub enum Verdict { SameResult, NeverTogether, Variant, Clash(Status) }
pub struct Use { pub other: usize, pub verdict: Verdict, pub other_first: bool }  // who gets the keys
pub struct Judged { pub shortcut: Shortcut, pub planned: Option<Keys>, pub uses: Vec<Use> }
impl Judged { pub fn keys(&self) -> &Keys; pub fn has(&self, status: Status) -> bool; }  // keys: the planned ones, if any
pub struct Board { /* entries, contexts, front */ }
impl Board {
    pub fn new(shortcuts: Vec<Shortcut>, contexts: Contexts, plan: &Plan, front: Option<&str>) -> Self;
    pub fn entries(&self) -> &[Judged];
    pub fn front(&self) -> Option<&str>;
    pub fn contexts(&self) -> &Contexts;
    pub fn uses_of(&self, moving: usize, keys: &Keys) -> Vec<Use>;     // if that entry had these keys
    pub fn is_free(&self, app: &str, keys: &Keys) -> bool;
    pub fn free(&self, app: &str, mods: Mods) -> Vec<Keys>;            // letters, digits, then - = [ ] ; ' , . / ` \
}
```

**Accept when:**

- All fifteen rows of the table pass, in both argument orders with the same verdict.
- A key returned by `free` has no use that can be active in that app: a test checks this over the whole fixture set, for every app.
- Judging 3,000 generated shortcuts takes under 50 ms in release (an ignored test, like Task 7's).

**Steps:**

- [ ] **Step 1: Write the failing table test** `judges_each_rule`, with a helper `verdict(a, b, front)` that builds a two-shortcut board (app, name and keys each):

| Rule | a                    | b                               | Front   | Expected                             |
| ---- | -------------------- | ------------------------------- | ------- | ------------------------------------ |
| 1    | macOS Minimize ⌘M    | Finder Minimize ⌘M              | Finder  | `SameResult`                         |
| 1    | macOS Move focus… ⌘` | Finder Cycle Through Windows ⌘` | Finder  | `SameResult`                         |
| 2    | Finder New ⌘N        | Notes New Note ⌘N               | Finder  | `NeverTogether`                      |
| 2    | zsh Redo ⌃R          | neovim Search ⌃R                | Ghostty | `NeverTogether`                      |
| 2    | zsh Search ⌃R        | Finder Reload ⌃R                | Finder  | `NeverTogether`                      |
| 3    | VS Code A ⌘E         | VS Code B ⌘E                    | VS Code | `Clash(MayClash)`                    |
| 3    | Finder A ⌘E          | Finder B ⌘E                     | Finder  | `Variant`                            |
| 4    | fn layer A `fn F`    | Notes B `fn F`                  | Finder  | `Clash(ClashesElsewhere)`            |
| 4    | Ghostty A ⌃L         | zsh B ⌃L                        | Finder  | `Clash(ClashesElsewhere)`            |
| 4    | macOS A ⌘E           | Finder B ⌘E                     | none    | `Clash(ClashesElsewhere)`            |
| 5    | VS Code A ⌃R         | zsh B ⌃R                        | VS Code | `Clash(MayClash)`                    |
| 6    | macOS A ⌘E           | Finder B ⌘E                     | Finder  | `Clash(ClashesHere)`, macOS first    |
| 6    | fn layer A ⌘E        | macOS B ⌘E                      | Finder  | `Clash(ClashesHere)`, fn layer first |
| 6    | fn layer A ⌃L        | zsh B ⌃L                        | Ghostty | `Clash(ClashesHere)`                 |
| 6    | Ghostty A ⌃X         | zsh B `⌃X ⌃E`                   | Ghostty | `Clash(ClashesHere)`, Ghostty first  |

- [ ] **Step 2: Write the other failing tests:** `a_move_changes_every_status` (moving one side of a clash clears both and adds `Planned`); `a_range_clashes_on_one_digit` (`fn+1-0` against `fn+3`); `neovim_d_and_shift_d_are_apart`; `free_leaves_out_what_can_be_active` (in Ghostty, a key zsh uses is not free; in Finder it is); `the_first_key_of_a_sequence_is_not_free`; `free_uses_the_plan` (the old keys become free, the new ones do not); `an_everywhere_app_checks_every_app` (free for `fn layer` means unused anywhere).
- [ ] **Step 3: Run** `cargo nextest run -p kbx-domain board:: free::`. Expected: does not compile.
- [ ] **Step 4: Implement.** Index entries by the first combination of each of `keys().expand()`, so judging 3,000 is one pass. `other_first` follows `everywhere`'s order, then App, then Inside. The app where both are active is the App-layer one; for Everywhere with Inside, any host; for two Everywhere shortcuts, whatever is in front.
- [ ] **Step 5: Run the tests**: PASS. Run the gate.
- [ ] **Step 6: Commit** `feat(domain): Judge clashes by where shortcuts are active`.

### Task 7: Search

**Files:** Create `kbx-domain/src/find.rs`. Tests in the module.

**Interfaces:**

- Consumes: `Judged`, `Keys`, `modifier`.
- Produces: `Query` (Default, Clone, PartialEq) with `parse(text: &str) -> Self`, `is_empty(&self) -> bool`, `matches(&self, entry: &Judged) -> bool`, `lights(&self, part: &str) -> bool` (whether a key part from `Keys::parts` is drawn as matched), `only_modifiers(&self) -> Option<Mods>`.

**Accept when:**

- `cmd+shift`, `shift cmd` and `⌘⇧` give identical results.
- The timed test passes in release; its number is in the commit body.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `order_and_separator_do_not_matter` (`cmd+shift`, `shift cmd`, `⌘⇧` and `command SHIFT` match the same entries and give `only_modifiers() == Some(SHIFT|CMD)`); `one_character_is_a_key` (`n` matches ⌘N, not a name with an n); `a_word_matches_key_name_app_or_group` (`left`, `split`, `ghostty`, `spaces`); `modifier_words_match_only_keys` (`shift` does not match a shortcut named "Shift Focus" on ⌘J); `a_digit_matches_a_range` (`3` matches `fn+1-0`); `planned_keys_are_searched`; `every_word_must_match`; `finds_in_3000_within_a_frame` (3,000 generated entries under 16 ms; `#[cfg_attr(debug_assertions, ignore = "timed in release only")]`, so the gate does not time a debug build).
- [ ] **Step 2: Run** `cargo nextest run -p kbx-domain find::`. Expected: does not compile.
- [ ] **Step 3: Implement.** Names compare lowercased; a word of two or more characters matches the start of a key's name. Keep each entry's lowercased text on `Board`, not rebuilt per keystroke.
- [ ] **Step 4: Run the tests**: PASS, also with `cargo nextest run -p kbx-domain --release find::`. Run the gate.
- [ ] **Step 5: Commit** `feat(domain): Search shortcuts by name and keys`.

### Task 8: The list's lines

**Files:** Create `kbx-domain/src/outline.rs`. Tests in the module.

**Interfaces:**

- Consumes: `Board`, `Query`, `Status`.
- Produces:

```rust
pub enum Filter { All, Status(Status), App(String) }                 // Default: All
pub enum Presence { InFront, ActiveNow, Running, NotRunning }
pub struct AppLine { pub app: String, pub presence: Presence, pub totals: [usize; 4], pub count: usize, pub collapsed: bool }
pub const FREE_PER_LINE: usize = 16;
pub enum Line { FreeHeading { app: String }, Free(Vec<Keys>),   // up to FREE_PER_LINE keys a line, so every kind has one height
    App(AppLine), Group(String), Shortcut(usize), NotFound(Move) }
pub struct Outline { pub lines: Vec<Line>, pub results: usize }
impl Outline {
    pub fn new(board: &Board, query: &Query, filter: &Filter, collapsed: &BTreeSet<String>, running: &[String], missing: &[Move]) -> Self;
    pub fn selectable(&self, line: usize) -> bool;                   // shortcuts, collapsed headings, moves not found
    pub fn step(&self, from: Option<usize>, by: isize) -> Option<usize>;  // over selectable lines, clamped
    pub fn heading_of(&self, line: usize) -> Option<usize>;          // the sticky heading for the line at the top
}
```

**Accept when:**

- The spec's order holds for Ghostty, Finder and an unknown front app.
- Totals and `results` always equal what the lines would show if every app were expanded.
- `step` never lands on a line that cannot be selected.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `the_front_app_comes_first` (Ghostty in front: Ghostty, zsh, neovim, fn layer, macOS, Raycast, then running apps by name, then the rest); `inside_apps_are_active_only_in_a_host` (Finder in front: zsh is not `ActiveNow`); `an_unknown_front_app_starts_with_what_is_everywhere`; `totals_follow_the_search`; `a_collapsed_app_is_one_selectable_line`; `groups_come_after_ungrouped_rows`; `only_modifiers_put_free_keys_first` (for the filtered app, else the front one); `filters_by_status_and_app`; `not_found_moves_show_in_planned` (and in no other filter); `step_skips_headings_and_groups`; `every_line_past_a_heading_finds_it`.
- [ ] **Step 2: Run** `cargo nextest run -p kbx-domain outline::`. Expected: does not compile.
- [ ] **Step 3: Implement.** A group whose app has only that group gets no label.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat(domain): Lay out shortcuts by app`.

### Task 9: Running the sources, and the cache

**Files:** Create `kbx-domain/src/scan.rs`, `kbx-domain/src/read/neovim.lua`; modify `kbx-app/src/config.rs`. Tests in the modules, with small shell scripts as fake commands.

**Interfaces:**

- Consumes: the readers (Task 3).
- Produces:

```rust
pub struct Places { pub keyclash: PathBuf, pub ghostty: PathBuf, pub neovim: PathBuf, pub hotkeys: PathBuf, pub notes: PathBuf }
pub enum ScanError { Missing(String), TimedOut(String), Failed { what: String, why: String } }   // the text a notice shows
pub const LIMIT: Duration = Duration::from_secs(10);
pub fn read(source: Source, places: &Places, limit: Duration) -> Result<Read, ScanError>;
pub struct Snapshot { pub scanned_at: Option<SystemTime>, pub sources: BTreeMap<Source, Vec<Shortcut>> }  // Default
impl Snapshot {
    pub fn load(path: &Path) -> Self;                    // empty when missing, damaged or of another version
    pub fn save(&self, path: &Path) -> io::Result<()>;
    pub fn is_stale(&self, now: SystemTime) -> bool;     // never scanned, or over an hour ago
}
```

`Config` gains `places() -> Places`, `plan_file()`, `cache_file()`, `icons_dir()` (all three in `data_dir/kbx`), and the settings `keyclash_command`, `ghostty_command`, `nvim_command`, `hotkeys_path` (default `~/.config/dots/hotkeys.json`), `notes_path` (default `~/.config/kodexb/sources/shortcuts.yaml`). Commands resolve through `command_path::find_command`, and `/Applications/Ghostty.app/Contents/MacOS/ghostty` is tried when `ghostty` is not on the path.

**Accept when:**

- The five sources of this Mac return shortcuts; their counts, without names, are in the commit body.
- No child process of a scan is alive after its limit.
- Only the cache is written: a test lists the data folder afterwards.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `a_missing_command_is_missing`; `a_hung_command_is_stopped` (a script that runs `sleep 30`, limit 200 ms: `TimedOut` in under 2 s, and the child is gone); `a_failed_command_says_why` (exit 3 with text on stderr: the text is in the error); `large_output_does_not_block` (a script printing 2 MB is read whole); `keyclash_gets_only_known_arguments` (the script writes `$@`; it is `--report --json`); `a_damaged_cache_is_empty` (also for `"version": 99`); `the_cache_survives`; `is_stale_after_an_hour`; `reads_this_mac` (`#[ignore = "reads this Mac's real shortcuts"]`); config: `reads_the_source_settings` and `defaults_to_the_owners_files`.
- [ ] **Step 2: Run** `cargo nextest run scan:: config::`. Expected: does not compile.
- [ ] **Step 3: Implement.** Read stdout and stderr on their own threads and stop only the child kbx started. neovim runs `nvim --headless -c 'luafile <script>' -c 'qa!'`: the script writes the mappings of modes n, i, v and t that have a `desc`, without `<Plug>`, as JSON to the file named in `KBX_OUT`, a temporary file.
- [ ] **Step 4: Run the tests**: PASS. Then run the ignored test `reads_this_mac` (`cargo nextest run -p kbx-domain --run-ignored only reads_this_mac --no-capture`): it reads the five real sources, asserts that each returns shortcuts, and prints only counts. Run the gate.
- [ ] **Step 5: Commit** `feat: Scan the sources and cache the result`.

### Task 10: What macOS knows, and the components

**Files:**

- Create: `kbx-app/src/mac.rs`, `kbx-app/src/ui/{shortcut_row,app_heading,status_icon}.rs`
- Modify: `kbx-app/src/{lib,ui,catalog}.rs`, `kbx-app/assets/catalog.toml`, `kbx-app/Cargo.toml` and `Cargo.toml` (`objc2-app-kit` 0.3.2 and `objc2-foundation`, at the locked versions)

**Interfaces:**

- Consumes: `Status`, `Keys::parts`, `Query::lights`, `AppLine`, the Task 1 tokens.
- Produces:

```rust
// mac.rs — called on the main thread, except `icon`
pub struct RunningApp { pub name: String, pub bundle: Option<String> }
pub fn front_app() -> Option<RunningApp>;
pub fn running_apps() -> Vec<RunningApp>;                        // those with a Dock icon
pub fn installed_apps(folders: &[PathBuf]) -> BTreeSet<String>;  // lowercase names of the `.app`s in them
pub fn icon(bundle: &str, dir: &Path) -> Option<PathBuf>;        // a cached PNG, 64 px
// ui
pub fn status_icon(status: Status, count: Option<usize>, messages: &Messages) -> impl IntoElement;   // with its tooltip
pub struct ShortcutRow;  // RenderOnce: name, detail, statuses, keys, planned keys, lit parts, selected
pub struct AppHeading;   // RenderOnce: an AppLine, its icon, selected, on_click
pub fn cap_runs(keys: &Keys, query: &Query) -> Vec<Vec<(String, bool)>>;   // each combination's caps, and whether each is lit
```

**Accept when:**

- No view or component holds a literal size, colour or word (`hk check` runs `no-literal-design`; words come from the catalog).
- `Cargo.lock` gains no new package version, only the two direct dependencies.
- `unsafe` appears nowhere in `crates/`.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `caps_follow_macos_order_and_light_matches` (`shift+cmd+k` searched with `cmd` gives `⇧`, `⌘` lit, `K`); `every_status_has_its_own_icon` (four different names, all bundled); `finds_apps_in_a_folder` (a temporary folder with `Notes.app` gives `notes`; a missing folder gives nothing); `an_unknown_bundle_has_no_icon`; `a_cached_icon_is_not_drawn_again` (an existing file is returned unchanged).
- [ ] **Step 2: Run** `cargo nextest run -p kbx-app mac:: ui::`. Expected: does not compile.
- [ ] **Step 3: Implement `mac.rs`** with `NSWorkspace`'s safe calls. An icon is `iconForFile` → TIFF → `/usr/bin/sips -s format png -Z 64` → `<dir>/<bundle>.png`. The folders are `/Applications`, `/System/Applications`, `/System/Applications/Utilities` and `~/Applications`.
- [ ] **Step 4: Implement the components** as page 22 draws them. The row: name, detail in `faint`, status icons with tooltips, caps with matched keys in mauve, old keys struck through before planned ones, a fill without a bar when selected, and a tooltip with the full name only when it is cut off. Status icons: `triangle-alert` red, `layers` peach, `circle-question-mark` yellow (the bundled set's name for the spec's `circle-help`), `pencil` mauve. The words come from the catalog: `Clashes Here`, `Clashes in Another App`, `May Clash`, `Planned`; each tooltip is that status's meaning in the spec's table.
- [ ] **Step 5: Run the tests**: PASS. Run the gate.
- [ ] **Step 6: Commit** `feat: Draw shortcut rows and app headings`.

### Task 11: The view, on cached shortcuts

**Files:**

- Create: `kbx-app/src/shortcuts_view.rs`, `kbx-app/src/shortcuts_view/{list,header,footer}.rs`, `kbx-app/tests/shortcuts.rs`
- Modify: `kbx-app/src/{lib,keys,navigator,catalog}.rs`, `kbx-app/assets/catalog.toml`

**Interfaces:**

- Consumes: Tasks 4–10.
- Produces:

```rust
pub struct Seen { pub front: Option<RunningApp>, pub running: Vec<RunningApp> }     // Default
impl ShortcutsView {
    pub fn new(config: Config, catalog: Catalog, seen: Seen, window: &mut Window, cx: &mut Context<Self>) -> Self; // shows the cache
    pub fn outline(&self) -> &Outline;
    pub fn selected(&self) -> Option<usize>;         // a line of the outline
    pub fn sticky(&self) -> Option<usize>;           // the heading drawn over the list
    pub fn status_text(&self) -> String;             // the footer's left side
}
```

New actions: `collapse` (`cmd-.`, "Collapse"), `collapse-all` (`shift-cmd-.`, "Collapse All"). New messages include `search_shortcuts = "Search Shortcuts or Keys…"`, `all_apps = "All Apps"`, `in_front = "In Front"`, `active_now = "Active Now"`, `free_keys = "Free Keys"`, `free_note = "Nothing kbx knows of uses these keys"`, and the empty lists' texts.

**Accept when:**

- Every key in the Decisions table except the move's, the filter's and the actions' has a test that presses it with the search field focused.
- The outline is not rebuilt when only the selection moves (a test counts rebuilds).

**Steps:**

- [ ] **Step 1: Write the failing UI tests** in `tests/shortcuts.rs`: the real view over a cache written from the fixtures, driven by real key events: `lists_the_front_app_first`; `typing_filters` (after the debounce, `cmd shift` starts with Free Keys); `arrows_reach_a_collapsed_heading_and_enter_opens_it`; `cmd_dot_collapses_with_the_search_focused`; `shift_cmd_dot_collapses_all_then_expands_all`; `a_click_toggles_a_heading`; `a_new_search_opens_the_matches`; `collapse_all_works_on_results`; `the_heading_sticks` (scrolled past the first app's heading, `sticky()` is that heading); `page_and_end_keys_move`; `says_why_the_list_is_empty` (each of the four texts); `the_footer_shows_each_states_keys`.
- [ ] **Step 2: Run** `cargo nextest run -p kbx-app --test shortcuts`. Expected: does not compile.
- [ ] **Step 3: Implement.** The list is a `v_virtual_list` whose heights come from the tokens by line kind. The sticky heading is drawn over it from `Outline::heading_of` and the scroll offset. Rebuild the outline only when the board, query, filter or collapsed apps change. Search text is debounced by the existing `DEBOUNCE`, moved to `shortcuts_view.rs`. `keys.rs` gets the `Shortcuts` context; the `Search` bindings stay until Task 17.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: List every shortcut by app`.

### Task 12: Loading, and ⌥K

**Files:** Modify `kbx-app/src/{panel,shortcuts_view,trace}.rs`, `kbx-app/src/shortcuts_view/footer.rs`, `catalog.toml`, `catalog.rs`. Tests in `tests/shortcuts.rs`, with a config whose commands are fake scripts.

**Interfaces:**

- Consumes: `scan::{read, Snapshot, LIMIT}`, `merge`, `app_of`, `mac`.
- Produces:

```rust
impl ShortcutsView {
    pub fn shown(&mut self, seen: Seen, window: &mut Window, cx: &mut Context<Self>);
    pub fn refresh(&mut self, window: &mut Window, cx: &mut Context<Self>);
    pub fn apply(&mut self, source: Source, result: Result<Read, ScanError>, window: &mut Window, cx: &mut Context<Self>);
    pub fn is_refreshing(&self) -> bool;
}
```

**Accept when:**

- All seven loading tests pass, and Review Focus 2 and 5 are covered by them.
- No source runs on the main thread: a test types while every fake command sleeps, and the list changes before any answers.
- The installed panel no longer opens `SearchView`.

**Steps:**

- [ ] **Step 1: Write the failing tests:**
  - `shows_the_cache_before_any_source_answers`: with commands that sleep, the first frame lists the cached rows and the footer says `Refreshing…`.
  - `a_refresh_keeps_your_place`: with a search, a collapsed app and a selected shortcut, `apply` with a list that has a new row above leaves the search, the collapsed app and the selected shortcut (not its position) as they were.
  - `a_failed_source_keeps_its_rows`: `apply(Source::Keyclash, Err(Missing))` keeps the count, `status_text()` starts with `Keyclash Missing`, and a notice gives the reason; the same failure again gives no second notice; a success clears it. With two failures it starts with `2 Sources Failed`.
  - `one_refresh_at_a_time`: two requests run the fake Keyclash once.
  - `a_stale_scan_refreshes_when_shown`: older than an hour runs the sources; a fresh one does not.
  - `kbx_in_front_keeps_the_last_app`: `shown` with Ghostty, then with kbx's own bundle, then with no app: Ghostty stays first. An app without shortcuts starts with `fn layer`.
  - `showing_resets_the_view`: after collapsing an app and `shown`, all are expanded; the search stays; a new front app selects the first line, the same one keeps the selection.
- [ ] **Step 2: Run** `cargo nextest run -p kbx-app --test shortcuts`. Expected: does not compile.
- [ ] **Step 3: Implement loading.** Each source runs on the background executor; its result comes back through `apply`, which merges, rebuilds the board and saves the cache. The selection is kept as app, name and keys, and found again after a change. Icons load in the background; until then, and if one fails, the heading shows the Lucide `app-window` tile.
- [ ] **Step 4: Switch the panel.** `panel::open` builds `ShortcutsView`, and the window's size comes from the `window` token. The hotkey's handler reads `front_app()` when the key is pressed, before `cx.activate`, and passes `Seen` to `shown`. Hiding on blur stays.
- [ ] **Step 5: Log what was skipped**: under `kbx --trace`, one line per source with its count, its `skipped` and its time. No shortcut names.
- [ ] **Step 6: Run the tests**: PASS. Run the gate.
- [ ] **Step 7: Commit** `feat: Show every shortcut, the front app's first`.
- [ ] **Step 8: OWNER CHECKPOINT.** Build with `cargo build --release`, then ask the owner to quit their kbx and run `target/release/kbx --trace`, or to let you run `mise run show`. To check: over Ghostty and over Finder the right app comes first; headings stick; icons load; the trace shows a keystroke drawn within 16 ms. Fix what they report in this task, in one more commit.

### Task 13: Details

**Files:** Create `kbx-app/src/shortcuts_view/details.rs`; modify `shortcuts_view.rs`, `catalog.toml`, `catalog.rs`. Tests in `tests/shortcuts.rs` and the module.

**Interfaces:**

- Produces: `details::sections(board: &Board, entry: usize, messages: &Messages) -> Vec<Section>`, with `Section { icon: Option<Status>, title: String, lines: Vec<String> }`; `ShortcutsView::is_showing_details(&self) -> bool`.

**Accept when:**

- Each of the spec's detail lines appears for a fixture that needs it, and is absent for one that does not.
- A status in a heading uses the same icon as the row.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `details_explain_each_use`: clashes come first, by status, each line naming the other app and shortcut and who gets the keys; then Also Uses These Keys, with the reason it does no harm; then Works, What It Does (a description), Defined In, How to Change. The wording is the one in Decisions, and a seventh use becomes `and 1 more`. `says_when_a_macos_default_was_not_read`. `shows_the_internal_id`. UI: `enter_opens_and_closes_details`; `escape_closes_details_then_hides_kbx`; `details_follow_the_selection`.
- [ ] **Step 2: Run them.** Expected: fail to compile.
- [ ] **Step 3: Implement** the pane at `split.details`, with the row's icons in its headings.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: Explain a shortcut's clashes in its details`.

### Task 14: The filter

**Files:** Create `kbx-app/src/shortcuts_view/filter.rs`; modify `shortcuts_view.rs`, `shortcuts_view/header.rs`. Tests in `tests/shortcuts.rs`.

**Interfaces:**

- Consumes: `ui::action_panel` (`PanelPage`, `PanelSection`, `PanelRow`, `matches`), `outline::Filter`.
- Produces: `filter::page(board: &Board, apps: &[AppLine], current: &Filter, messages: &Messages) -> (PanelPage, Vec<Filter>)`, with the filters in row order; `ShortcutsView::filter(&self) -> &Filter`.

**Accept when:**

- Choosing each status shows exactly the shortcuts counted beside it.
- The filter is All Apps after every `shown`.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `lists_all_apps_statuses_then_apps` (totals beside each; apps in the list's order; only All Apps checked); `cmd_p_filters_by_an_app` (the header names it; Esc closes the filter first); `opens_on_all_apps_every_time` (choose Finder, then `shown`: All Apps); `free_keys_follow_the_filtered_app`.
- [ ] **Step 2: Run them.** Expected: fail to compile.
- [ ] **Step 3: Implement** with the existing panel component; `RowLead` gains an app icon and a status icon.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: Filter shortcuts by app and status`.

### Task 15: Actions

**Files:** Create `kbx-app/src/shortcuts_view/{actions,theme}.rs`; modify `catalog.toml`, `catalog.rs`, `keys.rs`. Tests in `tests/shortcuts.rs` and the module.

**Interfaces:**

- Consumes: `editor.rs` (opens a file), `theme.rs`, `ui::notice`.
- Produces: `actions::page(state: &ActionState, catalog: &Catalog) -> (PanelPage, Vec<ShortcutAction>)`, with `ActionState { shortcut: bool, file: bool, app: bool, planned: usize }` (a shortcut is selected, it has a file, its app can be collapsed, how many moves are planned); `ShortcutAction::{Details, Move, CopyKeys, CopyName, OpenDefinition, Collapse, CollapseAll, CopyChanges, Refresh, Theme, Quit}`. New catalog actions `move` (`cmd-e`), `copy-keys`, `copy-name`, `open-definition`, `copy-changes`.

**Accept when:**

- ⌘K lists exactly the spec's actions, in its order, with those that do not apply left out. Move… is the one exception until Task 16.
- Every action listed does what it says in a test.

**Steps:**

- [ ] **Step 1: Write the failing tests:** `lists_the_actions_in_the_specs_order`; `open_where_defined_needs_a_file`; `copy_change_list_needs_a_plan`; `copies_the_keys` (the clipboard holds `⌃ ⌥ N` and the notice shows); `refresh_reads_the_sources_again` (⌘R runs the fake Keyclash once more; a second ⌘R during it does not); `a_theme_previews_and_escape_restores_it`.
- [ ] **Step 2: Run them.** Expected: fail to compile.
- [ ] **Step 3: Implement.** Move the theme picker's logic from `search_view/theme.rs`. `Move` joins the page in Task 16, with the pane it opens.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: Act on a shortcut from the action panel`.

### Task 16: Planning a move

**Files:** Create `kbx-app/src/shortcuts_view/move_pane.rs`; modify `shortcuts_view.rs`, `shortcuts_view/{actions,footer,list}.rs`, `catalog.toml`, `keys.rs`. Tests in `tests/shortcuts.rs`.

**Interfaces:**

- Consumes: `Plan`, `Board::{uses_of, free}`, `Keys::parse`.
- Produces: `MovePane { entry, text: String, keys: Option<Keys>, uses: Vec<Use>, free: Vec<Keys> }`; `ShortcutsView::{moving(&self) -> Option<&MovePane>, plan(&self) -> &Plan}`.

**Accept when:**

- Review Focus 1 is covered: none of kbx's own keys acts while the move pane is open.
- After a planned move, rows, headings, filter totals and free keys all agree with it.
- The change list on the clipboard equals `Plan::change_list`.
- Nothing but `plan.json` is written.

**Steps:**

- [ ] **Step 1: Write the failing tests:**
  - `cmd_e_captures_the_next_combination`: ⌘E, then ⌃⌥M: `keys` is `ctrl+opt+m`, and the pane says it is free.
  - `kbx_own_keys_are_captured_not_run`: ⌘E, then each of ⌘R, ⌘K, ⌘P, ⌘Q and ⇧⌘.: each becomes the new keys, nothing refreshes, opens, quits or collapses.
  - `typed_words_are_keys`: typing `fn g` and `space s d` gives those keys; `xyzzy` gives none, and ↵ does nothing.
  - `enter_plans_and_escape_cancels`; `a_clash_is_said_but_allowed`; `clicking_a_free_key_uses_it`; `escape_cancels_before_anything_else`; `a_move_in_progress_survives_a_refresh`; `a_range_keeps_its_digits`.
  - `a_move_survives_a_restart`: a new view on the same folder shows the old keys, the new ones and `Planned`.
  - `an_applied_move_leaves_after_a_refresh`: `apply` with the shortcut on its new keys empties the plan and `plan.json`; without the shortcut, Planned shows it as "Not found".
  - `the_planned_filter_copies_and_removes`: ⌘↵ puts the change list on the clipboard; ⌘⌫ removes the selected move, also a "Not found" one.
  - `a_plan_that_cannot_be_saved_says_so`: with an unwritable folder a notice shows, and the move stays on screen.
- [ ] **Step 2: Run them.** Expected: fail to compile.
- [ ] **Step 3: Implement.** Capture with `cx.intercept_keystrokes` while the pane is open, so it comes before key bindings, and drop the subscription when it closes. ↵ and Esc without modifiers keep their meaning; ⌫ deletes typed text. Convert with `keys_from(keystroke: &Keystroke) -> Option<Keys>` in `move_pane.rs`: it reads `modifiers` and `key`, never `key_char`, so ⌥M on an international layout is `opt+m`, not `µ`. A second combination replaces the first; typing text replaces both. Free keys show at most four modifier sets, twelve keys each: the shortcut's own modifiers, then ⌃⌥, ⌥⌘, ⌃⌘ and ⌥⇧, without repeats. A range shows none. An edit is saved to `plan.json` at once.
- [ ] **Step 4: Run the tests**: PASS. Run the gate.
- [ ] **Step 5: Commit** `feat: Plan moves and copy the list of changes`.

### Task 17: Remove the knowledge base

**Files:**

- Delete, domain: `src/{entry,markdown,query,report,row,search,selection,skills,source,sync}.rs`, `src/schema.sql`, `tests/goldens.rs`, `tests/fixtures/{sample,sample-goldens}/`
- Delete, app: `src/{actions,entry_list,filter,fixture,http,navigator,presentation,report_list,search_view,sync_view,tag_images,window_size}.rs`, `src/search_view/`, `src/ui/{chip,command_card,crumb,entry_view,report_pane,row}.rs`, `tests/{ui,showcase,sync_cli}.rs`, `tests/fixtures/tag-accents.json`
- Delete, other: `crates/third-party/`; `tools/design/{showcase,showcase-images}/`; the `design:tag-accents` task; pages 01-chips, 04-*, 05, 07, 11-14, 12-*, 20, 21 and their images in `docs/guides/design/`
- Modify: `Cargo.toml`, both crates' `Cargo.toml` and `src/lib.rs`, `kbx-app/src/{catalog,cli,config,keys,main,trace}.rs`, `kbx-app/src/theme/scheme.rs`, `kbx-app/src/ui/{action_panel,tile}.rs`, `catalog.toml`, DESIGN.md's front matter, `ui/design.rs`, `tools/design/{color.ts,color.test.ts,tasks.toml}`, and the deleted paths in `hk.pkl`, `.jscpd.json`, `dprint.json`, `taplo.toml`, `tombi.toml`, `README.md` and `.github/`

**Interfaces:** nothing new. These stay or move, because kept code uses them:

- `kbx-domain/src/yaml.rs` and `saphyr` stay: DESIGN.md's front matter, the themes and the notes reader need them. Its functions that nothing calls go.
- `presentation::Hue` moves to `ui/design.rs`; `tag_hue`, its fixture, and `tagAccent` in `tools/design/color.ts` with its test go.
- `ui::action_panel` stays, without `RowLead::{Tile, Image, Hash}` if nothing uses them; `tile.rs` stays without `favicon`.
- `editor.rs`, `command_path.rs`, `theme/`, `trace.rs` and the `editor`, `theme` and `colors` settings stay. `preferences_template` and `configure` go.

**Accept when:**

- `rusqlite`, `fmt-rs`, `base64`, `walkdir` and `tree-sitter` are no longer direct dependencies, and `cargo tree -i libsqlite3-sys` finds nothing.
- `crates/third-party` and the `[patch.crates-io]` table are gone.
- The leftover search returns only what step 6 allows.
- No test of Tasks 1–16 was deleted or weakened: list the deleted test files, all of them the knowledge base's.

**Steps:**

- [ ] **Step 1: Check the pages**: page 22 loads nothing from a page to be deleted, and 02, 03, 18 and 19 still draw. 01-list stays if they load it.
- [ ] **Step 2: Write the failing test** `an_old_setting_is_ignored_with_a_notice` in `config.rs`: `sources_path = "x"` loads, with a notice that names it. In `cli.rs`: `sync_is_gone`, `--sync` is refused with the usage text.
- [ ] **Step 3: Run them.** Expected: FAIL, both are still accepted.
- [ ] **Step 4: Delete** the app's files, then the domain's, building after each group. Remove the catalog's `types`, unused actions, screens, panel lists and messages, and the tokens only the old screens used.
- [ ] **Step 5: Remove the dependencies**: `rusqlite`, `fmt-rs`, `base64`, `walkdir`, GPUI Kit's `tree-sitter*` features, the `gpui_platform_macos` patch, and any the build no longer uses, which also ends the hold on `tree-sitter-sequel` (kept only in `Cargo.lock`); remove exceptions in `deny.toml` that no crate needs.
- [ ] **Step 6: Search for leftovers**: `git grep -niE 'knowledge|cheat|bookmark|kodexb|skills_command|sqlite|fts5|favicon|tag.image|showcase'`, outside `tools/tags`, `docs/adr`, `docs/superpowers`, `CHANGELOG.md` and `TODO.md`. What may remain: the notes file's default path (`~/.config/kodexb/…`), and documents that Task 18 rewrites.
- [ ] **Step 7: Run the tests and the gate**: PASS. `tools/tags` tests still pass: `bun test tools/tags`.
- [ ] **Step 8: Commit** `refactor!: Remove the knowledge base`, with a `BREAKING CHANGE:` footer saying that `kbx.db` can be deleted. semantic-release turns that footer into version 1.0.0: confirm it with the owner before the pull request.

### Task 18: Documents, screenshots and the final check

**Files:** Modify `PRODUCT.md`, `DESIGN.md`, `CONTEXT.md`, `AGENTS.md`, `README.md`, `TODO.md`, `tools/design/{tasks.toml,CHANGE-MAP.md,CHECKLISTS.md}`, `tools/size/budget`, both crates' `description`; create `docs/adr/0009-kbx-is-the-shortcuts-app.md`; replace `tools/design/shots/`.

**Accept when:**

- Every _Done when_ line of the spec has its evidence written in the handoff's Claims.
- CONTEXT.md names only things that exist, and every path in it, README.md and AGENTS.md exists.
- The gate passes on the last commit with a clean working tree.

**Steps:**

- [ ] **Step 1: Rewrite the documents** for the new purpose. CONTEXT.md defines Shortcut, Source, Layer, Clash and the four statuses, Free keys, Plan, Move, Change list, Front app, Snapshot, Board and Outline, and drops the words that are gone. ADR 0009 records the choice, the rejected approaches and that it supersedes ADR 0002, 0003 and parts of 0008.
- [ ] **Step 2: Close the tasks**: with `mise x -- xc`, the knowledge-base tasks still open in TODO.md become "won't do", with a dated comment that names ADR 0009.
- [ ] **Step 3: OWNER CHECKPOINT. Update `design:shots`** to start kbx on the fixtures (fake commands, a temporary home) and capture the list, search, free keys, details, move, plan, filter and collapsed apps. It needs the owner's screen, the Accessibility permission and ⌥K free: ask the owner before running it. Compare the shots with page 22.
- [ ] **Step 4: OWNER CHECKPOINT. Measure the size**: `mise run size`. Report the new size to the owner and propose a budget; change `tools/size/budget` only after a yes.
- [ ] **Step 5: Check the spec's "Done when"**, one line each, with evidence: with Ghostty in front, the order; `cmd+shift` against `shift cmd`; each clash rule's test; a move over a restart; with `keyclash_command` set to a name that does not exist, the other sources load and the footer says `● Keyclash Missing`; the leftover search from Task 17 returns only what is allowed.
- [ ] **Step 6: Run `mise run gate`**: PASS.
- [ ] **Step 7: Commit** `docs: Describe kbx as the shortcuts app`. Then finish with `/wip:handoff`.
