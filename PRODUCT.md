# kbx

A native macOS panel that shows every keyboard shortcut on the Mac: search them, see which clash, and plan moves.

## Register

Product.

## Users

- The owner: a keyboard-first developer with a `fn` layer of their own shortcuts over macOS, many apps, a terminal, a
  shell and an editor, who can no longer hold all of them in their head.
- The coding agents that work on kbx. They read this file, [AGENTS.md](AGENTS.md), [CONTEXT.md](CONTEXT.md) and
  [DESIGN.md](DESIGN.md) before changing it.

## Problem

Shortcuts are spread over macOS, each app's menus and the owner's config files. No tool shows them together, says which
can really be active at the same time, or helps to reorganise them. So keys are forgotten, clash without notice, or are
avoided because nobody knows whether they are free.

## Product Purpose

After ⌥K, answer three questions:

1. What can I press here? The front app's shortcuts come first, then those active around it.
2. Do these keys clash, or are they free?
3. What do I change, and where, to reorganise my shortcuts?

## Brand Personality / Tone

Quiet, fast, native. kbx looks and speaks like Raycast: Title Case labels, short verbs ("Copy Keys", "Move…"), no
exclamation marks, no chatter.

## Anti-references

- A web page in a window.
- Centred modal dialogs for anything that belongs to a control.
- Dense dashboards: colour, borders and counters everywhere.
- A drawing of a keyboard: it shows one layer at a time and hides the names.
- Anything slower than typing.

## Design Principles

1. **Keyboard first.** Every action has a shortcut or a row in ⌘K, and its keys are shown where the action is.
2. **Say what is known, and no more.** Free means "nothing kbx knows of uses these keys"; what depends on the focus is
   _May Clash_.
3. **Plan, never apply.** kbx lists the changes to make; the owner or an agent makes them.
4. **Copy Raycast's behaviour, follow the approved design.** Raycast is the reference for behaviour; the approved pages
   (`docs/guides/design/`) are the reference for the look; every departure is recorded in DESIGN.md's Adaptations.
5. **Overlays open where they are invoked.** Actions above the Actions button, filters under the filter button.
6. **Never block typing.** Reading a source never stalls a keystroke, and a source that fails never empties the list.

## Accessibility & Inclusion

- Body and label text meet WCAG 2.2 AA (4.5:1) on every surface they sit on; tertiary text (`faint`: counts, hints,
  section labels) at least 3:1 on the window and popovers (owner, 2026-10-13, O1); the `theme::legibility` test checks
  every shipped theme.
- Nothing is told by colour alone: each status has its own icon and a tooltip with its name and meaning.
- Every control is named for assistive technology ([compliance checklist](docs/guides/compliance.md)).

## Offer

Free, for personal use. No pricing, no accounts, no telemetry.

## Boundaries

- Reads other apps' settings and files; never writes them. It writes its plan, its cache, its themes and the chosen
  theme.
- Never runs a shortcut.
- One user, one machine; macOS only.
- Always dark.

## Stack

Architecture, commands and rules: [AGENTS.md](AGENTS.md). Vocabulary: [CONTEXT.md](CONTEXT.md). Visual design:
[DESIGN.md](DESIGN.md).
