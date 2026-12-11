# UI conventions spec

The words and controls every screen shares. Read this before adding or renaming a button, a menu, a window or a tool. It sits beside `ui-layout.md` (sizes and breakpoints); this one is about what a control is called, what it looks like and where it goes, so a tech who learns one tab already knows the next.

Most of these rules come with a shared helper in `src/widgets.rs` or `src/inspector.rs`. Use the helper rather than building the look again: then a later change to the rule happens in one place.

## Tool names

One name per tool, the same in the nav, the title-bar strip, the inspector buttons, Results, toasts, hovers, the manual and the wiki:

| Tool | Name |
|---|---|
| Connectivity | Ping, Port Check, Traceroute, Speed Test |
| Discover | Subnet Sweep, Config Export |
| DNS & mail | DNS Lookup, Domain Health |
| Map | Map |
| Notes & results | Notes, Results |
| Utilities | Subnet Calc, Domain join |
| VISIT | Full scan, Claude Handoff, Site report |

The `TABS` table in `src/main.rs` holds the tool names. Results' stored run names (`log.rs`) are a file format: changing one needs an alias for old `results.json` files. Where a stored name differs from the nav's (`Lookup`), `log::shown_name` maps it for the screen; a test keeps the two in step.

## Run bar and status row

- **Run bar:** the main field (`widgets::field`, label column `LEAD_W`, box `MAIN_W`), then **▶ Start** (`widgets::run_button`: Enter starts, Esc stops, **■ Stop** replaces it while running), then what decides the run. One primary button on a screen (`widgets::primary`).
- **A choice of modes** (ICMP | TCP | MTU, Cloudflare | Download | Upload, Flat | Exploded | 3D) is `widgets::segmented`. Picking a value from a long list stays a combo box; an action menu is `widgets::named_menu` ("Servers ▾", "Presets ▾").
- **Options:** `widgets::options`, its values as chips, every setting the next run uses shown.
- **Status row** (`widgets::status_row`): what the run found on the left, starting with what it ran on; on the right **Copy**, **Save…**, then **Export ▾** if there is one (added in reverse). Inputs (Open files…, Import scan…) don't go in a status row. The buttons keep their room; the findings give way, cut with …, whole on hover.
- **Before the first run:** `widgets::empty_state`, a title, a line on what to do, and a first-step button where there's an obvious one.
- **Errors:** `widgets::error` / `error_text` above the rule, as a sentence (`widgets::sentence` capitalises what a lower layer passed up); warnings with `widgets::warning`. A failure that is this computer's, not the network's, stops the run and says so.

## Verbs

| For | Say |
|---|---|
| Start or stop a run | **▶ Start** / **■ Stop** (or **▶** and the tool's own verb: Wake, Check, Listen) |
| Pick files to open | **Open files…** (inside a menu, **Open…**) |
| Let go of one loaded file | **Close** |
| Write one file | **Save X…** (Save…, Save JSON…, Save inventory…, Save report…) |
| Choose a format | **Export ▾**, each item ending in "…" |
| Put a value on the clipboard | **Copy** (a value), **Copy all** (a block), **Copy selected text** |
| End a comparison | **Stop comparing** |
| Hide a bar or close a panel | **×** (`inspector::icon_button`); never a bare ▾ |

## Punctuation, case and counts

- **…** on a button or item that asks for more before it acts (a dialog, a file picker); none on one that acts at once, and none on a submenu (it has ▸).
- **▾** only on a button that opens a menu, through `widgets::menu_label` or `named_menu`.
- **Case:** tool names as in the table; everything else sentence case ("Site report", "Claude skills", "Copy all details").
- **Counts:** `widgets::plural(n, "device", "devices")`. Never "device(s)".
- **Hover text:** no full stop on one phrase or sentence; full stops once there are two or more. A hover for a tool starts lower case after its name ("Port Check: check TCP and UDP ports…").
- **Spelling:** British ("colour", "Centre", "maximised").
- **Units:** `widgets::fmt_ms`, `speed::fmt_rate` (Mbps), durations as Results gives them ("45 s", "1 min 5 s").

## The inspector

A device reads the same wherever it's picked (Subnet Sweep's host, the Map's card): a header with its kind, a ⋯ that holds what the right-click menu holds, then **Ping · Port Check · Traceroute · SNMP**, then **Web · SSH · RDP** only when that port is known open (Subnet Sweep also offers Web when it didn't check the ports). Warnings first, details that don't repeat the header, open ports before the long explanations. Copy items in one order: name, IP, MAC, vendor, **Copy all details**.

## Windows, popovers and dialogs

- **Windows over the app** (Claude Handoff, Site report, the manual, a certificate): `widgets::window`. Compact title bar, centred when it opens, closed by × or Esc, and while it's open Esc is the window's, never the run's behind it. A tall body scrolls so the button row stays on screen at 620 × 400. The commit button is `widgets::primary`, bottom right.
- **Popovers** (Settings, Help, Which port): `widgets::popover_header`, the name in strong text and a × at the right; tall ones scroll.
- **Modal dialogs:** the title in strong text; the verb names the action ("Clear map", "Stop them and switch", "Close anyway"); destructive commits in red text (`widgets::bad`); **Cancel** is always the word. Not settled yet: the order of a dialog's buttons, and when a two-click `widgets::confirm_button` does instead of a dialog.
- **Toasts:** `widgets::toast`. A confirmation goes in 2.4 s; an error stays 7 s and holds under the pointer, wrapped to the window.

## Tick boxes

`widgets::tick`, not `ui.checkbox`: egui rounds a tick box as it rounds a button, and at a button's radius it reads as a radio button.
