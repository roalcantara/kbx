# kbx

## Project Name and Description

kbx is a macOS panel, opened from anywhere with ⌥K, that shows every keyboard shortcut on the Mac: macOS's, each app's
and your own. Search them by name or by keys, see which ones clash and which keys are free, and plan moves. It is
written in Rust on [GPUI Kit](https://gpui-kit.com), and is inspired by Raycast.

**Who it's for.** Keyboard-first developers on macOS with more shortcuts than they can remember: a `fn` layer, a window
manager, a terminal, a shell, an editor and every app's menus. kbx never changes a setting: it lists what to change, and
where.

## Technology Stack

- Rust 1.101 (edition 2024), Cargo workspace
- GPUI Kit for the UI
- YAML through saphyr; JSON through serde_json
- Keyclash for macOS's and the apps' shortcuts, run as a command
- mise for tool versions and tasks; hk for git hooks and quality steps; Bun for the scripts in `tools/`

## Project Architecture

| Crate / folder      | Role                                                                                                    |
| ------------------- | ------------------------------------------------------------------------------------------------------- |
| `crates/kbx-domain` | The engine: shortcuts, the sources they are read from, clashes, free keys and the plan of moves. No UI. |
| `crates/kbx-app`    | The GPUI Kit application: a resident panel opened by a global hotkey.                                   |

`kbx-domain` never depends on a UI crate; the `domain-purity` hk step enforces it. See [CONTEXT.md](CONTEXT.md)
for the domain vocabulary and [docs/adr](docs/adr) for the decisions.

## Getting Started

**Quickstart.**

```bash
brew tap roalcantara/kbx https://github.com/roalcantara/kbx
brew install roalcantara/kbx/kbx
brew install --cask hitpoint-hi/tap/keyclash # reads macOS's and most apps' shortcuts
brew services start kbx                      # now and at every login, in the background
```

Then press **⌥K** anywhere to open the panel. kbx reads the shortcuts by itself; the front app's come first.

| Key     | Does                                                          |
| ------- | ------------------------------------------------------------- |
| type    | search names, apps, groups and keys: `new tab`, `cmd shift`   |
| ↑ ↓     | move the selection; ⌘↑ ⌘↓ the ends, Page Up/Down a page       |
| ↩       | show or hide a shortcut's details; expand a collapsed app     |
| ⌘E      | plan new keys for the shortcut: press them, or type them      |
| ← / →   | collapse / expand the app; in a search, move the text cursor  |
| ⌘.      | collapse or expand every app                                  |
| ⌘P      | filter by app or status (clashes, may clash, planned)         |
| ⌘K      | all actions, and the themes                                   |
| ⌘R      | read the shortcuts again                                      |
| ⌘↩ / ⌘⌫ | with the Planned filter: copy the change list / remove a move |
| Esc     | close what is open, then hide the panel                       |
| ⌘Q      | quit kbx                                                      |

Search only modifiers, such as `cmd shift`, and the free keys with them come first.

In a Brewfile, two lines install kbx, start it and restart it after an update:

```ruby
tap "roalcantara/kbx", "https://github.com/roalcantara/kbx"
brew "roalcantara/kbx/kbx", trusted: true, restart_service: :changed
```

kbx has no Dock icon: it lives behind ⌥K until you quit it, and the service starts it again at the next login or after a
crash. Only one runs: starting `kbx` again shows its panel. If another app holds ⌥K, kbx opens and says so.

**Where the shortcuts come from.** Each source is optional: one that is missing or fails is named in the footer, and the
others still load.

| Source     | Gives                                       | Setting in `~/.config/kbx/config.toml`                   |
| ---------- | ------------------------------------------- | -------------------------------------------------------- |
| Keyclash   | macOS and every app                         | `keyclash_command`                                       |
| `fn` layer | your `fn` shortcuts                         | `hotkeys_path` (`~/.config/dots/hotkeys.json`)           |
| Ghostty    | its shortcuts beyond its menus              | `ghostty_command`                                        |
| neovim     | its global mappings that have a description | `nvim_command`                                           |
| Notes      | zsh, Raycast, and names for the other apps  | `notes_path` (`~/.config/kodexb/sources/shortcuts.yaml`) |

`config.toml` also takes `theme`, `[colors]`, `editor` (`"zed {file}:{line}"`, for Open Where Defined) and any key of the
[catalog](crates/kbx-app/assets/catalog.toml). kbx keeps its plan, its cache and the app icons in
`~/Library/Application Support/kbx/`. A `kbx.db` there is left from versions before 1.0 and can be deleted.

**Working on it.**

```bash
mise run setup # tools, crates, git hooks
mise run gate  # every quality gate, stopping at the first failure
mise run app   # build kbx and start it in place of the running one; --trace logs its latencies
```

`mise run app` stops the installed kbx first; `brew services start kbx` brings it back.

`mise run package` builds `target/packager/kbx.app` and signs it ad hoc. Homebrew's formula installs it without a
question; a copy downloaded in a browser is refused by Gatekeeper, which wants a Developer ID and notarization
(`codesign --options runtime`, `xcrun notarytool`).

## Project Structure

Four folders at the root, each named by a widely used convention; the `root-layout` hk step fails on a fifth.

```text
crates/                     Rust code
  kbx-domain/                  the engine; tests/fixtures/ holds the sample shortcuts
  kbx-app/                     the GPUI Kit app (assets/catalog.toml: actions, keys, words, contexts)
Formula/                    Homebrew's formula: the released app and its login service (ADR 0010)
docs/                       adr/, doctrine/, guides/
tools/                      developer tooling
  graph/                      code graphs for agents: CRG, Gortex, Graphify (see its README)
  design/                     the design kit: palettes, validation, screenshots
  size/                       the release binary's size budget and its check
  tags/                       tag tools for a folder of YAML notes, not used by kbx itself
  ast-grep/ icon/             lint rules, the app icon's source
```

- **Where things go.** Rust code in `crates/`; prose in `docs/`; anything that helps build, check or measure in
  `tools/`, one folder per tool. Test data lives with the crate whose contract it is (`<crate>/tests/fixtures/`).
- **Product and design** are described at the root: [PRODUCT.md](PRODUCT.md) (what kbx is for) and
  [DESIGN.md](DESIGN.md) (how it looks; read it before any UI change).
- **Root files** are the configs each tool looks for there. Moving tool configs into `.config/` is a later decision
  (`TODO.md`).
- **Hidden folders** are owned by tools: `.github/` (CI, ADR 0007) and `.mise/` (the npm and pipx tools' locks that
  `mise.lock` points to, written by `mise lock`). `.agents/` and `.claude/` hold agent wiring and skills.
- **Local state** (`target/`, `tmp/`, code graphs, agent worktrees) is gitignored; generated output goes to `tmp/`.

## Key Features

- Every shortcut in one list, the front app's first, then what is active around it.
- Search by name and by keys, in any order: `cmd+shift` is `shift cmd`.
- Clashes judged by where each shortcut is active, each with who gets the keys.
- Free keys for an app, and moves planned on them; the statuses update as if they were made.
- A Markdown list of the changes, for you or an agent to apply.
- Themes: base24 colour schemes, previewed as you move through them.

## Development Workflow

| Command                                               | Does                                                                             |
| ----------------------------------------------------- | -------------------------------------------------------------------------------- |
| `mise run setup`                                      | install everything                                                               |
| `mise run graph setup`                                | initialize the code graphs for agents (CRG, Gortex, Graphify)                    |
| `mise doctor project`                                 | verify toolchain, code graph health and secrets                                  |
| `mise run gate`                                       | all gates in order; `--fast` runs tests and clippy only                          |
| `mise run package`                                    | build and sign `kbx.app` in `target/packager`                                    |
| `mise run show`                                       | (re)start kbx with the panel showing, without ⌥K                                 |
| `mise run tags:suggest` / `tags:apply` / `tags:check` | propose, apply and check tag merges in a notes folder (tag conventions doctrine) |
| `mise run ci`                                         | what CI checks: the gate on macOS, `ci:lint` and `ci:test` elsewhere             |
| `mise run release -- --dry-run --no-ci`               | preview the next release (`GITHUB_TOKEN=$(gh auth token)`)                       |
| `hk check --all`                                      | every baseline step over the whole repository                                    |
| `hk test`                                             | the tests of the hk steps themselves (needs the network)                         |

Commits follow Conventional Commits with a sentence-case subject; hk checks the message.

**Releases.** Every push to `main` is checked on GitHub Actions, and one with a `feat`, `fix` or `perf` commit is released:
semantic-release picks the version, updates [CHANGELOG.md](CHANGELOG.md) and the formula, tags it and publishes a
[GitHub Release](https://github.com/roalcantara/kbx/releases) with `kbx.app` for Apple silicon. How and why:
[ADR 0007](docs/adr/0007-releases.md) and [ADR 0010](docs/adr/0010-installed-by-homebrew.md).

## Coding Standards

- The Rust best practices in `~/.agents/skills/rust-best-practices`, and the GPUI Kit Coding and Design Guides.
- Typed errors (`thiserror`) in libraries; no `unwrap`, `expect`, printing or `process::exit` outside tests and
  `main`.
- One concept per file, named after it; a folder carries context.
- Use the vocabulary in [CONTEXT.md](CONTEXT.md).

## Testing

```bash
cargo nextest run --workspace # Rust tests
bun test tools/               # the tested modules of the TS tools
```

The tests read made-up shortcuts (`crates/kbx-domain/tests/fixtures/shortcuts`), one file per source, in the shape each
source really gives; the app's tests run them through fake commands. They never read the machine's own shortcuts.

## Contributing

Every change passes `mise run gate`.

**Roadmap.** The work ahead lives in [TODO.md](TODO.md), pending tasks after the done ones. Next: a Developer ID
signature and notarization, and a universal binary.

## License

[MIT](LICENSE).
