# Design system

Source: section 17 of [PROJECT_SPEC](../PROJECT_SPEC.md) and the code in `web/`. This page explains the rules behind the parts. The values live in one place: `web/app/globals.css`. The Keycloak sign-in pages repeat them in `deploy/keycloak/themes/cyberlab/login/resources/css/cyberlab.css`.

## Idea

Rangeway is a network, and learners follow routes through it. The interface speaks the language of transit signs. A route has a colour and a two-letter code. A stop is done, current or ahead. A sign says where you are.

The public landing page (`web/app/page.tsx`) introduces Rangeway with an asymmetric two-column hero pairing a single Signal Yellow primary action with a live-style terminal preview, followed by the ten-discipline `<RangeMap />`, workflow `<RouteLine />`, isolation guarantees, and platform capabilities.

## Rules

| Rule | Reason |
| --- | --- |
| Signal yellow marks the main action of a page and the current position. Nothing else is yellow | One look finds the next step |
| At most one primary button in a view | Two yellow buttons are no signal |
| A route colour always comes with its code or name | Ten colours cannot be told apart by everybody |
| A status always comes with a word or an icon | Same |
| The route line is used only for real sequences: path steps, competition phases, the start of a lab | Elsewhere it would be decoration |
| Panels hold separate objects. Lists and tables hold work. Panels are not nested | A page of equal cards has no order |
| Borders separate, shadows only lift what floats: dialogs, menus, notices | Depth means "above the page" |
| Corners are 2, 4 or 6 pixels | Signs are not pills |
| Text says what happens, in plain verbs and sentence case. An action keeps its name in the notice that follows | "Publish" is followed by "Published" |
| An error says what happened and what to do. An empty list says how to fill it | People should never be stuck |

## Tokens

| Group | Names | Use |
| --- | --- | --- |
| Surfaces | `ground`, `surface`, `raised`, `sunken` | Page, panels, floating layers, wells and hover |
| Text | `ink`, `muted` | Main text, supporting text |
| Lines | `line`, `line-strong` | Separation; borders of controls, which need 3:1 contrast |
| Action | `signal`, `signal-hover`, `on-signal`, `focus` | See the rules above; `focus` is the outline of the keyboard position |
| Status | `good`, `warn`, `bad`, `info`, each with a `-soft` background | State only, never identity |
| Routes | `route-linux` … `route-cloud`, `on-route` | One for each challenge category (`web/lib/categories.ts`) |
| Type | Overpass, Overpass Mono; sizes `xs` to `4xl` | Mono is for flags, addresses, commands and settings |

Dark values are chosen, not computed. `web/tests/unit/contrast.test.ts` checks every used pair in both themes.

## Parts

| File in `web/components/` | Holds |
| --- | --- |
| `ui/button.tsx` | `Button` (primary, secondary, quiet, danger; busy state), `LinkButton` |
| `ui/field.tsx` | `Field` connects label, hint and error with `Input`, `Select`, `Textarea`, `Checkbox` |
| `ui/choices.tsx` | Radio group for a few options |
| `ui/dialog.tsx` | `Dialog` and `Confirm`, whose button names the action |
| `ui/menu.tsx`, `ui/toast.tsx` | Menus; short notices |
| `ui/states.tsx` | `Load` shows skeleton, error with retry, empty and content for one request |
| `ui/table.tsx`, `ui/page.tsx`, `ui/tag.tsx` | Tables that scroll by themselves; page header, sections, figures, facts; tags and route signs |
| `ui/route-line.tsx`, `ui/bars.tsx`, `shell/range-map.tsx` | Sequences; comparisons with the value as text; the map of the ten routes |
| `shell/app-shell.tsx` | Side rail from 1024 px, menu button from 768 px, bottom bar below |

## Accessibility and motion

- Target: WCAG 2.2 AA. axe checks every screen in both themes and at 390, 820 and 1280 pixels ([testing](testing.md)).
- Everything works with the keyboard. The first link of a page jumps to the content.
- State changes take 120 to 200 ms. With reduced motion they take none.
- The page never scrolls sideways. A wide table scrolls inside its own region.
