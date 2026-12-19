<!--
Maintainers: the manual is text only, no screenshots. Say what's on screen in
words, and update a chapter in the same pull request as the change it
describes. See "Updating this manual" at the end.
-->

# is-alive user manual

A field guide to **is-alive**, the portable network tester for site visits: what every tab does, what every control means, worked examples with real numbers, and what to do when something doesn't look right.

This manual describes **is-alive 0.44.3**, and is built into the app: **Help** at the bottom right, then **Manual**, or **F1** for the chapter about the tab you're on. It works with no network. The [wiki](https://github.com/hammerknife404/is-alive/wiki) has a shorter page per tab, and the [follow-along guide](../../FOLLOW-ALONG.md) is a 20-minute walk-through for people new to networking.

## Contents

1. [Introduction](#1-introduction)
2. [Download and first start](#2-download-and-first-start)
3. [The window](#3-the-window)
4. [Ping](#4-ping)
5. [Port Check](#5-port-check)
6. [Traceroute](#6-traceroute)
7. [Subnet Sweep](#7-subnet-sweep)
8. [DNS Lookup](#8-dns-lookup)
9. [Domain Health (mail and domain)](#9-domain-health-mail-and-domain)
10. [Config Export](#10-config-export)
11. [Map](#11-map)
12. [Notes](#12-notes)
13. [Speed Test](#13-speed-test)
14. [Subnet Calc](#14-subnet-calc)
15. [Domain join](#15-domain-join)
16. [Results](#16-results)
17. [Settings and themes](#17-settings-and-themes)
18. [Keyboard and mouse](#18-keyboard-and-mouse)
19. [Claude Handoff](#19-claude-handoff)
20. [Privacy and security](#20-privacy-and-security)
21. [Troubleshooting](#21-troubleshooting)
22. [Glossary](#22-glossary)
23. [Updating this manual](#23-updating-this-manual)

---

## 1. Introduction

is-alive answers the questions you have on a site visit, from one small program:

- **Is it up?** Ping a device, check which services it offers, trace the route to it.
- **What's on this network?** Sweep the subnet for every live device, with names, MAC addresses and vendors.
- **Does the name work?** Look up any DNS record from any resolver, or compare them all.
- **Is the email set up safely?** Check MX, SPF, DMARC, DKIM, blacklists and a dozen more in one go.
- **Is the line good enough for calls?** Measure speed, latency, jitter, loss, bufferbloat and a VoIP quality score.
- **How is it wired?** Read UniFi, SonicWall and Meraki configs offline, and draw the network as a map from the UniFi and SonicWall ones. Meraki configs go into the Claude Handoff and JSON for Claude, but aren't drawn on the Map.
- **What did I find?** Keep notes for the visit, collect every result, and export them for a ticket or report.

It is one file: `is-alive.exe` on Windows, `is-alive-x86_64.AppImage` on Linux. There's no installer, it doesn't need administrator rights, and it doesn't send anything anywhere unless you run something (see [Privacy and security](#20-privacy-and-security)).

**Who it's for:** field technicians and anyone who looks after small and medium networks. You don't need to know the theory: each chapter says what to type, what you'll see and what it means.

> ⚠️ **Before you scan someone's network:** Port Check and Subnet Sweep (and the **Full scan**, which includes both) probe other devices. That's normal network testing, but security software can flag it as a scan. Only scan networks you're allowed to test, and tell the site's IT contact first.

---

## 2. Download and first start

### Download

1. Open the [latest release page](https://github.com/hammerknife404/is-alive/releases/latest).
2. Under **Assets**, download the file for your computer:
   - **Windows:** `is-alive.exe`
   - **Linux:** `is-alive-x86_64.AppImage`
3. Optional: each file has a `.sha256` beside it. To check the download wasn't damaged or changed, compare its SHA-256 (Windows PowerShell: `Get-FileHash .\is-alive.exe`; Linux: `sha256sum is-alive-x86_64.AppImage`) with the one in the `.sha256` file.
4. Optional, to check who built it: every release published after 12 November 2026 carries a *build attestation*, a statement signed through GitHub that this exact file was built by the project's own build from the published source. With the [GitHub CLI](https://cli.github.com) installed, `gh attestation verify is-alive.exe --repo hammerknife404/is-alive` (or the `.AppImage`) names the build and the commit, and fails for a file built anywhere else. The checksum only shows the download wasn't damaged.

Put the file anywhere you like: the desktop, a tools folder, a USB stick. It runs from where it is.

**To carry everything with it** (a USB stick, or a client's computer you want to leave as you found it), make a folder named `is-alive-data` beside the program before you start it. is-alive then keeps its settings, sites, notes, maps and runs in that folder and puts nothing in the computer's profile. See [Portable mode](#portable-mode).

### Windows

1. Double-click `is-alive.exe`.
2. The first time, Windows may show a blue box: **"Windows protected your PC"**. This is Microsoft SmartScreen, and it appears for any program that isn't from a large publisher. Click **More info**, then **Run anyway**. Windows remembers the choice for this file.
3. Windows may also show an **"Open File - Security Warning"** box with **Publisher: Unknown Publisher**. Click **Run**. (Untick *Always ask before opening this file* first if you don't want to see it again.)
4. The window opens on the **Ping** tab.

**Why "Unknown Publisher"?** A program shows its publisher only when it's code-signed, and is-alive isn't, so Windows can't name a publisher and shows *Unknown Publisher*. The download is still the one built by the project's GitHub release workflow: the `.sha256` check above confirms you have exactly that file.

The `.exe` carries everything it needs: a fresh Windows 10 or 11 doesn't need the Visual C++ Redistributable or anything else installed.

If the window never appears, see [Troubleshooting → The .exe doesn't open](#the-exe-doesnt-open).

### Linux

The AppImage needs permission to run, once:

- **From the desktop:** right-click the file → **Properties** → **Permissions** → tick **Allow executing file as program**, then double-click it.
- **From a terminal:**

  ```sh
  chmod +x is-alive-x86_64.AppImage
  ./is-alive-x86_64.AppImage
  ```

It runs on any desktop Linux with glibc 2.35 or newer (Ubuntu 22.04, Debian 12, Fedora 36 and later).

### Opening files directly

You can open a config or map file in is-alive straight from your file manager (**Open with → is-alive**), by dragging it onto the window (see [Dropping files](#dropping-files)), or from a command line (`is-alive.exe backup.unf`). Files opened with **Open with** or from a command line go to [Config Export](#10-config-export). The site that was open last opens as usual, its own configs read again first; the files you opened join them, and the site remembers them too.

### Updates

When is-alive starts, it asks GitHub whether a newer release is out (you can turn this off: see [Settings](#17-settings-and-themes)). If one is, a green **Update: v…** link appears at the bottom right, in the status bar. Clicking it opens that release's download page; nothing is downloaded or installed for you. To update, download the new file and replace the old one. Your settings and notes are kept: they live in your profile folder, not next to the program.

---

## 3. The window

Five parts, the same on every tab:

| Where | What's there |
|---|---|
| **Top**: the title bar | The site you're working on (**● Scratch ▾** until you make one; a long name is cut with …, whole on hover), then the tools of the nav row you're in, to switch between them |
| **Left**: the nav | **VISIT** (Full scan, Claude Handoff, Site report) at the top, then **TOOLS**: six rows of tools, a dot on a row with one running (on a short window both scroll, and a **▴** above them or a **▾** under them says there are more that way); **Settings** and **Help** at the foot. **Tab** moves through the rows, ringed as it goes |
| **Middle** | The tab you're on: its run bar, **Options**, the status row and the results |
| **Right**: the inspector | What you picked on a tab with things to pick: a device in Sweep, a card on the Map |
| **Bottom**: the status bar | This computer's LAN address, gateway, the switch port it's plugged into (**Which port?** until it's known), the domain it's joined to and its public (WAN) address, **Refresh**; what's running and the version on the right, with **Update: v…** beside it when a newer release is out |

The first time it opens, is-alive takes 1120 × 720, or the whole screen on a small one (a 1080p laptop at 150%, or 1366 × 768), so the status bar isn't left under the taskbar. After that it opens at the size you left it, maximised if it was.

### The title bar (top)

- **The site** at the top left (**● Scratch ▾** until you make one): the client site you're working on. Its menu switches sites, makes and renames them, and opens **Claude Handoff…**, which gathers the visit for Claude, and **Site report…**, which puts it on one web page. See [Sites](#sites) below, [Claude Handoff](#19-claude-handoff) and [Site report](#site-report).
- **The open row's tools** to its right, starting in line with the tab's content (just right of the nav), so they sit over the run bar they switch; with the nav folded to a rail, just after the site. A nav row with more than one tool (Connectivity holds Ping, Port Check, Traceroute and Speed Test) shows them here side by side, the one on screen lit: one click from Ping to Port Check. Each has its icon and name, or only its icon in a window under 1100 points wide; hover one for its name, what it does and its **Ctrl** shortcut. A row with one tool (Map) shows nothing here.

### The nav (left)

- **VISIT**, at the top: the visit as a whole.
  - **Full scan** runs a quick health check of this network ([below](#full-scan)). Faint while a tool is running.
  - **Claude Handoff** gathers the visit for Claude, step by step ([Claude Handoff](#19-claude-handoff)).
  - **Site report** puts the visit on one web page ([Site report](#site-report)).
- **TOOLS** under it: thirteen tools in six rows. Click a row for its tools; it opens on the one you used last in it, and its tools switch in the title bar.

  | Row | Its tools |
  |---|---|
  | **Connectivity** | Ping, Port Check, Traceroute, Speed Test |
  | **Discover** | Subnet Sweep, Config Export |
  | **DNS & mail** | DNS Lookup (with WHOIS), Domain Health (mail and domain) |
  | **Map** | Map |
  | **Notes & results** | Notes, Results |
  | **Utilities** | Subnet Calc, Domain join |

  The app names each tool as this manual does. Hover a row for what it holds and each tool's shortcut (**Ctrl+1** … **Ctrl+9** for the first nine, **Ctrl+0** for Results), which goes straight to that tool.
- **Open or folded.** The nav is open, with each row's icon and name, in any window 1100 points wide or more, on every tab. In a narrower window it folds to a rail of icons, a line in place of the **VISIT** and **TOOLS** headings. Hover an icon for its name. **Fold** / **Open** at the foot of the nav keeps it the way you set it; set it back the way the window would have it and it follows the window's width again. In a very short window the rows under **VISIT** and **TOOLS** scroll (with the mouse wheel or two fingers), and the one you're on is brought into view when you change tools.
- **Each tool's icon has a colour of its own**, in every theme: thirteen tools, thirteen colours, as light and as strong as that theme's Map colours, so a tool is quick to spot in the rail and is the same colour wherever you learnt it. Settings, Help and Fold are in the text's colour.
- **A pulsing dot** on a row means one of its tools is running. Runs keep going when you switch tabs, so you can start a sweep, look at the map, and come back.
- **Settings** at the foot of the nav: theme, network options and where the app keeps its files. See [Settings and themes](#17-settings-and-themes).
- **Help** below it opens the Help menu. First what's built into the app, so it works with no network: **This tab** (the manual's chapter about the tab you're on; **F1** does the same), the whole **Manual**, **Troubleshooting**, and **Keyboard and mouse**. Then, online in your browser: the **Wiki**, the **Follow-along guide**, **Release notes**, **Report a problem** (a new GitHub issue with the version and system filled in; nothing is sent until you submit it there) and **Source on GitHub**.
- **The manual** opens in a window of its own: the chapters down the left, **Find** above them to list only the chapters that mention a word. Keep it beside is-alive or on another screen while you work; close it like any window.
  - **The app keeps the keyboard.** The manual opens beside it without taking focus, and the two work independently: click either to use it. **F1** with the manual open turns it to the tab's chapter and flashes it in the taskbar rather than pulling it in front of your work.
  - **Back in is-alive** (top right, beside the chapter's title) puts it in a window over the app instead, closed with **×** or Esc; **Pop out** there moves it back out. It opens the same way next time.
  - **Links** in it work: one to another chapter or heading (*see [Sites](#sites)*) opens it there, and a web link opens in your browser.

### Sites

A site keeps one visit together: its **notes**, its **saved maps** and the **notes on its cards**, its **Results**, and the **configs** it had open. Configs are remembered by where they are on disk, never copied: a backup holds passwords. **Config Export**, **Map**, **Notes**, **Results** and the **Claude Handoff** all work on the site that's open, and its name is in the window's title.

- **New site…**: name it after the client and building. **Start with** *an empty site*, or *what's open now* to take the notes, configs, map and Results you already have along. In Scratch with notes, Results, a sweep or configs already there (the visit began before the site was made), *what's open now* is picked to start with; otherwise *an empty site*.
- **Switching** (click a site in the list): the open site keeps its notes, saved maps, card notes, Results and the list of its configs. Then everything else is cleared from memory: the configs and the passwords and keys taken from them (so Notes stops hiding one site's secrets in another's notes), the sweep and the live map, Results, Domain join's **Other computers** (the box and its answers), and the Claude Handoff's details. The other site opens as it was left, its Results with it, its configs read again from where they are. A switch waits while a tool runs (Domain join included), so no run's results land in the other site: the dialog names what's running and offers **Stop them and switch**, which stops them as their **■ Stop** would (what each found so far goes to this site's Results) and switches once they've ended. A config that isn't there (a USB stick not plugged in) is named, and stays on the site's list until **Clear map**; so does one that's there but couldn't be read, to be tried again next time. Let Config Export finish reading and a Claude Handoff finish saving (the dialog says which); a saved map with changes not saved is named so you can **Update** it first. With **Autosave** off and the notes changed, it asks first: **Save notes and switch**, or **Switch, don't save**.
- **What doesn't change with the site:** how you look at things. The Map keeps its layout, **Clients** level, **Links** view, **Trace to WAN**, the roles you faded out, Layers and the legend; Notes keeps **Edit / Split / Preview**, the outline and the highlight; Config Export keeps **Client names**, so a site's UniFi backup is read again with the clients the Map shows. Settings, the nav and the tools' options don't change either.
- **Scratch** is no site: the notes and saved maps kept outside any site, as before sites existed. It doesn't remember configs.
- **Rename this site…** changes its name; **Delete a site…** deletes another site's notes, saved maps and card notes (its configs stay where they are).
- is-alive opens the site that was open when it closed. **Closing while something runs** asks first: **Stop and keep in Results** (each run stops as its **■ Stop** would and is kept with the site, then is-alive closes), **Close anyway** (the runs under way are lost) or **Cancel**.
- **One copy at a time.** Starting is-alive while it's already open (say, with **Open with** on a backup) shows *is-alive is already open* and goes no further: two copies would write over each other's notes, Results and maps. A portable `is-alive-data` folder is its own: a copy using one doesn't stop a copy using the profile.

**Results** stay with their site: every run is saved in the site's folder as it finishes, so the last visit's Full scan is there when you come back, and its [Site report](#site-report) can include it. **Keep with site** on the Results tab turns that off. Scratch keeps its Results for a day (**Keep for a day**, the same setting): a crash, a flat battery or closing by mistake doesn't lose the visit, but runs older than 24 hours are gone the next time is-alive starts, whichever site it opens, so one client's runs don't follow you to the next.

### How every tab is laid out

All the testing tabs work the same way:

1. **The run bar:** the main field first (Host, Ranges, Domain…), **▶ Start** right after it, and what decides the run (Ping's ICMP or TCP, Port Check's ports, DNS Lookup's type and resolver).
2. **Options** under it: the rest of the settings, folded. Their values show as small chips (*Normal*, *timeout 750 ms*, *names*), so you can see how the next run will go; click **Options** (the word or its arrow) to change them. The tab remembers it open or folded while the app runs.
3. **The status row** under it: what the run found on the left (counts, loss, time taken), **Copy** and **Save…** on the right (Subnet Sweep adds **Export ▾** for its table). **Copy** puts the result on the clipboard for a ticket or email; **Save…** writes it to a text file.
4. **The results** below. Before the first run, a short explanation says what to do.
5. **The inspector** on the right, where a tab has things to pick (a device in [Subnet Sweep](#7-subnet-sweep), a card on the [Map](#selecting-cards)): the picked item's details and what you can do with it. On a small window it floats over the results instead of squeezing them, and **Esc** closes it.

**Enter** in the main field starts a run, and **Esc** stops it (so does **■ Stop**, which replaces Start while a run is going). One press of Esc does one thing: if you were typing in a box, it only leaves the box; if a menu is open, it only closes the menu; if a window is open over the app (the Claude Handoff, the Site report, the manual, a certificate), it only closes the window (the top one, if there are two); if the inspector floats over the results, it only closes the inspector. Only an Esc with none of those stops the run. A target that won't read (a typo in the range or host) says what's wrong and leaves the last run's results as they were, and a run's report and its row in Results name what it ran on, even if you've typed the next target in the box since. A small spinner turns while it works. It holds still while the window is behind another one, so a ping left running for hours doesn't keep redrawing the window. Copies and saves confirm themselves with a short message at the bottom of the window; one that says something went wrong stays about seven seconds, says why, and holds while the pointer is on it.

Every text box has a right-click menu with **Cut**, **Copy**, **Paste** and **Select all** (see [Copying and pasting](#copying-and-pasting)).

**What the boxes accept.** Every text box has a length limit (see [Privacy and security](#20-privacy-and-security)) and quietly drops hidden characters that come along with a paste: control characters, zero-width spaces and the invisible marks that can make one name look like another. A value the box can't use gets a plain message saying why, and the run doesn't start until it's fixed. For example, typing `22,99999` in Port Check's **Ports** says *'99999' isn't a port (1 to 65535)*.

A **Host** box (Ping, Port Check, Traceroute) takes any of these, so you can paste what you have without tidying it first:

| You paste | It uses |
|---|---|
| `printer01`, `google.com` | The name |
| `192.168.1.1`, `2606:4700::1111` | The address |
| `fe80::1%eth0` | An IPv6 link-local address with its zone (the network interface) |
| `[::1]:443`, `nas.local:5001` | The host; in Ping's **TCP** mode the port too, and in Port Check the port replaces the **Ports** list |
| `https://portal.example.com/login` | `portal.example.com` |
| `bücher.de`, `пример.рф` | Names in any language (looked up in their DNS form) |

### Copying and pasting

Anything you can read in the app you can copy: select it with the mouse and press **Ctrl+C**, or right-click it. The menus use the same three words everywhere: **Copy selected text** is what you selected (offered when you right-click the text you selected), **Copy** is a value whole, and **Copy all** is a whole block of text.

| Right-click on | The menu |
|---|---|
| A text box (Host, Range, the Notes editor, a search or filter box, a setting) | **Cut**, **Copy**, **Paste**, **Select all**. Cut and Copy are greyed until text is selected; Paste is greyed when the clipboard holds no text (when another program is holding the clipboard, Paste stays on); a read-only box (a file opened in Notes) has no Cut or Paste |
| A hidden box (SNMP's **Community**) | **Paste** and **Select all** only: what's typed in it never leaves by copy, by the menu or by Ctrl+C |
| A value in the inspector (an address, MAC, name, vendor, serial, version, a finding or detail line), a card's name at the top, a port chip, a Map run's line | **Copy**: the whole value. With part of it selected, **Copy selected text** too |
| Other text you've selected (a heading, a hint) | **Copy selected text** |
| A run's output in **Results**, or the Notes preview | **Copy all**, and **Copy selected text** when you right-click what you selected. The preview's **Copy all** copies the notes as Markdown, redacted, as **File ▾ › Copy** does, with each photo as its *Photo N* marker rather than the picture |
| A cell in a Results table | **Copy** (the whole cell, even when it's cut short with …) and **Copy row** (its cells separated by tabs, so they paste into a spreadsheet's columns) |
| A row in Subnet Sweep (or **⋯** in its inspector) | **Copy name**, **Copy IP**, **Copy MAC**, **Copy vendor** (each only when the host has one, the value on the right), **Copy all details**, then **Wake**, **Domain join** and **On map** (see [A device's details](#a-devices-details)) |
| A card on the Map | **Copy name**, **Copy IP**, **Copy MAC**, **Copy all details** (see [The right-click menu](#the-right-click-menu)) |
| **LAN**, **Gateway** or **WAN** in the status bar | **Copy**: the address alone, without the word in front |
| **Port** in the status bar, once heard | **Copy**: the port's name (*Gi1/0/12*) |

- **Select** by dragging across text; a double-click selects a word, a triple-click a line. A selection can run across several lines and labels.
- **Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+A** work as they always have (**⌘** on a Mac).
- **Every copy goes the same way**, whether from a menu, a **Copy** button or Ctrl+C: kept out of clipboard history and cleared when the app closes (see [Privacy and security](#20-privacy-and-security)). Copying only puts on the clipboard what's already on your screen; what the exports, the Site report and the Claude Handoff include, and what they redact, doesn't change.

### The status bar (bottom)

- **LAN** is this computer's address and subnet (for example `192.168.1.50/24`).
- **Gateway** is the router this computer sends internet traffic to.
- **Port** is the switch port this computer is plugged into (*Port Gi1/0/12*), once [Which port am I on?](#which-port-am-i-on) has heard it; until then it reads **Which port?**, and while it listens, *Port: listening 42 s*. Click it to open Which port; hover it for the switch's name.
- **Domain** is how this computer is joined: the Active Directory domain (`corp.example.com`), **Entra · tenant** for a computer joined only to Entra ID, **none** for a workgroup computer. Hover it for the details, click it for the [Domain join](#15-domain-join) tab.
- **WAN** is the public address the internet sees for this network. It's looked up when the app opens (one DNS query to OpenDNS), on **Refresh**, and by a **Full scan**. If you turned that off in Settings it says *not looked up*.
- **Refresh** reads the LAN, gateway and domain again and looks up the WAN address, for when you've plugged into a different network.
- **What's running** on the right (*Ping, Subnet Sweep running*), so a run on another tab isn't forgotten. Click it to go to that tool (with several running, pick one from its list).
- **The version** at the far right (**v** and a number) is the one you're running: worth including when you report a problem.

What can be clicked (the port, the domain, **Refresh**, what's running and **Update**) is in the link colour, underlined under the pointer; **Tab** reaches each one.

On a window under 1100 points wide the words *LAN*, *Gateway*, *Port*, *Domain* and *WAN* drop off in front of an address or a name (*Port Gi1/0/12* reads *Gi1/0/12*, *Port: listening 42 s* reads *listening 42 s*; **Which port?** stays), and what isn't one is said short: *LAN ?*, *Gateway ?*, *Domain ?* (not checked yet, or unknown), *no domain* (a workgroup computer), *WAN ?*. Hover an item for what it is. What's running is a count (*2 running*, its names on hover), so everything still fits at the smallest size.

### Which port am I on?

A managed switch announces itself on every port every 30 to 60 seconds: its name, which port this is, the port's VLANs and the switch's management address. **Which port am I on?** listens for that, so you don't have to trace a cable to find the drop. Click **Port** (or **Which port?**) in the status bar, then **▶ Listen**.

- **It only listens.** Nothing is sent: it waits for the switch's own **LLDP** or **CDP** announcement on the wired adapter (the one with this computer's LAN address, else the first with a link), for up to 65 seconds, and stops at the first one heard. A countdown shows how long is left; **■ Stop** ends it. It isn't a running test, so a Full scan can run meanwhile.
- **Plug in a cable.** Wi-Fi never carries these announcements. With no wired adapter, or one with no link (no light on the port: a dead drop or a port that's shut down), it says so straight away. It still works on a drop that gave no address, since the switch announces itself on the wire either way.
- **What you see:**

| Line | What it is |
|---|---|
| **Switch** | The switch's name (LLDP's system name, CDP's device ID) |
| **Port** | The port you're on, as the switch names it (*Gi1/0/12*) |
| **Port desc.** | The port's description, often the patch-panel or room label |
| **VLAN** / **Voice VLAN** | The port's untagged VLAN, and the voice VLAN a phone on it would use |
| **VLAN names** | The VLANs the switch named on the port (*20 Staff, 30 Voice*) |
| **Management** | The switch's management address: what to browse to (**Web** beside it opens it in the browser, over https), or ask over SNMP |
| **PoE** | What the switch says about power on the port (*class 4, 25.5 W allocated*) |
| **Model** | The switch's description or platform |
| **Chassis ID** | The switch's own ID, often its MAC |

  Under them, how it was heard (*Heard over LLDP on eth0 (raw socket) after 23 s*). Each line copies from its right-click menu. An attempt that named no port says why in place of the lines: amber for what the wire or switch said (nothing heard, no wired link), red for what kept it from listening or asking, plain grey when you stopped it.
- **Every attempt is logged** as a **Switch port** run in [Results](#16-results), nothing-heard ones too, with the reason. If the cable comes out mid-listen it says the capture broke off, not that the switch is silent. The newest one that named a port is what the status bar shows for the site (hover it for when it was heard, perhaps on an earlier visit; listening again with nothing heard, or no wired link, clears it), and what the [Claude Handoff](#19-claude-handoff)'s inventory records as where the scanner was plugged in, so the map can draw it.
- **How it listens.** On **Windows** through **Npcap**, the capture driver Wireshark uses, if it's installed (is-alive loads it from Windows' own `System32\Npcap` folder when you press Listen, and doesn't need it otherwise). The capture isn't promiscuous: the adapter still ignores frames meant for other computers. The one change is that while the capture is open, Npcap lets all *multicast* frames through to it (its *all multicast* receive filter), because an adapter otherwise drops multicast to addresses nothing on the computer asked for, and the switch's announcement goes to one of those. That lasts only for the listen: when it ends (at the first announcement, after 65 seconds, or on Stop) is-alive sets the filter back before closing the capture, and Npcap drops it with the capture anyway; nothing about the adapter is saved. If Npcap was installed to let only administrators capture, it says so: run is-alive as administrator, or reinstall Npcap without that option. On **Linux** with a raw socket when is-alive has the *CAP_NET_RAW* capability (or runs with sudo); otherwise, if **lldpd** or **systemd-networkd** is already running, it reads what they heard (`lldpcli`, `networkctl lldp`). When none of these can, it says what would make it work: run is-alive with sudo, or give it the capability. It never suggests installing or starting lldpd, which would announce this computer to every switch it's plugged into.
- **Nothing heard** after 65 seconds means the switch doesn't announce: unmanaged switches never do, and a managed one can have LLDP and CDP turned off. That isn't a fault.
- **Ask the switch over SNMP.** After an attempt that didn't name the port, type the address of a switch you know (the management address heard earlier at this site is filled in for you) and press **▶ Ask** or Enter: it asks that switch (UDP 161, with the community from the [SNMP section](#reading-a-device-over-snmp)) which of its ports has this computer's wired MAC in its forwarding table (BRIDGE-MIB, then Q-BRIDGE). It asks for that one MAC, never for the whole table. If the answer is the switch's uplink to another switch, ask that one next. Logged as a Switch port run too.

### Full scan

**Full scan** (top of the nav) runs these checks at once and opens the **Results** tab to show them:

| Check | What it does |
|---|---|
| Host info | Records this machine's name, LAN, MAC, gateway, **DHCP** server, its **Lease** (when it was obtained or last renewed, and when it expires, in this computer's local time), **DNS** servers, DNS **Suffix** and WAN, and the is-alive version. DHCP says *none (static address)* for an address set by hand and *unknown* where the system doesn't say (on Linux it's read from NetworkManager, else systemd-networkd's lease); the lease times say *unknown* where the system doesn't keep them, as with systemd-networkd, whose lease file has only the lease's length. These are recorded, not judged: a DHCP server other than the gateway is normal where a domain controller hands out addresses, and one look can't tell whether a second, rogue DHCP server is answering too |
| Ping | 4 pings to the gateway (or to `1.1.1.1` if there's no gateway) |
| Port Check | The gateway's common ports (the **Common** preset). Not when **Mgmt ports** in Subnet Sweep's **Options** is **Off**: nothing is sent to them, and Results lists a Port Check run that says *Skipped: Mgmt ports is Off* |
| Traceroute | The route to `1.1.1.1`, to show the way out to the internet |
| DNS Lookup | `cloudflare.com` through this computer's own DNS settings |
| Subnet Sweep | Every address on this computer's subnet, then the management ports of likely gear (**Mgmt ports** in Subnet Sweep's **Options**: **Smart** unless you change it), then the web page of each device with a web port open, for what it calls itself (over HTTPS, the certificate that page's own handshake shows is read too; where no page was read over HTTPS but 443, 8443 or 4433 is open, one handshake reads it and closes, nothing sent after it) |
| Network checks | **Default gateways**: every adapter that's up with a default gateway, read from the system (nothing sent). Two that lead to different gateways are two ways out: a warning such as *Wi-Fi uses 198.51.100.1, not the wired 192.0.2.1: Wi-Fi traffic may bypass the firewall*. One adapter, or both on one gateway, is fine; a VPN's own route doesn't count. **VPN**: whether a VPN is connected and whether the internet goes through it, read from the system (nothing sent). A VPN is known by its adapter: its name or driver (WireGuard, OpenVPN, AnyConnect, GlobalProtect, FortiClient, NetExtender, Zscaler, Tailscale and others, or Windows' own VPN connections) or, on Linux, a tunnel device; one that's up with an IPv4 address counts. *No VPN is connected* (OK) names the adapter the internet goes out through. *Split tunnel* (OK): the VPN is up but the internet goes out locally; it lists the networks routed through the VPN (*Through wg0: 10.20.0.0/16, 172.16.5.0/24*, the first 8 and how many more), which tells you which of the far side's networks this computer can reach. A Linux VPN that keeps its routes in a table of its own (WireGuard's `wg-quick`, Tailscale) lists none, and that doesn't mean it carries none. *Full tunnel* (a warning): the internet goes out through the VPN, so HTTPS inspection, Path MTU and a Speed Test from here measure the VPN and its far end, not this site's internet: disconnect it and run Full scan again. **Captive portal**: one plain-HTTP request to `cp.cloudflare.com/generate_204`, which answers an empty *204 No Content*. Anything else (a redirect, a sign-in or terms page, a filter's block page) is a failure naming where it was sent and the page's title: sign in through a browser and run Full scan again. **HTTPS inspection**: whether a firewall or security software decrypts HTTPS and re-signs it, from the certificates three well-known sites present here (a known inspection product as their issuer, or one issuer on unrelated sites). A warning when it does; a failure when this computer doesn't trust the issuer, since browsers then show certificate errors. Behind a captive portal every site shows the portal's own certificate, so instead of calling that inspection (and telling you to install a certificate) it says the portal is answering and leaves HTTPS unjudged. **Clock**: how far this computer's clock is off, from a time server (or, where that's blocked, an HTTPS site's date): within 30 seconds is fine, past 5 minutes Active Directory sign-in fails. Only an answer to this request from a server that says it's synchronized counts, and it reads right past 2036. It also says where this computer syncs from (*It syncs to DC01.corp.example.com.*). A computer on its own clock (Windows' *Local CMOS Clock*, or a system that says it isn't synchronized) is a warning even while it's right: nothing corrects its drift. **Domain controllers' time** (only where there's an Active Directory domain to look up): a tech's laptop is usually not joined, so its own Clock row can be fine while a domain controller is minutes off and every member that syncs to it fails Kerberos sign-in. The domain Windows was logged on to and the adapter's DNS suffix are looked up in this computer's DNS servers, as a domain member finds its DCs: `_ldap._tcp.dc._msdcs.<domain>`, and `_ldap._tcp.pdc._msdcs.<domain>` for the PDC emulator, the DC the whole domain takes its time from. The PDC emulator and up to 7 more DCs (it says how many were listed) each get one NTP request on UDP 123, sent twice if unanswered. Each DC's line names its address, how far off it is against the real time (this computer's own offset taken out; with no internet, against this computer's clock, unjudged) and where it says it syncs from: another DC by name, an address, or a reference clock. Within 30 seconds is fine, past it a warning, past 5 minutes a failure. A DC on its own clock (*Local CMOS Clock*, usual after moving the PDC emulator role or virtualizing a DC) is a warning even while it's right; on the PDC emulator the line adds that the whole domain takes its time from it. Also warnings: a DC that doesn't answer on UDP 123 (nothing here can sync from it), one that says it isn't synchronized or refuses, one whose name has no IPv4 address, and DCs that disagree with each other by more than 30 seconds (a failure past 5 minutes: sign-in fails against the other DCs). Where a DC syncs from a private address that isn't a DC (a firewall or appliance; *the gateway* when it's that), that server is asked too and judged the same way. No domain, no row; a DNS suffix with no DCs listed shows none either, but a computer logged on to a domain whose DCs this network's DNS doesn't list gets an *unknown* row saying so. When anything is off, the row ends with where to look: `w32tm /query /status` on a DC, and `w32tm /config /syncfromflags:domhier /update` for the DCs that aren't the PDC emulator. **Split DNS** (only where the site's domain is on the internet): whether this network's own DNS answers the site's public names differently from the internet, and whether that breaks something. The zone is the public one holding the domain Windows was logged on to or the adapter's DNS suffix (`example.com` for `ad.example.com`; an internal-only domain such as `corp.local` gets no row). The zone itself, `www`, `mail`, `autodiscover` and its MX hosts inside the zone are asked of this network's DNS server (the adapter's own, not a local stub) and of a public resolver (1.1.1.1, else 8.8.8.8, else 9.9.9.9). The row first says whether this network's DNS holds its own copy of the zone (*split DNS*) or forwards it to the internet. Then, as warnings: a name the internet has that this network's DNS says doesn't exist (the classic when the Active Directory domain is named after the public one: the website or `autodiscover` work on a phone but not at a desk; add the name to the internal zone); the bare domain answering inside with the domain controllers' addresses, so a browser opening it reaches a DC; and a different public address in this network's own copy of the zone (an old record, after a server moved). Shown but not judged: a private address inside and a public one outside (split DNS on purpose), names that exist only inside, and differences through a DNS server that only forwards (a CDN or a cache). Names that agree are listed together. It can't see split DNS when there's no outside view: no public resolver answering (DNS goes out only through this network's servers), this computer set to a public resolver directly, or a network that redirects outbound DNS to its own server, which it spots because a public resolver never answers from a zone of its own; each gets an *unknown* row saying which. IPv4 addresses only. For any other name, use DNS Lookup's **Compare all**. **Path MTU**: pings to `1.1.1.1` with *Don't Fragment* set, after a small one gets through (if even that doesn't, it says the MTU couldn't be measured). It tries a whole 1500-byte packet first; if that doesn't pass, a binary search between 1400 and 1500 bytes finds the exact largest packet that does (*1492 bytes is the largest packet that passes (1493 doesn't)*), in at most nine sizes. Under 1400 it says nothing from 1400 bytes up passed. 1.1.1.1 limits how often it answers, so each size is tried three times before it counts as lost, and one lost reply can't send the search the wrong way: the size just above the largest that passed, if it stayed silent, gets one more look before it's called a black hole. Where big packets vanish it takes up to about 30 seconds. The advice names the MTU to set and the TCP MSS that goes with it (40 bytes less). *Path MTU found* (OK): a router answered *fragmentation needed* above the largest size that passed, so connections adjust on their own (1492 is usual on PPPoE). *Silence above N bytes* (a warning): bigger packets vanish with no answer, an MTU black hole where pages half-load and VPNs and file copies stall; lower the MTU or clamp TCP MSS on the router, or let *fragmentation needed* through. When the way to 1.1.1.1 is a VPN adapter it says so, since a tunnel lowers the MTU. For a host across a VPN or a site-to-site tunnel, use Ping's [MTU mode](#path-mtu-to-a-host-mtu). **Wi-Fi** (only when the way out is Wi-Fi; behind a full-tunnel VPN the way out is the tunnel, so there's no Wi-Fi row: disconnect the VPN to see it): one snapshot of the network name (SSID), the access point's address (BSSID), band, channel and its width (*80 MHz wide*; on Windows the width the access point says it runs at), signal in dBm (from −67 up is good, to −75 fair, marginal for calls, below that weak) and the link rates this computer sends and receives at (*link Tx 780 / Rx 866.7 Mbps*). It's one moment, so it can't show roaming or a signal that comes and goes. **Nearby Wi-Fi** (with the Wi-Fi row): the access points this computer has heard, from the list the system already keeps (Windows' own list, or NetworkManager's on Linux), with each one's name, BSSID, channel and signal. Those on this connection's channel come first: they're its co-channel interference, sharing its airtime (on 2.4 GHz, channels under 5 apart overlap too and are listed next). It's reported, not judged, and says how long ago the newest entry was heard where Windows says (NetworkManager doesn't). Full scan never scans for networks itself: that makes the Wi-Fi radio hop channels, which would upset the pings and the trace running at the same time. To get a fresh list, open the Network checks run in **Results** and click **Scan Wi-Fi** under its buttons (faint while any test is running): the adapter scans for a few seconds (the connection can pause), and the list is logged as a **Wi-Fi scan** run, one row per access point (SSID, BSSID, band, channel, signal, and *yes* under *connected* for the one you're on). On Windows 11 24H2 and later Windows only gives the network name, access point and the nearby list to apps allowed location: if *Let desktop apps access your location* (Settings › Privacy & security › Location) is off, the checks say so and show what Windows still gave |
| Domain join | How this computer is joined (Active Directory, Entra ID, hybrid or a workgroup) and to which domain, from `dsregcmd /status` or `realm list`: see [Domain join](#15-domain-join) |

In under a minute you know whether a problem is this computer, the local network, the router or the internet beyond it. Full scan is greyed out while another test is running (an inspector's SNMP read too); stop it or wait. The Speed Test isn't part of it: run that from its own tab.

When every check is done and the sweep found something, the **Map** tab glows brightly for a few seconds, a halo spreading past its row so it catches the eye from anywhere in the window (its sweep is on the map now), then keeps a small ring until you open it. If the window is in the background, the glow waits until you come back to it. While **Animate** (Settings) holds things still, it lights up briefly instead of pulsing.

### Site report

**Site report** (in the nav, under **VISIT**, or the site menu's **Site report…**) puts the visit on one web page: for the client, the ticket or the next technician. It's made from what the other tabs already hold, so a Full scan, a backup opened in Config Export and a few notes are enough for a complete document. It opens in any browser, and the browser's **Print → Save as PDF** makes the PDF.

| Field or row | What it's for |
|---|---|
| **Title** | The page's heading and file name (`<title>-report-<date>.html`). The open site's name, else the map's title |
| **Map** | The map showing on the Map tab (the live map or a saved one), as it's laid out there, on white. The findings aren't drawn under it: they have their own section. Under the title, **Map used** names the map file it came from (a saved map, or the `/mapnetwork` map the live map was built from), when that file was last saved and a short code made from its contents (`#1f2e3d4c`): two reports with different codes used different versions of the map |
| **Findings** | The map's findings, worst first, each with the devices it names |
| **Changes since** | What changed since the saved map you're comparing with (**More › Compare** on the Map tab): new, changed and gone devices, and what changed on each. Greyed out while nothing is compared |
| **Infrastructure** | Every gateway, switch, access point, server and printer: role, IP, MAC, vendor, what it plugs into (and the port), open ports, flags and the note on its card. A role or an uplink that is-alive worked out, not read from a backup or a config, is marked *inferred*; point at the word for what it was worked out from |
| **Clients** | Every client the map knows, **whatever Clients shows on the map**, with what it's connected to |
| **Tech notes** | The Notes tab, photos included. Notes are redacted only where you marked a value in Notes (and the loaded configs' secrets): they aren't scanned for anything else. If the notes, or the card notes of the rows ticked (**Infrastructure**, **Clients**), still hold full MAC addresses, `DOMAIN\user` logons or share paths, or pasted scan output (XML), a ⚠ line above **Save report…** says how many of each, so you can mark them or untick the row; unticking clears it |
| **Results log** | Every run in Results. Off by default: like the Claude Handoff's, it can hold other clients' hosts, so the row lists its targets for you to check |

At the top of the page, tiles count the devices, the findings by severity and the changes. The last tile says where the data came from: **Scanned from** with the LAN, gateway and WAN of the sweep on the live map when it has one (where this computer was when the sweep ran), else **This report was made on** with this computer's own, which says nothing about the site when you save the report back at the office. A section with nothing in it is left out, and so is a column no device has a value for (no MAC column for a map Claude drew, no Site column for one site). A plan, a training map or an example says so under the title, as it does on the Map tab.

**What's safe about the page.** Everything in it is escaped, the map is a picture, and the page loads and runs nothing: no scripts, no fonts, nothing from the internet, so opening it tells no one it was opened. The footer says exactly what was cleaned: the config files' secrets, and in the notes only the values you marked (it names how many), nothing else. Check the notes and photos yourself before you send it.

### Dropping files

Drag a UniFi backup, SonicWall export or report, Meraki export, `/mapnetwork` map or saved map onto the window from any tab, or a photo or notes onto Notes. The window darkens and says what it takes and where the files will go on this tab:

| Dropped on | What happens |
|---|---|
| **Map** | [Config Export](#10-config-export) reads the files and you stay on the Map, which redraws with them; a saved map opens as a saved map. A file being read shows as *Reading …* under the Map's toolbar, and one that can't be read says why in a message at the bottom of the window. A Meraki config is read too, but the Map doesn't draw it: a message says so |
| **Notes** | A photo (PNG, JPEG, WebP) or notes (`.md`, `.txt`) go into [Notes](#12-notes), as **File ▾ › Open…** takes them. Anything else goes to Config Export; if nothing went into Notes, Config Export comes on screen to show it |
| **Config Export** | It reads them, as **Open files…** does |
| **Any other tab** | Config Export comes on screen and reads them |

Files dropped while Config Export is still reading others wait their turn and are read right after; nothing dropped is lost. A saved map, wherever it's dropped, opens on the Map.

---

## 4. Ping

**What it's for:** checking a device answers, how fast, and whether any replies go missing. It's the first test for "the internet is slow" or "the printer is offline".

### Controls

| Control | What it does |
|---|---|
| **Host** | A name (`printer01`, `google.com`) or address (`192.168.1.1`, `2606:4700::1111`). A MAC address, or a name the last sweep or the Map saw with a MAC, makes it a **Wake** instead (below) |
| **▶ Start / ■ Stop** | Start the run (or press Enter); stop it (or press Esc) |
| **▶ Wake / ▶ Wake & wait** | (In Start's place when **Host** is a MAC) Send Wake-on-LAN; with an address known, then wait for the device to come up. A line beside it, in the **ICMP / TCP** switch's place, says what it will do |
| **ICMP / TCP / MTU / Wake** | **ICMP** is the classic ping. **TCP** times a connection to a port instead, for devices and firewalls that ignore ICMP. **MTU** finds the largest packet that reaches the host whole ([below](#path-mtu-to-a-host-mtu)). **Wake** sends Wake-on-LAN ([below](#waking-a-device-wake-on-lan)). On a narrow window the switch (and **Port** after it) moves to a second row, under **Host** |
| **Port** | (TCP only) The port to connect to; 443 by default |
| **Count** | (Under **Options**) How many pings; **0** keeps going until you stop it |
| **Interval** | Time between pings (100 ms to 60 s; default 1000 ms) |
| **Timeout** | How long to wait for each reply before calling it lost (default 1000 ms) |
| **Size** | (ICMP only) The size of each ping's data, in bytes (default 32) |
| **Prefer IPv6** | When a name has both an IPv4 and an IPv6 address, use the IPv6 one |

### Reading the result

- **The status row** shows the address being pinged, then, from the first ping sent, **Sent** and **Received**, **Loss** (green at 0%, amber for some loss, red for 100%) and **Min / Avg / Max** round-trip time.
- **The graph** draws each reply as a point on a green line; a red tick is a reply that never came back. The scale in the top left corner is the highest reply time on screen.
- **Each line** is one ping: `#3  reply from 1.1.1.1: bytes=32 time=12.6 ms ttl=57`. (From a real network, `1.1.1.1` replies with a TTL around 50 to 60.) Lost ones say *request timed out*, or why: *TTL expired in transit*, *destination unreachable*. A router's *redirect* along the way isn't counted against the ping: the reply after it is.
- **A ping this computer can't send** (no ping program, a firewall on this computer refusing it) stops the run before anything has answered, in red under the run bar: *Stopped: … That's this computer, not the network*. It isn't counted as loss. After a reply, the same error is a lost ping like any other (the link went away mid-run).

### Waking a device (Wake-on-LAN)

Pick **Wake** beside **ICMP** and **TCP**, type the device's MAC in **Host** (`00:11:32:ab:cd:ef`, or with dashes) and press **▶ Wake**: it sends a Wake-on-LAN packet that turns on a computer that's asleep or shut down, if its network card is set up for it. Typing a MAC picks **Wake** by itself (and goes back to ICMP or TCP when the box no longer holds a MAC). With **Wake** picked, a name the last sweep or the Map saw with a MAC (`FRONTDESK-PC`, `frontdesk-pc.local`) wakes that device too; with **ICMP** or **TCP** a name is always pinged. With nothing to wake in the box, **▶ Wake** is greyed out and says what to type. Beside the switch a line says what it will do, cut short with … on a narrow window (the button's tooltip has it whole).

With an address known the button reads **Wake & wait**: after the packet it pings that address every 5 seconds for up to 3 minutes and ends with *is up after N s* or *No answer*. The address is the one typed after the MAC (`00:11:32:ab:cd:ef 192.168.1.50`), else where the last sweep or the Map saw that MAC. With none it only sends the packet; ping it yourself a minute later. Those pings are fixed, so **Wake** has no **Options**. If this computer can't send them, the wait stops at once and says so, as a ping does.

Where the packet goes:

| The device's address | Sent to |
|---|---|
| On this computer's network | That network's broadcast (`192.168.1.255`) and 255.255.255.255: reaches it whenever Wake-on-LAN is on |
| Inside a range the last sweep covered as a whole, a /22 to /30 (`10.20.0.0/24`), even if the device was asleep then | 255.255.255.255, the address itself, and that range's broadcast (`10.20.0.255`) as a **directed broadcast**. It only helps if the range is the device's real subnet and its router forwards directed broadcasts, which most don't by default: the message says so. A wider range gets none, as its broadcast would be a guess |
| Elsewhere, or unknown | 255.255.255.255 and the address itself: it only arrives if the router passes it on |

Wake-on-LAN is only ever sent from **Wake** here, a Sweep row, the Sweep inspector or a Map card; Full scan never sends it. If it doesn't wake, see [Troubleshooting → Wake-on-LAN doesn't wake it](#wake-on-lan-doesnt-wake-it).

### Path MTU to a host (MTU)

Pick **MTU** and type a host: it finds the largest packet that reaches that host whole. It's the same measurement as Full scan's **Path MTU** check, but Full scan only measures the way to the internet (`1.1.1.1`). Use this for a host across a VPN or a site-to-site tunnel. That's where the classic fault lives: ping works, but Remote Desktop freezes, file copies stall and Outlook hangs. The tunnel's own headers make full-size packets too big for the path, and somewhere along the way they're dropped without a word.

How it measures: pings with *Don't Fragment* set, so no router may split them. First a small one (84 bytes) to check the host answers at all, then a whole 1500-byte packet, then 1280, then a binary search between them for the exact largest size. 1280 is the smallest a link may be and still carry IPv6, and every common VPN sits above it. Each size gets three tries before it counts as lost. IPv4 only: a name with only an IPv6 address says so. There are no **Options**: the sizes and tries are fixed.

| What you see | What it means |
|---|---|
| The first line, *Route to 10.20.0.5: wg0 (a VPN), link MTU 1420* | The adapter this computer sends through, whether it's a VPN's, and that adapter's own MTU |
| A line per ping, *1420 B  reply from 10.20.0.5*, *1500 B  fragmentation needed, from 192.0.2.1 (MTU 1492)*, *1381 B  no answer* | Each try: its whole packet size and what came back. *too big for this computer to send (MTU 1420)* is this computer's own adapter refusing it: normal through a VPN, whose adapter is smaller than 1500 |
| The status row, *Largest packet through: 1380 B* | The answer, green when the path is healthy, amber for a black hole |
| *Path MTU found* (OK) | Something said *fragmentation needed* (a router, or this computer's own VPN adapter) at the size that failed, so connections size their packets to fit on their own |
| *Silence above N bytes* (a warning) | An MTU black hole: bigger packets vanish with no answer. Through a VPN it usually reads *too big for this computer to send (MTU 1420)* at the top, then silence below that: the VPN adapter's MTU is set higher than the tunnel can carry. Set the VPN's MTU (or the tunnel's TCP MSS clamp on the firewall) to what it names: the MTU N and MSS N − 40 |
| *didn't answer even a small ping* | The host drops ping, or isn't reachable: nothing could be measured. Try another host on the far side, such as its gateway |

Each run is logged in [Results](#16-results) as a **Path MTU** run, not a Ping run (its lost replies are the measurement, not packet loss): the lines and the verdict, with a one-row table (**target**, **status**, **largest**, **detail**). [Compare](#16-results) between two runs shows whether the largest size or the verdict changed, for checking a fix.

**Example: Remote Desktop over the VPN freezes.** Connect the VPN, pick **MTU** and type the address of a server on the far side (`10.20.0.5`). If it ends with *Silence above 1380 bytes … lower the MTU to 1380 (TCP MSS 1340)*, set the VPN client's or tunnel's MTU to 1380, or clamp TCP MSS to 1340 on the firewall, then run it again: it should end with *Path MTU found*. Full scan's **VPN** check tells you first whether the VPN is a split or full tunnel, and which networks it carries.

### Example: is the internet connection healthy?

1. Type `1.1.1.1` in **Host** (Cloudflare's public DNS: always on, close to everyone).
2. Open **Options**, set **Count** to `20` and press **Enter**.
3. A healthy wired broadband line looks like this:

   ```
   Sent 20  Received 20  Loss 0%  |  Min 11.8 ms  Avg 12.6 ms  Max 15.1 ms
   ```

How to read it:

| What you see | What it usually means |
|---|---|
| Gateway under 2 ms, `1.1.1.1` 5–40 ms, no loss | Healthy |
| Gateway fine, `1.1.1.1` high or lossy | The problem is the internet line or the provider, not the site |
| Gateway itself slow or lossy | The local network: a bad cable, an overloaded switch, or weak Wi-Fi |
| A flat line with occasional tall spikes | Something fills the line now and then (backups, updates): see [Speed Test → bufferbloat](#bufferbloat-grades) |
| Every reply lost, but the site works in a browser | ICMP is blocked on the way: switch to **TCP** port 443 |
| Max much higher than Avg over Wi-Fi | Normal for Wi-Fi up to a point; for calls, check jitter in the Speed Test |

**Ping the gateway too.** Run the same test against the address after **Gateway** in the status bar. Comparing the two tells you which side of the router a problem is on.

### Common problems

- **"Couldn't resolve …"**: the name doesn't exist, or DNS isn't working. Try the address instead, and check the name in [DNS Lookup](#8-dns-lookup).
- **All replies lost to one device, others fine**: many devices (Windows PCs by default, some cameras) don't answer ping. Try **TCP** with a port it serves (3389 for a Windows PC with Remote Desktop, 80 or 443 for a web interface).
- **It stops at once with *That's this computer, not the network***: the ping never left this computer. On Linux, see [Troubleshooting → Ping doesn't work on Linux](#ping-doesnt-work-on-linux); on Windows, check a firewall or security product on this computer isn't blocking is-alive.

**CSV columns** (when exported from Results): target, mode, port, seq, from, status, rtt_ms, ttl, bytes. A **Path MTU** run's: target, status, largest, detail.

---

## 5. Port Check

**What it's for:** finding which services a device offers: is the web interface on, is Remote Desktop open, is the mail server listening, does the VPN endpoint answer. It checks TCP ports, and UDP ports you mark with `U:`.

### Controls

| Control | What it does |
|---|---|
| **Host** | The device's name or address |
| **Ports** | A list and/or ranges: `22,80,443,8000-8100`. `U:` before a port or range makes it UDP: `443,U:500,U:4500` checks TCP 443 and UDP 500 and 4500 (see *VPN endpoints (UDP)* below). On the **Host** row after **▶ Start** when the window has room (1100 points wide and up), on a row of its own under **Host** when it hasn't. Enter here starts the run too |
| **Presets ▾** | Ready-made lists (below); hover one to see its ports |
| **Timeout** | (Under **Options**, like the rest of this table) How long to wait for each port (default 1500 ms) |
| **Speed** | How fast to probe: **Gentle**, **Normal** (default), **Fast**, **Unthrottled**. The two numbers beside it are the rate (probes per second, 0 = no limit) and how many run at once; change them by hand for *Custom* |
| **Show closed/filtered** | List every port, not just the open ones. When nothing is open, the empty table has a **Show closed/filtered** button that turns it on |
| **Prefer IPv6** | Use the device's IPv6 address when it has both |
| **Certificates** | Read the TLS certificate on each open port that speaks TLS (on by default; see *Certificates* below). Folded, its chip reads *certificates* or *no certificates* |

**Presets:**

| Preset | Ports |
|---|---|
| Common (default) | 21–23, 25, 53, 80, 110, 135, 139, 143, 389, 443, 445, 465, 587, 636, 993, 995, 1433, 1723, 3306, 3389, 5432, 5900, 5985, 8080, 8443 |
| Windows / AD | 53, 88, 135, 139, 389, 445, 464, 636, 3268, 3269, 3389, 5985, 5986, 9389 |
| Web | 80, 443, 8000, 8008, 8080, 8443, 8888 |
| Firewall / VPN | 22, 443, 1723, 4433, 8443, 10443, and UDP 500, 4500, 1194, 51820 |
| Mail | 25, 110, 143, 465, 587, 993, 995 |
| Well-known 1-1024 | 1–1024 |

**Speed presets:**

| Preset | Rate | At once | 1–1024 ports takes |
|---|---|---|---|
| Gentle | 10 a second | 4 | about 1 min 43 s |
| Normal | 50 a second | 16 | about 21 s |
| Fast | 500 a second | 64 | about 2 s |
| Unthrottled | no limit | 256 | a moment |

Gentle is least likely to set off intrusion detection; Fast and Unthrottled will almost certainly be noticed. No speed makes a scan invisible.

### Reading the result

- **open** (green): something accepted the connection; the **Service** column names what usually runs there, and **Time** is how long the connection took.
- **closed** (red, with *Show closed/filtered*): the device answered "nothing here". The device is up; that service isn't.
- **filtered** (amber): no answer at all before the timeout, usually a firewall dropping it. On Windows a port that times out gets a second try, so one lost packet doesn't read as filtered.
- **error**: the check itself failed (no route, out of resources); the reason shows in red under the status row.

A UDP port shows as `500/udp` and reads differently, because UDP has no handshake of its own:

- **open** (green): the service answered; **Details** says what it said.
- **closed** (red): the host sent back *port unreachable*: nothing listens there.
- **no answer** (amber): silence. It may be open and ignoring a stranger, or filtered: UDP can't tell them apart. **Details** says what silence means for that service.

The VPN ports (500, 4500, 1194, 51820 over UDP) are always listed, closed or not, since their silence is the answer you came for.

The status row counts **open** ports and how many were checked; a progress bar shows rate and time left while it runs. A check started from elsewhere (Full scan, a Sweep or Map card, Results' **Run again**) checks the **Common** ports and leaves the **Ports** box as you typed it: the status row then ends with *· Common ports* (hover it for the list). In the table, text reads from the left and the numbers (**Port**, **Time**) line up on the right.

### Certificates

With **Certificates** ticked, each open port that speaks TLS gets a **Certificate** column: who the certificate is for, who issued it, how long it has left, and whether this computer trusts it. These ports are read: HTTPS (443, 8443, 9443), SSL-VPN portals (4433, 4443, 10443), LDAPS (636, 3269), mail over TLS (465, 993, 995), DNS over TLS (853), WinRM over HTTPS (5986), and the web admin of a Synology (5001) or Proxmox (8006). An open port that isn't a known service is tried as well and shows a certificate only if it answers in TLS. When the run has UDP ports the column is headed **Details** and holds the UDP answers too; certificates are read over TCP only. Known plain-text services (SSH, HTTP, SMB, RDP) aren't tried, and nor is SMTP on 25 or 587, which only starts TLS after a command (the **Domain Health** tab's SMTP check covers that).

| The cell reads | Meaning |
|---|---|
| 🔒 **64 days left** · *name* · *issuer* (green) | Trusted by this computer for the name you typed, and not near its end |
| ⚠ **Expires in 12 days** (amber) | Under 30 days left. A certificate that renews itself (Let's Encrypt and the like) does so with about 30 days to go, so this one has stopped renewing |
| ⚠ **Self-signed: not trusted** (amber) | Issued by itself, as on most switches, APs, printers and firewalls out of the box. Normal on a LAN device; wrong on anything the public reaches |
| ⚠ **Not trusted: an issuer this computer doesn't know…** (amber) | A private CA (an internal one, or a firewall inspecting TLS), or the server doesn't send its intermediate certificate |
| ⚠ **Not valid for** *name* (amber) | The certificate is for another name. Scanning by IP usually shows this: type the name users type (`vpn.example.com`) to check that |
| ✖ **Expired** *N days* **ago**, **Not valid yet**, **Revoked** (red) | Browsers and VPN clients refuse it. **Expired: a certificate in the chain** means the server's own is in date but one above it (an intermediate) isn't: the server needs to send the current one |
| **No TLS reply** (grey) | An HTTPS-type port that didn't complete a TLS handshake; hover for why. A server that only offers TLS 1.0 or 1.1 ends up here |

**Click a certificate** for its details: the full status, the names it's valid for, the issuer, the dates, the TLS version and cipher, and the chain the server sent (server first). **Copy** copies them. Trust is checked against this computer's own certificate store, as its browser would, so a CA your company pushes by Group Policy counts as trusted here too. Only the handshake is made: nothing else is sent, and nothing is stored.

**Example: is the SSL-VPN's certificate about to lapse?** Type `vpn.example.com:4433` in **Host** (the port replaces the list) and press **Enter**. The row for 4433 shows the days left, and **Not valid for** if the name doesn't match the certificate.

### VPN endpoints (UDP)

Most VPNs run over UDP, where an empty packet gets no answer from anything. So on the VPN ports Port Check sends the opening packet of that VPN's own handshake, reads the reply, and stops: it never finishes a negotiation, logs in, or sends a key.

| Port | What's sent | What an answer tells you |
|---|---|---|
| UDP 500 (IKE) | An IKEv2 *IKE_SA_INIT* offering AES-CBC, SHA-2 or SHA-1, and DH groups 14, 19 and 2 | **IKEv2 VPN answers**, with the cipher it accepted, or the DH group it wants instead (*it wants DH group 19 (256-bit ECP)*), or *none of the probe's common ciphers suit it*, or that it asked for a cookie first (DoS protection). **only IKEv1** means it refused IKEv2: legacy, and aggressive mode with a pre-shared key can be cracked offline. The probe is never IKEv1 and never aggressive mode |
| UDP 4500 (IKE NAT-T) | The same, with the four zero bytes NAT traversal puts in front | As for 500. Many VPNs only answer here once a negotiation on 500 has found NAT, so silence on 4500 with 500 answering is normal |
| UDP 1194 (OpenVPN) | OpenVPN's opening *hard reset* | **OpenVPN answers, to anyone**: it runs without tls-auth or tls-crypt, so its TLS handshake is open to every scan. With either, it ignores anything unsigned: silence can be a working server |
| UDP 51820 (WireGuard) | One byte | Nothing, ever: WireGuard answers only a valid key, by design, so whether it's up can't be told from outside. Only *closed* (nothing listens) is a finding |

Any other UDP port gets an empty packet: **open** if anything answers, **closed** on *port unreachable*, **no answer** otherwise. Each UDP port is tried twice before it reads **no answer**, so a run with UDP ports takes up to twice the **Timeout** for each silent one.

The firewall at the other end logs the IKE probe as a negotiation that never finished, and an OpenVPN server logs a handshake that timed out. Neither is an attack, but tell the site first, as for any scan.

**Example: does the site-to-site VPN's far end answer?** Type the far firewall's public address in **Host**, pick **Firewall / VPN** from **Presets ▾**, and press **Enter**. `500/udp open` with *IKEv2 VPN answers* means the far end is up and reachable on IKE; if the tunnel still won't come up, the Details' DH group or *NO_PROPOSAL_CHOSEN* points at mismatched settings rather than the path. `500/udp no answer` with 443 open means the firewall is there but drops IKE from you (or only allows it from the other site's address).

### Example: what does the router offer?

1. Type the gateway's address (from the status bar), say `192.168.1.1`, in **Host**.
2. Leave **Ports** on the **Common** preset and press **Enter**.
3. A typical small-office firewall:

   ```
   Port scan of 192.168.1.1 (192.168.1.1)
      53  open      dns
      80  open      http
     443  open      https
   ```

How to read it: DNS (53) means the router answers name lookups for the office; 80 and 443 are its web interface. That's normal from inside. Things worth a note in your report:

| Open port | Why it matters |
|---|---|
| 23 (telnet) | Management with no encryption: passwords cross the network in clear text |
| 80 with no 443 | The web interface has no HTTPS |
| 3389 (rdp), 445 (smb) on a router | Unusual: is a port forwarded, or is this really a server? |
| 4433, 8443, 10443 | Often an SSL-VPN or a firewall's management page: should it be reachable from where you are? |

A device you expect to see with nothing open and every port *filtered* (tick **Show closed/filtered** under **Options**) is either down or behind a firewall that drops everything.

**CSV columns:** host, ip, port, state, service, rtt_ms, error, tls_status, tls_issued_to, tls_issued_by, tls_expires, detail (closed and filtered ports included; the tls_ columns are empty where no certificate was read). A UDP port reads `500/udp`, and its **detail** is the Details text. Runs saved by an older version read back with an empty detail. The text report and **Copy** add each certificate's details under its port.

---

## 6. Traceroute

**What it's for:** seeing every router between you and a destination, and where along the way delays or losses start.

### Controls

| Control | What it does |
|---|---|
| **Host** | Where to trace to |
| **Max hops** | Give up after this many routers (1–64, default 30) |
| **Timeout** | How long to wait for each probe (default 1000 ms) |
| **Resolve names** | Look up each router's name (on by default; off is quicker) |
| **Prefer IPv6** | Trace over IPv6 when the destination has both |

Three probes go to each hop. The table shows **Hop**, **RTT 1–3** (the three round-trip times), **Address** and **Name**; its header stays in place while a long trace scrolls under it. The status row says **Tracing** *address*, then **✔ destination reached** or **destination not reached**. When probes can't be sent at all (no `ping` program, a send this computer's firewall refuses), it stops at that hop and says so, rather than listing 30 hops of *request timed out* that look like the network's fault.

### Example: where is the delay?

Tracing `1.1.1.1` from an office might show:

```
Hop  RTT 1    RTT 2    RTT 3    Address        Name
  1  0.61 ms  0.48 ms  0.52 ms  192.168.1.1    router.lan
  2  8.9 ms   9.4 ms   8.7 ms   100.64.0.1
  3  *        *        *        request timed out
  4  11.2 ms  10.9 ms  11.6 ms  203.0.113.17   core1.example-isp.net
  5  12.1 ms  12.4 ms  11.9 ms  1.1.1.1        one.one.one.one
✔ destination reached
```

How to read it:

- **Hop 1** is the site's own router: it should be well under a few milliseconds on a wire.
- **Hop 2** is usually the provider's first router. A big jump between hop 1 and hop 2 points at the line itself (DSL, cable, wireless, satellite).
- **A row of `*`** is a router that doesn't answer traceroute probes. It's normal if the hops after it answer: only worry when every hop from some point on is `*`.
- **A slow hop followed by fast ones** is not a problem: routers answer traceroute at low priority. Only a rise that carries on to every later hop is real.
- `100.64.x.x` addresses are carrier-grade NAT: the provider shares one public address between many customers, which matters for VPNs and port forwarding.

**CSV columns:** host, ip, hop, address, name, rtt1_ms, rtt2_ms, rtt3_ms, note.

---

## 7. Subnet Sweep

**What it's for:** listing every device that's alive on a network, with its name, MAC address and maker. It also feeds the [Map](#11-map) and the Claude Handoff's sweep inventory.

### Controls

| Control | What it does |
|---|---|
| **Ranges** | What to sweep: one network or several. Filled in with this computer's subnet the first time you open the tab. Each can be a subnet (`192.168.1.0/24`, `192.168.1.0 255.255.255.0` or `192.168.1.*`), a short range (`192.168.1.1-254`), a full range (`10.0.0.10-10.0.1.20`, or `10.0.0.10 to 10.0.1.20`) or one address. Separate them with spaces, commas, semicolons or new lines: `10.10.10.0/24 192.168.100.1-50 172.20.5.12 10.0.0.0/28` sweeps all four. Spaces around `-` and `/` and a dash pasted from a document are fine. Beside **Start** it says how many targets and addresses that is (overlaps are swept once), or what's wrong with an entry. Up to 65,536 addresses in all |
| **Timeout** | How long to wait for each address (default 750 ms) |
| **Speed** | As in [Port Check](#5-port-check) |
| **Resolve names** | Name each device (on by default): from DNS, else the name the device gives itself (below). On this computer's own segment it also sends the DNS-SD browse and SSDP search, which find and describe more devices (below) |
| **Mgmt ports** | After the sweep, check live devices' management ports: **Off**, **Smart** (the default) or **All hosts**; see below |
| **Import scan…** | At the right end of the run bar (under the box on a narrow window): bring in an Advanced IP Scanner scan (its XML export) in place of a sweep: see [Importing an Advanced IP Scanner scan](#importing-an-advanced-ip-scanner-scan). Nothing is sent on the network |
| **Export ▾** | In the status row after a run, beside **Copy** and **Save…**: the table as **CSV…**, **JSON…**, **Markdown…** or **HTML…**, and **Save inventory…**, the live devices as JSON for Claude's `/mapnetwork`, every name as the table shows it. The Claude Handoff's copy follows its **Client names** instead |

### How it finds devices

Every address is pinged. On your own network segment, pinging an address also makes this computer ask "who has this address?" (ARP), and almost every device answers that even when it ignores ping. So the sweep also lists devices that answered ARP but not ping: their **Time** says *no ping*, and the status row counts them as *ARP only*. Only devices the computer has just heard from count, not ones that left minutes ago.

Past a router there's no ARP, so on a remote subnet only devices that answer ping are found. Sweeping several networks at once works the same way: your own segment gets ARP and MACs, the others ping only (with a MAC only from Windows devices, over NetBIOS).

**Name** comes from DNS (the device's PTR record) when there is one. Most small sites have none, so a device DNS can't name is asked for its own: over **NetBIOS** (UDP port 137: Windows, Samba, most NAS boxes and many printers answer with their computer name) and, failing that, over **multicast DNS** (UDP port 5353: Apple devices, printers, cast devices and Linux with Avahi answer with a name ending `.local`). Each is one small question to that device and one answer, from an ordinary port: no admin rights, nothing broadcast. A device that answers neither keeps a blank name. The name is the device's own claim, like its DNS name.

**DNS-SD** (Bonjour): with **Resolve names** on and the sweep covering part of this computer's own network, the sweep also sends one multicast DNS question to the segment, asking which services devices offer, which are printers, and which offer file shares (`_smb._tcp`) or a web page (`_http._tcp`). It's sent from an ordinary port, never port 5353, and devices answer straight back to it. Printers answer with their make and model (`ty=` and `product=` in their DNS-SD record), their print queue (`rp=`, such as `ipp/print`) and the page languages they take (`pdl=`, such as PDF or PCL), which the inspector shows as **Model**, **Queue** and **Languages**, with **Services** listing what the device offers (`_ipp._tcp` printing, `_smb._tcp` file sharing, `_airplay._tcp`, `_googlecast._tcp` and so on). Nothing is sent to a printer's own ports.

**SSDP** (UPnP): at the same moment, the sweep sends one SSDP search to the segment, asking every device to say what it is. It's sent from an ordinary port, never port 1900, and devices answer straight back to it. The inspector shows a device's answer under **UPnP**: **Server** (operating system and often its product, such as a NAS's) and **Types** (*MediaRenderer* for a TV or speaker, *InternetGatewayDevice* for a router with UPnP on). A device also gives the address of its description page: it's kept in the Inventory as text and never opened.

**Found by multicast:** a device that ignores ping and ARP but answers DNS-SD or SSDP (TVs, cast devices and smart speakers often do) is added to the list, as long as it's inside the range you swept and on this computer's own segment. Its **Time** says *no ping*, the status row counts it as *multicast only*, and its inspector says *Host · mDNS only* (or *SSDP only*, or both), with a note. Every device's inspector has **Found by**, every way it answered (*ping*, *ARP*, *mDNS (DNS-SD)*, *SSDP (UPnP)*); the report ends each line with the same, and the Inventory and CSV have it as `found_by`. Multicast doesn't cross a router, so **only devices on this computer's own segment can answer**: a device on a routed network with no model or UPnP answer isn't a sign of anything, and none is ever added from there. The report says how many answered each and how many were found only this way.

**MAC** comes from this computer's ARP table, so devices on your own segment have one. Past a router there's no ARP, but a Windows device still reports its MAC over NetBIOS, so it gets one (and a vendor) too; Samba devices report zeros, which are left out. **Vendor** is the company that registered the first half of the MAC (from a list built into the app, no internet needed). *private/virtual* means a made-up MAC: a phone or laptop using a private Wi-Fi address, or a virtual machine. Some network gear makes a virtual MAC from its own: a SonicWall answers on its LAN with its interface MAC, one bit changed. When the gateway, or a device showing gear of its own (telnet, 541, 4433 or 8291 open, or a web page that names gear), has a MAC like that from a network-gear maker's range, **Vendor** names the maker with *(virtual MAC)* after it (*SonicWall (virtual MAC)*), and the device counts as gear, not a phone. The gateway is never called private; with no maker to name it reads *(virtual MAC)*. **HP** covers HP printers, HP PCs and Poly desk phones alike, so its role comes from its web page, not the vendor.

**Mgmt ports** tries ports 21, 22, 23, 80, 443, 445, 541, 554, 3389, 4433, 5000, 8080, 8291, 8443 and 9100 once the sweep has found what's alive: the management ports of switches, access points and firewalls, FTP (21, which printers and NAS often leave on), plus a few that give a device's role away (9100 printers, 554 cameras, 3389 Windows). Each is a connect only: nothing is sent to the port. Open ones show in an **Open ports** column and help the Map tell infrastructure from clients.

| Mgmt ports | Checks |
|---|---|
| **Off** | Nothing: only what answers ping and ARP |
| **Smart** (default) | The gateway, network gear, NAS, printers and cameras (their admin pages, a telnet left open), and devices from makers it doesn't know (open ports are what tell their role). It skips what's clearly someone's phone or laptop: a private MAC, or a laptop or phone network card's maker such as Intel, Realtek, Apple or Samsung. That includes a gear maker's virtual MAC, so off the gateway one is named only by **All hosts** (or by matching a SonicWall export on the Map). Fewer probes for intrusion detection to notice |
| **All hosts** | Every live device, phones and laptops too |

Every device the sweep found stays in the list and on the Map whether its ports were checked or not; one Smart skipped says *not checked* in **Open ports**, not that nothing is open (while the ports are being tried it says *checking…*). A sweep stopped part way says so in its report and in the Inventory (`complete: false`), and hosts whose ports it hadn't finished say *not checked*. Full scan uses the same choice, for its sweep and for the gateway's ports: set **Off** where you mustn't port-scan, and Full scan checks no ports at all (Results lists its Port Check as *Skipped: Mgmt ports is Off*). The choice lasts until is-alive closes; it starts on **Smart**.

### Importing an Advanced IP Scanner scan

If the site was scanned with Advanced IP Scanner, bring its scan in instead of pasting it into the notes: in Advanced IP Scanner, export the results as XML; in is-alive, **Import scan…** (at the right end of the run bar, or on the empty tab) and pick the file. A file of rows copied out of the XML on their own (no `<rows>` around them) reads too.

The scan then takes the tab's place as the last run, as if it had been swept: the table, the **Map**, **Results** (a *Subnet Sweep* run), the site report and the Claude Handoff's sweep inventory all get its hosts. Only rows Advanced IP Scanner marked **alive** become hosts. The status row names the file (*Imported: scan.xml*) where a sweep names its ranges, and says how many rows were *not alive* (hover the file's name for dead and unknown separately and when the scan ran); the report says the same. **Ranges** in the report and inventory are the addresses the file covered: one per /24 (the lowest to the highest there), and for a scan across more than 32 of them, one span per /16, or one from the lowest address to the highest. **Scanned** is the newest row date. If an address has two rows, the alive one is kept.

| From the export | In is-alive |
|---|---|
| `ip`, `mac` | **Address**, **MAC** (*MAC from: Advanced IP Scanner*) |
| `name`, else `netbiosname` | **Name** (*Name from: Advanced IP Scanner*, or the device over NetBIOS) |
| `manufacturer` | **Vendor**; when it's blank, the app's own list names the maker from the MAC |
| `netbiosname`, `netbiosgroup`, `os_version` | **NetBIOS**, **Workgroup**, **OS** in the inspector |
| `http_title` | **Web page** (only a page title; the HTTPS banner shows as **HTTPS server**) |
| `has_ftp`, `has_http` (with `is_http8080`), `has_https`, `has_rdp` | **Open ports** 21, 80 or 8080, 443, 3389: the only services Advanced IP Scanner checks |
| `https_version`, `ftp_version`, `rdp_version` | **TLS** (the version its HTTPS answered with, such as *TLSv1.2*), **HTTPS server**, **FTP**, **RDP** |
| `share`, `printer` | **Shared**: how many, never their names |
| `date` | **Scanned**, and the inventory's `scanned_at` |
| `user` | Never imported |

An imported host's **Time** says *imported* (is-alive didn't ping it; **Ping** or **Port Check** checks it from here), there's no **TTL** column, and its inspector says *Host · imported*. **Found by** says *Advanced IP Scanner (imported)*, and the CSV and inventory have `found_by` *ais*. On the Map its card says *Alive in an imported Advanced IP Scanner scan* with the scan's date. **Start** sweeps again as usual, replacing the import.

🔑 **Privacy:** who was logged on (Advanced IP Scanner's `user`) is never read, and shares and printers are counted, never named, so none of it reaches the report, the Map or the Claude Handoff. In the Handoff, a PC's NetBIOS name follows **Client names** like its name. The file's name shows only on the tab (it may name the client).

### A device's details

Click a device's row to open it in the **inspector** on the right, laid out like a Map card's. At the top, what it is (*Gateway*, *This machine*, *Host*, *Host · ARP only* when it didn't answer ping, *Host · mDNS only* / *SSDP only* when only the multicast browse found it, or *Host · imported*), its name and address, and its buttons (below). In the table, the gateway's and this computer's **Name** say so too, faintly after the name. A warning comes first when there is one: **Duplicate IP?** when the address answered from more than one MAC during the sweep (each other MAC is listed as **Also from**: two devices may share the address, or it failed over mid-sweep; the Map makes it a finding), or a self-assigned address (169.254.x.x), which means it got no address from DHCP. Then, a section each:

- **Details**: its MAC, vendor, where its MAC and name came from (*DNS*, or the device itself over NetBIOS or multicast DNS), **Found by** (every way it answered), ping time and TTL.
- **Open ports**: when its ports were checked, each open one with what it's for; when they weren't, why (**Smart** skipped it, **Mgmt ports** was **Off**, or the sweep stopped first) and what to do instead.
- **Web page**: **Title** is what the device's own page calls it (its title, such as *UniFi OS* or *SonicWall - Authentication*, else its server's name; a title that says nothing, such as *Loading...*, *Login*, *Redirecting* or *Please wait*, counts as none, so the server's name shows instead): one read of its page where a web port answered, no login; it also tells the Map what a device of an unknown maker is. **Certificate** is the subject of the certificate its HTTPS management page showed in that same read (*CN=…, OU=…, O=…*, the parts it has), with **Cert names** (the names and addresses it's for), **Cert issued by** (*itself (self-signed)* for most devices) and **Cert valid until** (*(expired)* after the date when it's past). Device certificates often carry the model or serial (a FortiGate's *FGT60F…*, a NAS's or a printer's model, a camera maker), so where the page has no real title (none, or a placeholder) the Subnet Sweep report shows the subject after the server's name and the Map uses it for the role. It's the device's own claim: read, never trusted, and a self-signed or expired certificate is usual on a device's own page, so it's a note, never a finding.
- **DNS-SD**: **Model**, **Queue**, **Languages** and **Services**, what it said over DNS-SD (above). A computer or print server that shares a printer shows that printer's model; one sharing several different printers shows none.
- **UPnP**: **Server** and **Types**, what it said over SSDP (above). Under the last of these two, a note says that only this segment's devices can answer.
- **Imported**: for a host from an imported scan, what Advanced IP Scanner recorded ([above](#importing-an-advanced-ip-scanner-scan)).

Its buttons, under its name:

- **Ping**, **Port Check**, **Traceroute**: run that tool against it in its own tab.
- **SNMP**: ask this one device what it is over SNMP ([below](#reading-a-device-over-snmp)). Greyed out while another device is being read. With the community empty it only opens the section, to type one in.
- **Web**: open its web page in the browser (https, or what its open ports say: 8443, or plain http on 80). Shown when a web port is open, when its page was read, or when its ports weren't checked.
- **SSH**, **RDP**: open this computer's SSH or Remote Desktop client to it, when port 22 or 3389 is open and the client is there, as on a [Map card](#the-inspector-right). It asks for the log-in; nothing is stored.

**⋯** at the inspector's top opens the device's menu, the same one right-clicking its row opens:

- **Copy name**, **Copy IP**, **Copy MAC**, **Copy vendor** (each only when it has one, the value on the right) and **Copy all details** (everything the inspector lists, as text).
- **Wake (Wake-on-LAN)**: send it Wake-on-LAN, as [Ping's Wake](#waking-a-device-wake-on-lan) does (greyed out without a real MAC: a private MAC doesn't wake).
- **Domain join**: put it in Domain join's **Other computers** box (nothing is sent until you press Start).
- **On map**: switch to the Map with its card selected. Greyed out, saying *Not on the map*, when the live map has no card at its address (another network's map is open, or its clients are folded into one card).

Click the row again, or the inspector's **×**, to close it. In a window 1100 points wide or more it sits beside the table, which gets narrower; in a smaller one it floats over the table's right side (the run bar above stays clear) and **Esc** closes it. When the table gets narrow, **Vendor** drops out first, then **MAC**, then **TTL** (so the open ports still fit at the smallest window): all three stay in the inspector.

### Reading a device over SNMP

A sweep says a device is there; SNMP is how you find out what it is when nothing else will say: the firewall's model and firmware, a printer's toner, a NAS's serial, the switch port an unknown box is plugged into. **SNMP** is a button in the Sweep inspector and in a Map card's inspector. It asks **only the device you picked, only when you press it**: never during a sweep or a Full scan, and never across a subnet.

Pressing it opens an **SNMP** section under the buttons and starts the read. Click **SNMP** at the section's top to fold it away: folded, it shows what was read beside the word (the device's name and model, or *reading…*), and it opens again when a read starts. The section has:

| Item | What it is |
|---|---|
| **Community** | The SNMP community the device answers to, `public` until you change it. It's shown as dots, kept in memory for this session only and gone when is-alive closes: never saved in settings, Results, the Site report or a Claude Handoff zip. One community serves every device you read this session |
| **Read** / **Read again** | Read it again with the community as typed (after you change it, say). Greyed out while another device is being read (one at a time) or while the community is empty |
| **■ Stop** | While it reads: stop it |

It asks with SNMP v2c, then v1 if v2c gets no answer, over UDP 161 (each request waits 2 seconds and is sent twice; the whole read stops after 30 seconds). Answers are taken only from the device's own address and port 161, and only as replies to what was asked. What comes back, in the section and as an **SNMP** run in [Results](#16-results):

| Line | Where it comes from |
|---|---|
| **Version** | v2c or v1, whichever it answered |
| **Name**, **Description**, **Location**, **Contact** | The device's system group (`sysName`, `sysDescr` and so on): what whoever set it up typed in, and its own description, often its model and firmware. **Contact** shows in the section only: it often names a person, with an email or phone number, so it's left out of the Results run, the Site report and the Claude Handoff |
| **Object ID**, **Maker** | Its `sysObjectID`, and the maker it names for the common ones (Cisco, HP, Fortinet, SonicWall, Ubiquiti, Synology, Brother and others) |
| **Agent software** | Instead of **Maker**, when the object ID names software rather than a maker: *Net-SNMP* (an SNMP agent on Linux-based gear, NAS units and appliances), *Broadcom FASTPATH* (switch software several makers build on), *Microsoft's SNMP service* (any Windows computer) or *VMware* (an ESXi host, on someone's server). It says what answered, not who made the box |
| **Uptime** | How long since its SNMP agent started: usually since it last restarted |
| **Model**, **Firmware**, **Serial** | Its first chassis in ENTITY-MIB, on devices that have it (switches, firewalls, many NAS units): the walk stops at that entry. **Firmware** is the chassis's firmware revision; a chassis that gives none shows **Software** instead, its software revision (on many switches, the OS version) |
| **Printer**, **Errors** | A printer's state (*idle*, *printing*, *warming up*) and what it reports wrong (*low toner*, *jammed*, *door open*, *no paper* …), or *none* |
| **Supply** | Each toner, drum or waste box, and what's left (*45%*, *some left*, *unknown*), up to 32 |
| **LLDP** | Its LLDP neighbours: its own port, then the device and port at the far end (*eth0 → SW-OFFICE-1 Gi1/0/14*). On a printer, AP or phone, that's the switch port it's plugged into; on a switch, what's plugged into it. Up to 64 |
| **Note** | What was cut short and why: a table longer than its cap, the 30-second limit, or a device that stopped answering, and the parts that weren't read. A part with no note was read in full: if it isn't there, the device doesn't have it |

A device that has none of a part simply doesn't show it. **No answer** is said plainly: SNMP may be off, the community may be wrong, the device may answer only some addresses (an ACL by source IP), or it may only speak SNMPv3. No answer looks the same for all four, so is-alive doesn't guess which. A device that answers *port unreachable* is told apart: nothing takes SNMP on it (its agent is off, or its own firewall rejects it).

Readings belong to the open site. Opening another site clears them (the same address there is another device), and a read still under way holds the switch like any running tool, so it's never logged into the next site's Results. Starting a **New site…** with *what's open now* is the exception: the readings go along with the sweep, map and Results, and a read under way finishes into the new site's Results. The community stays for the session. A read counts as a running test while it lasts (up to 30 seconds), so **Full scan** and **Scan Wi-Fi** are greyed out until it ends.

### Example: what's on the office network?

1. Open **Subnet Sweep**. **Ranges** already says this computer's subnet, say `192.168.1.0/24`.
2. Leave **Mgmt ports** (under **Options**) on **Smart** if you're allowed to port-scan this network, or set **Off** if not, then press **Enter**.
3. After a few seconds:

   ```
   Address        Time     TTL  MAC                Vendor              Name           Open ports
   192.168.1.1    0.42 ms  64   fc:ec:da:12:34:56  Ubiquiti Inc        gateway        22, 80, 443
   192.168.1.2    0.88 ms  64   fc:ec:da:65:43:21  Ubiquiti Inc        usw-office     22
   192.168.1.20   1.9 ms   255  3c:2a:f4:aa:bb:cc  Brother Industries  BRN3C2AF4AABBCC 80, 443, 9100
   192.168.1.35   no ping       00:15:5d:01:02:03  Microsoft           frontdesk-pc   445, 3389
   192.168.1.50   0.03 ms  64                      (this machine)      tech-laptop
   ```

How to read it: the gateway and a switch (both Ubiquiti, with SSH open: infrastructure), a Brother printer (9100 is raw printing), and a PC that only showed up because it answered ARP: its firewall drops ping, which is the Windows default. **TTL** hints at the operating system: 64 is usually Linux or network gear, 128 Windows, 255 printers and embedded devices.

### Common problems

- **"No hosts answered"** on a remote subnet: firewalls often drop ping, and ARP doesn't cross routers. Try Port Check on a device you know is there.
- **Fewer devices than expected**: devices asleep, or on another VLAN. A sweep only sees what's reachable from where you're plugged in.
- **Linux, no ARP-only devices**: finding devices that answer ARP but not ping needs the `ip` command (iproute2), present on almost every distribution. MACs come from `/proc/net/arp` and don't need it.

- **"invalid IPv4 address"** beside Start: one of the ranges has a typo; it's named, the rest are fine.

**CSV columns:** range, ip, rtt_ms, ttl, mac, vendor, name, open_ports, found_by (every way the device answered, space-separated: `ping`, `arp`, `mdns`, `ssdp`, or `ais` for an imported Advanced IP Scanner scan).

---

## 8. DNS Lookup

**What it's for:** checking that names turn into the right addresses, seeing any DNS record, spotting when different DNS servers give different answers, and looking up who a domain is registered with.

**DNS records** and **WHOIS registration** at the top of the tab switch between the two. **DNS records** is the lookup described here; **WHOIS registration** is [below](#whois-registration). They share the **Name or IP** box: a name typed in one is there when you switch to the other.

### Controls

| Control | What it does |
|---|---|
| **Name or IP** | A name (`example.com`) or an address. An address does a reverse lookup (PTR) automatically |
| **Type** | **A + AAAA** (default: the addresses), **All** (every type in turn), or one of A, AAAA, MX, TXT, CNAME, NS, SOA, SRV, CAA, PTR, DS, DNSKEY |
| **Resolver** | Which DNS server to ask (below) |

| Resolver | What it shows |
|---|---|
| **System** | What this computer's apps see, including the hosts file and DNS suffixes |
| **Cloudflare 1.1.1.1**, **Google 8.8.8.8**, **Quad9 9.9.9.9** | What the public internet sees |
| **Authoritative** | The domain's own nameserver: what's published, before any caching. Its zone and servers are found through this computer's own DNS server, so an internal name (an AD zone) isn't sent to a public resolver and finds its own internal servers. A name no zone holds says so instead of showing a root server's answer |
| **Server** | A DNS server you name, asked directly, as `nslookup name server` does: a domain controller, the firewall, the ISP's server. A box opens beside **Resolver** for it: an address (`192.0.2.53`), an address and port (`192.0.2.53:5353`, `[2001:db8::53]:53`), or a name (`dc01`, looked up through this computer's own DNS first). Enter in the box starts the lookup. The status row and the results name it (*Server dc01 (192.0.2.53)*) |
| **Compare all** | All of the above side by side, with a warning wherever answers differ. The box beside **Resolver** stays open: type a server there to compare it too, or leave it empty to compare only the others |

The line under the toolbar reminds you what the chosen resolver means. The status row names what ran (*example.com · MX via Cloudflare 1.1.1.1*), then how many records came back and how long it took; after an error, the error above it says what went wrong instead.

### WHOIS registration

Laid out like every tab: type a domain (or an address) in **Name or IP** and click **▶ Start** or press **Enter**. is-alive asks IANA's WHOIS server which registry holds it, then asks that registry, and shows its answer. The status row names what was looked up and the server that answered (*example.com · answered by whois.verisign-grs.com*), with **Copy** and **Save…** on the right. If the registry can't be reached, IANA's own answer is shown, with an amber line above saying which registry didn't answer and why.

- WHOIS needs outbound TCP port 43, which some office and guest networks block.
- Registries often hide contact details, and some no longer answer WHOIS at all.
- Each server gets 8 seconds a read and 20 seconds in all, and an answer over 256 KiB is refused. **■ Stop** (or Esc) lets go of a lookup at once; the status row then says *Stopped*. The answer is shown without control or right-to-left characters, which could hide or rearrange what's on screen.

### Example 1: where does a domain's email go?

1. Type `gmail.com`, set **Type** to **MX** and **Resolver** to **Cloudflare 1.1.1.1**, press **Enter**.
2. You'll see five mail servers, each with a priority number (lower is tried first):

   ```
   MX  5 gmail-smtp-in.l.google.com
   MX  10 alt1.gmail-smtp-in.l.google.com
   MX  20 alt2.gmail-smtp-in.l.google.com
   ...
   ```

### Example 2: split DNS ("it works inside but not outside")

1. Type the customer's website or mail name, say `mail.contoso.com`.
2. Set **Type** to **A + AAAA** and **Resolver** to **Compare all**, press **Enter**.
3. If the office's own DNS answers `192.168.1.10` and the public resolvers answer `203.0.113.25`, a yellow note appears for each public resolver: *Cloudflare 1.1.1.1 answers differently from System …*. That's split DNS: inside users reach the server directly, outside users through the firewall. It's fine when it's deliberate, and the cause of "works for me, not for them" when it isn't. **Full scan** does this for the site's own domain on its own: its *Split DNS* row compares the usual names and says which differences break something.

Big websites behind CDNs (Google, Microsoft, Cloudflare) legitimately answer differently from place to place; the note says so. It matters for the customer's own names.

### Common problems

- **"does not exist (NXDOMAIN)"**: the name isn't registered or is misspelled. With **Authoritative**, it means the domain's own server says so (a name in no zone at all says *no DNS zone holds it* instead).
- **System answers but public resolvers don't**: the name exists only inside (an Active Directory domain, a hosts file entry).
- **A private address in Compare all** (`10.x`, `172.16–31.x`, `192.168.x`, `100.64–127.x`, link-local, loopback, IPv6 `fc00::/7` and `fe80::/10`): only this network's DNS can name it, and the internet's resolvers always say it doesn't exist, so Compare doesn't flag them as different; a note says so instead. On Linux, *System* naming the default gateway `_gateway` is systemd-resolved's own name for it, not an answer from a DNS server.
- **Records differ between public resolvers**: a recent change still in caches. The **Authoritative** answer is the new truth; the others catch up as the TTL runs out.

**CSV columns:** lookup, source, type, value (Compare's warnings as type `note`).

---

## 9. Domain Health (mail and domain)

**What it's for:** checking a domain's email and DNS setup the way the rest of the internet sees it: whether mail gets delivered, whether others can send mail pretending to be the domain, and whether anything is broken or about to expire.

### Controls

| Control | What it does |
|---|---|
| **Domain** | The domain. `example.com`, an email address (`user@example.com`) or a web address (`https://www.example.com/page`) all work; it takes the domain out of them |
| **Resolver** | The public DNS server to ask, directly (default `1.1.1.1`; any address works). Asking directly means you see what the internet sees, not this office's DNS. Where `1.1.1.1` doesn't answer (a network that lets DNS out only through its own servers), the run asks this computer's own DNS server instead and says so in amber above the checks and in the saved run: that server may filter or rewrite answers |
| **DKIM** | Extra DKIM selectors to try, separated by commas or spaces. The common ones (Microsoft 365, Google, Mailchimp, SendGrid and more) are always tried; hover the hint to see them |

Press **Enter** in any of the three fields to start. All fifteen checks run at once and fill in as they finish, usually within a second or two.

### Reading the result

Each check gets a label:

| Label | Colour | Meaning |
|---|---|---|
| **PASS** ✔ | green | Set up correctly |
| **WARN** ⚠ | amber | Works, but could be safer or more reliable |
| **FAIL** ✖ | red | Broken or missing: worth fixing |
| **INFO** ℹ | grey | For information, not a problem |

The status row counts fail, warn and pass. Each row shows its worst finding; click it to open the rest and the raw records it's based on. Rows with a warning or failure open by themselves.

**Core (email):**

| Check | What it looks at |
|---|---|
| **MX** | Where mail is delivered: missing, broken or unresolvable mail servers; a null MX (the domain takes no mail); Microsoft 365 or Google detected. One server whose lookup fails is its own failure; the others are still checked and passed on to MTA-STS, Blacklists and SMTP |
| **SPF** | Which servers may send for the domain: missing or duplicate records, the 10-lookup limit, loops, `+all`/`?all`/`~all`/`-all`, and every term's syntax: one malformed term (`ip4: 192.0.2.10` with a stray space, `inlcude:`, `/33`) makes receivers fail the whole record, so it's a FAIL |
| **DMARC** | What receivers do with forged mail: missing, `p=none` (monitor only), subdomain policy, `pct` (and one over 100), report addresses. A subdomain without its own record falls back to the organization's (never a public suffix such as `co.uk`), and reports to another part of the same organization need no consent |
| **DKIM** | Signing keys under the common selectors (and yours): key size, revoked keys, Microsoft 365 CNAMEs with no key behind them |
| **Nameservers** | At least two, each answering for the domain, serial numbers in step, matching the registrar's delegation |
| **SMTP (port 25)** | Connects to the first three mail servers: greeting, STARTTLS, TLS version, certificate, and an open-relay test that stops before any mail is sent; a server on an internal address that relays for this network gets a warning, not a FAIL (relaying for its own LAN is normal: test from outside). A server still talking after a minute, or sending a reply of more than 200 lines, is cut off and says so |
| **Blacklists** | The domain's own mail servers and SPF addresses, and this network's public address, against Spamhaus, Barracuda, SpamCop and five more; the domain against Spamhaus DBL, URIBL and SURBL (URIBL *grey*, a bulk or opt-in sender, is a warning, not a listing). This network's address listed on its own (run from a hotel or a hotspot, often listed) is a warning, not the domain's FAIL, unless MX or SPF says the domain's mail is sent from it. The lists' operators see the addresses asked about |

**Nice-to-haves:** MTA-STS, TLS-RPT, BIMI, DNSSEC, CAA, MX reverse DNS, Autodiscover (for Microsoft 365) and Domain expiry (from the registry, with the registrar and any hold status).

### Example: SPF and DMARC for example.com

1. Type `example.com` in **Domain** and press **Enter**.
2. The result is mostly PASS and INFO:
   - **MX: INFO** *null MX (RFC 7505): this domain explicitly accepts no mail*. example.com is set up to say "no email here", and the check recognises it rather than calling it broken.
   - **SPF: PASS** *ends in -all (hard fail)*. The record `v=spf1 -all` lists no servers and ends in `-all`: no server may send as example.com. That's exactly right for a domain that sends no mail.
   - **DMARC: WARN** *no rua= address*. The policy is `p=reject` (PASS: forged mail is refused), but there's no report address, so the owner never hears who tries to send as them.
   - **DKIM: INFO** a wildcard with an empty key: every selector is revoked, so the domain signs no mail. Consistent with the rest.
   - **DNSSEC: PASS**, **Domain expiry: PASS** *expires in … days*.

### What to recommend for a customer's domain

| You see | Plain meaning | Recommend |
|---|---|---|
| SPF **FAIL** *no SPF record* | Anyone can send as the domain undetected | Publish SPF listing the mail provider (e.g. `v=spf1 include:spf.protection.outlook.com -all` for Microsoft 365) |
| SPF **FAIL** *over 10 DNS lookups* | Receivers treat SPF as broken, so it protects nothing | Remove unused `include:`s, or flatten them |
| SPF **WARN** *?all* or no `all` | SPF never fails: no protection | End the record in `~all` or `-all` |
| DMARC **FAIL** *no DMARC record* | Forged mail from the domain is delivered | Start with `v=DMARC1; p=none; rua=mailto:dmarc@domain`, read the reports, then move to `quarantine` and `reject` |
| DMARC **WARN** *policy none* | Monitoring only: forged mail still delivered | Move to `p=quarantine`, then `p=reject`, once the reports show all real mail passes |
| DKIM **WARN** *no active DKIM key found* | The domain's current selector isn't one the app knows | Take the `s=` value from a received email's `DKIM-Signature` header and add it in **DKIM** |
| DKIM **WARN** *1024-bit key* | Weaker than today's standard | Rotate to a 2048-bit key in the mail provider's admin |
| DKIM **FAIL** under 1024 bits | Gmail and others ignore the key: the mail isn't signed as far as they're concerned | Rotate to a 2048-bit key in the mail provider's admin |
| Blacklists **FAIL** | Mail from that address goes to junk or bounces | Find out why it's listed (a compromised account, an open relay), fix it, then ask the list to remove it |
| SMTP **INFO** *probably blocks outbound port 25* | This network can't reach mail servers on port 25 (every one timed out, or every one was refused or unreachable, as a firewall that rejects rather than drops looks): common on office and home lines | Not a problem with the domain. Run it from another network to test SMTP |
| Domain expiry **WARN/FAIL** | The domain is close to expiring, or on hold | Renew it, or check auto-renew and the registrar's contact details |

### Common problems

- **Blacklists: "couldn't check … they refuse public resolvers"**: Spamhaus and URIBL don't answer big public resolvers. Set **Resolver** (under **Options**) to the ISP's or the office's own DNS server to include them.
- **"that's an IP address"**: these checks need a domain. For a reverse lookup of an address, use [DNS Lookup](#8-dns-lookup).

**CSV columns:** domain, resolver, section, check, check_status, kind (finding or record), status, text.

---

## 10. Config Export

**What it's for:** reading a site's network configuration files on this computer, removing every secret, and turning them into clean JSON for Claude's `/unifidump` and `/mapnetwork` skills. The UniFi backups, SonicWall exports and `/mapnetwork` maps it reads also draw the [Map](#11-map). Meraki configs go into the Claude Handoff and **Save JSON…** for Claude, but aren't drawn on the Map.

### What it opens

| File | From | On the Map |
|---|---|---|
| `.unf` | UniFi Network: a site export or an autobackup | Yes |
| `.unifi` | A UniFi OS console backup (UDM, UCG, Cloud Key Gen2) | Yes |
| `db.gz`, or a `.zip` holding one of the above | Older or unpacked UniFi backups | Yes |
| `.exp` | SonicWall settings export (Gen 6 or 7), or one already decoded to text | Yes |
| `.wri` | SonicWall tech support report | Yes |
| `.json` | Meraki MX configuration saved from the Dashboard API (see below) | No: Claude Handoff and JSON only |
| `.dc.html`, or a zip holding one | A map made by Claude's `/mapnetwork` | Yes: it becomes the map |
| `.json` | A saved map (a saved map tab's **Save JSON…**, yours or a colleague's) | Opens on the Map as a saved map, keeping its date |

Open them with **Open files…** (pick several at once if you like), from the Map (**More › Open…**, the same file dialog), by dropping them on the window (see [Dropping files](#dropping-files)), or with **Open with → is-alive**. Opening from Config Export keeps you here; a saved map opens on the Map. 🔒 Everything happens on this computer: nothing is uploaded.

**While a file is being read** its name shows beside **Open files…** with a spinner. Files opened or dropped meanwhile wait their turn and are read right after, as are example maps picked on the Map.

**A Claude Handoff zip** (`<site>.bundle.zip`) is made for Claude, not read back: opened here it says *that's a Claude Handoff zip*, and to open the backups and exports it was made from, or the map Claude made from it. A bundle you saved Claude's `.dc.html` map into opens as that map.

Open everything the visit has, even several of one kind: a client with two sites, each with its own UniFi backup and SonicWall report, is four files. Each gets its own sub-tab, and the Map and the Claude Handoff use every one (see *Several sites or firewalls* below).

### Controls

| Control | What it does |
|---|---|
| **Open files…** | Pick one or more files. It works while another file is being read: what you pick is read after it |
| **Client names** | What becomes of device names, which are often people's. In a UniFi backup, whether its client list (every device that has connected) goes into the JSON and onto the Map: **none** (default here), **anonymized** (MAC, vendor and switch port kept, names replaced by tokens like `client-1a2b3c4d`), or **full** (real device names). In a Meraki export's **Save JSON…**, the names of DHCP reservations for phones, laptops and PCs: left out (**none**), the same kind of token, made from the MAC (**anonymized**), or kept (**full**); reservations for network gear, NAS, printers and cameras keep their names. Your choice is remembered, for every site, and the backups open now are read again with it |
| **The sub-tabs** | One per file, named *kind · file name*. The file opened last is shown; past six, the oldest fold into an **n more** menu. The `/mapnetwork` map the Map draws has an *on the Map* tag; a sub-tab's hover says whether its file is drawn |
| **Show on Map** | Go to the Map. On a `/mapnetwork` map that isn't drawn, it draws that one instead of the other. Greyed for a Meraki config, which the Map doesn't draw |
| **Claude Handoff…** | Open the [Claude Handoff](#19-claude-handoff) at its **Configs** step, where this file is already ticked |
| **Close** | Close this file; it stays on disk |
| **Copy** | Copy the summary (right of the headline) |
| **Save JSON…** | Save the sanitized JSON: `<name>.unifidump.json`, `.sonicwall.json`, `.meraki.json` or `.mapnetwork.json` |

**The summary** under the buttons lists what was read: the layers unpacked, what was kept and how many of each, what was left behind, and every secret field removed. Check it before sharing the JSON. A line such as *🔑 12 secrets from this file hidden in Notes* means those values (Wi-Fi passwords, VPN keys) are held in memory so [Notes](#12-notes) can hide them if they're ever typed or pasted there.

### What's removed

- **UniFi:** only sites, devices, networks, port profiles, Wi-Fi networks and (if you chose) clients are kept. Admin accounts, password hashes, events and everything else are left behind, and any field that holds a password, passphrase, key, token or certificate is removed at any depth. So is any value that holds key material whatever its field is called: a certificate or private key (PEM), an OpenVPN or WireGuard config pasted or uploaded as text or base64, a bare WireGuard key, and such an item in a list. Client notes, email addresses and phone numbers are always dropped.
- **SonicWall:** only named fields are copied (interfaces, zones, address and service objects, access rules, NAT), so accounts, passwords, VPN keys, RADIUS/LDAP secrets, SNMP communities and certificates never leave the file. Comments that mention a password or key are replaced with a placeholder. A tech support report also gives the devices the firewall heard on each port (LLDP), which the Map uses to draw real links.
- **Meraki:** pre-shared keys, VPN, RADIUS and SNMP secrets and PPPoE passwords are never copied. DHCP reservation names and reserved ranges' comments are cleaned like rule comments (a password, email address or phone number in one is withheld), and reservation names follow **Client names**.

### Example: preparing a UniFi site for Claude

1. In the UniFi Network app, go to **Settings → System → Backups** and download a backup (`.unf`).
2. Drop it on the is-alive window. Config Export opens with a *UniFi · …* sub-tab.
3. Read the summary: it should list `site`, `device`, `networkconf`, `portconf`, `wlanconf` as kept, and fields like `x_passphrase` as removed.
4. Click **Save JSON…**: it suggests `<name>.unifidump.json`. That file, not the backup, is what you give to `/unifidump`. Or simply use the [Claude Handoff](#19-claude-handoff), which includes it for you.

### Several sites or firewalls

A visit can cover more than one controller or firewall. Open them all, together or one after another; each kind is used like this:

| Open | On the [Map](#11-map) | In the [Claude Handoff](#19-claude-handoff) |
|---|---|---|
| Several UniFi backups | Every controller's devices and clients on one map. A device or client in two backups (one controller's backups from two days) is drawn once, as the backup opened later has it. Each controller's sites keep their own box; two sites of one name (both *Default*) take the part of their backup's file name that differs: *Default (north)* and *Default (south)* | A file each: `unifi.unifidump.json`, then `unifi-2.unifidump.json` and so on |
| Several SonicWall exports or reports | Each firewall is a gateway of its own under the internet, with what it heard. A settings export and a report of the same firewall are one card | `sonicwall.json`, `sonicwall-2.json`, … |
| Several Meraki exports | Not on the Map (Meraki configs aren't drawn) | `meraki.json`, `meraki-2.json`, … |
| Several `/mapnetwork` maps | The one opened last is the map; its sub-tab says *on the Map*. **Show on Map** on another draws that one instead | The one opened last |

Opening a file again moves it to the end of the sub-tabs, so it counts as opened last.

### Meraki

Meraki keeps its config in the cloud, not on the box. The script [`scripts/meraki-export.ps1`](../../scripts/meraki-export.ps1) saves an organization's configuration to one JSON file using read-only API calls (every page of its devices, networks and uplinks, however many):

```powershell
.\meraki-export.ps1 -Org "Harbor Dental" -Out harbor.meraki.json
```

The API key comes from `MERAKI_DASHBOARD_API_KEY` or a hidden prompt and is never written to disk. Open `harbor.meraki.json` in Config Export. The raw export contains secrets, so share the converted JSON, not the export.

**Meraki configs aren't drawn on the Map.** They go into the Claude Handoff (and **Save JSON…**) for Claude, whose `/mapnetwork` maps them; its sub-tab says so under the headline. Opened from the Map (or dropped on it), a Meraki config is read here all the same, and a message at the bottom of the window says the Map doesn't draw it.

### Common problems

- **"not a UniFi backup …, SonicWall settings export … or /mapnetwork map"**: the file isn't one of the supported kinds, or it's damaged. Check you downloaded the backup itself and not an HTML page.
- **"that's a Claude Handoff zip"**: the zip is one is-alive saved for Claude. It holds sanitized JSON, not the backups, so it isn't read back. Open the backups and exports it was made from, or the `.dc.html` map Claude made from it.
- **Files larger than 2 GB** are refused, as are files that unpack to more than 2 GB: a real backup is never that big. What gets parsed is capped lower, since parsed data takes many times its size in memory: a Meraki export at 32 MB of JSON per file (64 MB from one zip), a `/mapnetwork` map at 16 MB, a UniFi backup's kept collections at 256 MB (its events and stats, the big part, are left behind) and any one record in it at MongoDB's own 16 MB. Real files are a small fraction of that.

---

## 11. Map

**What it's for:** one picture of the network, built from what is-alive has seen: a sweep, a UniFi backup, a SonicWall export or report, or a map Claude made with `/mapnetwork`. The internet is at the top, then the firewall, switches, access points and servers, each a card coloured by its role.

### Where the map comes from

| Source | What you get |
|---|---|
| **A UniFi backup** (in Config Export) | The real topology: each device under the switch or AP it uplinks to, with the port, wired or wireless |
| **+ a SonicWall export** | The firewall as the gateway, matched by its MAC addresses; a tech support report adds the switches and APs it heard on each port |
| **Several backups or exports** (two sites, say) | All of them on one map. Each controller's sites get their own box, and each firewall is a gateway of its own under the internet (see below) |
| **A sweep alone** | Devices hang under the gateway on dotted *inferred* links, with roles worked out from vendor and open ports (marked *inferred* too) |
| **A /mapnetwork map** | Claude's map redrawn in is-alive's style, with its sites, zones, VLANs and findings. A sweep of the same network marks which devices answered (what it finds now about an address, its ping and its open ports, replaces what the map said about it last visit, so those lines don't pile up visit after visit), and the hosts the map left out join it as clients, each under the card its subnet hangs off (or under **Not placed**); so do the clients of the site's UniFi backup, under their switch or AP, with names as Config Export left them (tokens when anonymized). With several backups open, each joins only when the map shows its devices |

**Measured or inferred.** What is-alive read or measured is shown plain. What it worked out carries one word, *inferred*, wherever it shows: a card's tag, its inspector, the legend, the Site report, a map's CSV export and the bundle's card notes. Two things can be: a device's **role**, when a sweep has only its vendor, open ports or web page to go on (or a `/mapnetwork` map marks the role inferred), and a card's **uplink**, when no backup or config says which port it's on. Point at the word (in the app or the report) for why: its subnet placed it, it answered here, the `/mapnetwork` map drew the link dashed, the controller's uplink data points both ways, it was only last seen there, or nothing on the map links to it.

**Reading a `/mapnetwork` map back.** What is-alive takes from each part of Claude's map:

| On the map | Read as |
|---|---|
| A card's role | Its `kind` first (*SWITCH*, *COPIER*, *FIREWALL*), then its zone, its label last, so a *DESKTOP-…* name in an OT zone stays with the OT devices. Network words win over voice words: a *voice edge* zone's router is a gateway, not a phone; a card in a voice zone is voice gear unless it says *phone*. Switch words win over *edge* and *routing*: an *EDGE SWITCH* or *ROUTING SWITCH* is a switch. /mapnetwork's `access` zone is its access points. *Printers, cameras, IoT* also holds door access, sensors and building or plant devices |
| A link's label | The parent's port only when it is one (*Port 21*, *p21*, *Gi1/0/21*, *1/1/1*, *X1*, *eth0*, *LAN 2*, or a label that is only a port: *24*, *A1*); *X2 → Port 24* is the parent's port, then the card's own (in its details). A count (*21 wired*), a range (*port 1-24*), a size (*LAG x 4*), a VLAN (*VLAN 10 gw*) or a name (*Building IX 2*) goes in the card's details instead. A tunnel (*IPsec*, *VPN*) is a link of its own, not *inferred* |
| A dashed link | Wireless for `wifi`. Otherwise *inferred*, with the map's reason (dashed, reciprocal, last seen). A port in its label is kept, but the link stays *inferred*: is-alive's own export dashes the links of hand-drawn cards too |
| A backbone link | *WAN* in the inspector only off the internet; the firewall's LAN to its core switch keeps its port |
| A card nothing links to | A gateway goes on the internet; anything else goes under **Not linked**, placement unknown, with what hangs off it. **Not linked** sits under the gateway only when there's one gateway on the internet, its role and link are confirmed, and the cards are at its site; otherwise on the internet |
| A **+N more** card | One client card per device it lists (by address, MAC or a bare name), on the switch or AP but not its port, up to 1,000 per card. Each takes the vendor and *guest* tag its own line names. Lines about one device are one card (the same MAC; the same address with the same name or none; the same name, unless the addresses differ); two names on one address are two cards. Only a maker's name is a vendor (*Hikvision*, *Epson*, *Dell*; not *VLAN 20*, *5GHz*, *Win11*, *Main office* or *Pixel 8*), and a count line (*Wireless · 8*, *Guest · 12 devices*) is a note, not a device. *…and N more* stays one card, **+N not listed**, and the summary under the title says how many the map only counts |
| An internet card | Keeps this computer's public address (WAN) |
| A MAC in a card's text | From its `mac` field, its sub line, or a chip or detail that is the MAC outright: *MAC aa:bb:…*, *MAC address: aa-bb-…*, *MAC address (LAN): …*, *LAN MAC: …*, or the address alone (Cisco's *aabb.ccdd.eeff* too), then at most a tag (*· ARP only*). Never one inside a sentence (*Uplink: Core port 7 (…)*, *… belongs to the ISP router*, *Default gateway MAC …*), and never from a *candidate*, *unconfirmed*, *HA peer*, *standby* or *old MAC* line, so a sweep doesn't merge another device into the card |

A switch the map marks *inferred* or *scan-only* never wins over a confirmed one when a sweep's hosts are placed by subnet. A UniFi client joins a card at its address in two cases only. The gateway, when the client's MAC is one of its own interfaces: the same maker's prefix as the card's MAC, a MAC a SonicWall export loaded too lists, or, for a gateway card with no MAC, the maker its brand names (a *FortiGate 60F* card and a Fortinet MAC, a *Firebox* and WatchGuard, a *Starlink* router and SpaceX); a card that names no brand takes a network-gear maker's wired, non-guest client unless its name says it's a phone or an AP. Only the client seen there last gives the card its MAC. A UniFi client named the way Cisco names its desk phones (*SEP* and the MAC) is a phone, not network gear. Or a card made from a **+N more** line, with no MAC, whose name is the client's (a line with no name takes any), taking the client seen there last. Anything else at a card's address (a guest laptop on the firewall's, a stale phone on a printer's) is its own card. When the card whose address it took is the gateway, a switch, an AP, a server or network gear, the address clash is a finding (High on the gateway's address); a printer's, camera's or IoT card's address isn't checked for clashes.

**How a sweep's role is worked out**, first match wins:

| Evidence | Role |
|---|---|
| Its web page names a desk phone (*Poly*, *VVX*, *Yealink*, *IP Phone*…) | Phone (client) |
| A network-gear maker, including carrier and voice edge boxes (Adtran, EdgeMarc, AudioCodes, Ribbon, Patton) | That maker's device |
| A NAS maker | NAS |
| A printer maker (Brother, Canon, Epson, Konica Minolta, Kyocera, Lexmark, Ricoh and its Lanier and Savin lines, Sharp, Toshiba TEC, Xerox, Zebra…), a printer's web page, or a printer's DNS-SD answer from a device that isn't a laptop or phone (nor on a private MAC) | Printer |
| A desk-phone maker (Poly, Yealink, Snom…). Grandstream, Mitel and Avaya also make access points and PBXs: theirs are network gear when telnet, 541, 4433 or 8291 is open or the page names gear | Phone (client), or that maker's device |
| 9100 (raw printing) open, without 5000 (a NAS serving a USB printer opens both) | Printer |
| Telnet, or 8291, 541 or 4433 open | Network device |
| Port 5000 | NAS |
| A camera maker, or 554 | Camera |
| Anything else | A client, named by its maker; then its web page can still place it, or, where the page names nothing, its HTTPS certificate (a FortiGate or FortiWiFi serial, an HP or Brother printer's default name, a NAS, camera or gear maker in its subject) |

So a copier that leaves telnet open is a printer, not a network device, and an HP-range Poly phone with its own page is a phone, not an HP PC.

A map with nothing to show says what it's built from (and that Meraki configs aren't drawn: they go into the Claude Handoff for Claude), and offers **Sweep this network** (a sweep of this computer's subnet that fills the map as devices answer), **Open files…**, and links to the two example maps and a blank one.

### Opening files on the Map

**Open files…** on the empty map and in the saved maps bar, and **More › Open…**, all show the same file dialog as Config Export's **Open files…**, with every kind it reads: UniFi backups, SonicWall exports and reports, Meraki configs, `/mapnetwork` maps (`.dc.html`, or a zip holding one) and saved maps (`.json`). Pick several at once if you like. You stay on the Map:

- **Backups, exports and `/mapnetwork` maps** are read by [Config Export](#10-config-export) (they get its sub-tabs too) and the live map redraws with them. While a file is read, *Reading …* and its name show under the toolbar.
- **A saved map** opens as a saved map (see *Undo and saved maps*, below). One of this site's own saved maps shows its tab rather than a second copy.
- **A Meraki config** is read in Config Export, and a message at the bottom of the window says the Map doesn't draw it.
- **A file that can't be read** says why in a message at the bottom of the window (Config Export lists it too).

Dropping files on the Map does the same (see [Dropping files](#dropping-files)).

**A saved map on show** gives way when you open a backup, export or `/mapnetwork` map (from the Map, Config Export, a drop or **Open with**): the Map goes back to **Live**, which has the new file, and a message says so. The saved map stays in the saved maps bar. A site's own configs read again (when is-alive starts, on a site switch, or **Reload**) don't move you off a saved map.

**Several backups or exports at once.** Every UniFi backup and SonicWall export open in Config Export goes on the map:

- **UniFi backups:** each controller's devices and clients. One in two backups (the same controller backed up on two days) is drawn once, as the backup opened later has it. Each controller's sites are boxes of their own in the **Sites** layout; two sites of one name (both *Default*) take the part of their backup's file name that differs, as in *Default (north)* and *Default (south)*.
- **SonicWall exports:** each firewall is a gateway card of its own under the internet, with the devices it heard on its ports. A settings export and a tech support report of the same firewall are one card.
- **Which firewall a device hangs under:** the one whose interface MAC the device reports as its uplink; else the one whose LAN holds its address; else the one the other devices of its UniFi site plug into; else the firewall opened last. Two sites that both use 192.168.1.x are told apart by their UniFi sites, not by the address.
- **Without a firewall**, each backup's UniFi gateway (UDM, UCG, USG) is the gateway for that controller.
- With two or more firewalls and no UniFi sites to name the boxes, each firewall's part of the map is a site named after the firewall.

### The toolbar

Nothing sits above the map: its controls float over its top edge, so the map has the whole window.

| Control | What it does |
|---|---|
| **Find** | Find a card by name, IP, MAC, vendor or its note; **Enter** selects the first match |
| **Sites / Cluster / Tree / Zones** | The layout (below); your choice is remembered. Under about 1560 points wide (about 1360 with the nav folded to a rail), or with Layers open, they fold into one drop-down, so the toolbar fits beside a card's inspector and doesn't change when you pick one |
| **Sweep** | Sweep this computer's subnet again and update the map as devices answer |
| **↩ / ↪** | Undo or redo your last change to the map; the tooltip says what (*Undo: move 3 cards*) |
| **⚠ 2 high · 4 med** | The map's findings, worst first: click to open **Layers** (below) at its **ACTION ITEMS**; click again to close it. Only there when the map has findings |
| **More ▾** | Everything used less often (below) |
| **Layers** (top right) | The panel of sites, roles and findings (below). Beside an open inspector on a laptop-sized window, **Layers** and **Legend** are in **More** instead, so the toolbar stays on one row; on the smallest windows **Scan** joins them there |
| **Legend** (top right) | Show or hide the map's legend (below); also **L**, or the background's right-click menu. Off until you turn it on; your choice is remembered |
| **Export ▾** (top right) | Save the map as it's laid out now (cards where you dragged them, collapsed sites as one card). The file is named after the map. **/mapnetwork map (.dc.html)**: the map as a `/mapnetwork` page, the one Claude makes: it opens in any browser, goes in the next [Claude Handoff](#19-claude-handoff) for Claude to update, and opens back on this Map. It keeps the sites, zones, uplinks and ports, findings and card notes, and every card of a collapsed site (the page holds them all, not the site's one card); clients only when the map draws them, and no more than 120 cards in all. Past 120 the clients go first, then the cards furthest from the internet, so every card kept keeps its uplink; a message and the page's subtitle say how many of each were left out. A plan or a training map says so first in the subtitle, its hand-drawn cards carry a *drawn* chip and their links are dashed, and opened back here they're drawn cards again. **SVG image**: a picture with the legend (when shown) and the findings under it, sharp at any size. **PNG image**: the same picture at **1×** or **2×**, on the theme's background or on white. **draw.io diagram**: opens in diagrams.net to keep editing, with site boxes as containers and each card's IP, MAC and vendor under *Edit Data*; diagrams.net can also save it as Visio (.vsdx). **Mermaid flowchart**: text that GitHub, GitLab, Azure DevOps, Notion and Obsidian draw in Markdown. **Graphviz DOT**: `dot` lays it out again, `neato -n2` keeps the map's layout. **CSV inventory**: one row per card (name, role, IP, MAC, vendor, site, uplink, port, flags, findings, note) for a spreadsheet. A card's note goes along, redacted: on hover in SVG, draw.io and DOT, in its own CSV column (Mermaid leaves it out). On a laptop-sized window, or with Layers open, it's in **More** instead |

**More ▾** holds, in groups:

| Item | What it does |
|---|---|
| **Layers**, **Legend**, **Sweep** | Only on the smallest windows, where they don't fit on the toolbar (see above) |
| **Open…** | Open backups, exports, `/mapnetwork` maps or saved maps; you stay on the Map, which redraws (see *Opening files on the Map*, above). Also on an empty map |
| **Export** ▸ | On a laptop-sized window, or with Layers open: the formats of **Export ▾** (above) |
| **Saved maps** | Show or hide the saved maps bar (below), to open a saved map or go back to Live |
| **Clients: …** ▸ | End devices, drawn as small tiles. **Off** (none), **Some** (the live map's level until you pick another): up to 10 under each switch or AP (fewer on a big map), the rest folded into a **+N more** card; **More**: up to 30, on a map of up to 400 cards; **All**: every client its own card. The live map keeps your choice from one start to the next; a saved map keeps the one it was saved with. Named devices, servers, printers, cameras and phones, and anything with a warning, come first. A **+N** chip on a card shows its next 8 clients (Shift+click: all of them), at any level; **−** hides them again. The card stays where it is, so the next click on the same spot shows the next 8. The inspector of a switch or AP (or of its **+N more** card) has them as buttons |
| **Links** ▸ | Which lines the map draws (see *Links*, below); the same as the background's right-click menu |
| **Re-layout** | (After you've dragged cards or boxes) Put every card and box back where the layout had it |
| **Reload** | Read the map's files from disk again and rebuild, keeping selections and pins |
| **Compare** ▸ | On the live map: what changed since a saved map of this site, or of another site (**Other sites ›**; see *Compare with the last visit*, below) |
| **Examples** ▸ | Open one of two fictional sites; **Home**, a fictional house (ISP modem, Wi-Fi router, a mesh node, a switch behind the TV) with dashed links that are inferred, and the issues a home usually has (double NAT, a port forwarded to the NAS, a default password, IoT on the family network); or **Blank map** (the Internet and one gateway at one site, nothing else: a start for a map drawn by hand, or a small map to try things on), or **Close the example** |
| **Copy findings** | The findings as text, worst first, for a ticket |
| **Clear map…** | On the live map: asks, then closes the configs opened in Config Export and forgets the sweep's results, and the live map starts over. Saved maps, the files on disk, your layout, **Clients** choice and card notes are kept, and Notes keeps hiding the configs' secrets. Greyed out while there's nothing to clear |

On a saved map, a **Saved: *name* ▾** chip starts the toolbar: its menu has **Close map** (back to Live; the saved copy stays) and **Delete saved map…**, which asks first.

Under the toolbar the map says what it needs to: that it's a plan or a training map, the accuracy note (below), how far a running sweep has got, and the file Config Export is reading (*Reading backup.unf*).

**Layouts:**

| Layout | Best for |
|---|---|
| **Cluster** | Most sites: a tree with end devices stacked in columns. A very wide top level (many branch firewalls) wraps into rows |
| **Tree** | Seeing the levels: one row per level, every card side by side (can get wide) |
| **Zones** | Grouping by role: one box per role, with links into a box folded into one counted line |
| **Sites** | Several sites: one box per site, each with its part of the tree. It's the default when the map has two or more sites |

### Moving around

- **Drag the background** to pan; **scroll** or pinch to zoom; **Save**, the zoom buttons, **Centre** and **Fit** sit in the bottom right corner. Beside Layers or a card's inspector on a narrow window there may not be room for all of them: **Centre** and the **%** go first (the keys still do both), so **Save** keeps its place beside the row, then **−** and **+**, so they never cover Layers.
- **Double-click the background** to fit the whole map; **double-click a card** to zoom to it.
- **A big map opens close enough to read.** A site whose cards would be too narrow for their names if all of it were shown opens at 60%, its gateway at the top and centre, and you pan from there; **Fit** (or **F**, or a double-click on the background) shows the whole of it, however small. A map that fits at 60% or more opens whole.
- **Panels keep the zoom.** Layers and a card's inspector lie over the map's edges (or, on a wide window, beside it) without zooming it out: the map stays as it was, and a selected card is moved clear of them. **Fit** (or **F**, or a double-click) frames the whole map in the room the open panels leave, and keeps it there as the map grows; with every panel shut, it fills the window again.
- **Right-click the background** for **Fit**, **Centre**, **Clear selection**, **Re-layout**, **Links** (below), **Legend** and **Export** (the same formats).
- **Drag a card** to move it (dragging one of several selected cards moves them all). Its links follow, and never through another card: nudged a little out of its column, a card stays on the column's line; moved further, its link goes round the cards in the way. Dropped onto other cards' links, it moves them round it the same way.
- **Drag a box by its title** (a role's box in Zones, a site's in Sites) to move it with its cards; cards you dragged out of it come along too. In Zones the folded **×N** line into it follows it; the way into a moved site's box takes its own route, round the cards in its way. **Re-layout** puts boxes back too.
- Zoomed out, cards drop detail lines rather than shrinking the text, so names stay readable. Hover a card for its details.

### The exploded view

**Flat | Exploded | 3D** (bottom right, above the zoom buttons) picks how the map is drawn. **Exploded** (or **E**) pulls the map apart like an exploded drawing of a machine. Each role gets a plate of its own, stacked from the internet at the top to the clients at the bottom, tilted back so you look down on them from a corner. It is the same map opened up, in whichever layout you picked: pick **Flat** or press **E** again and every card goes back where it was.

| On screen | What it is |
|---|---|
| **A plate** | A tinted sheet in its role's colour holding that role's cards, named at its top corner with a count (*SWITCHES · 4*). Access points, network gear and servers share one plate; a role with no cards has none |
| **A card** | The same card as on the flat map, upright and at its own size at any angle. A nearer card can cover part of the one behind it, but not its name at any of the eight views **⟲** and **⟳** step through |
| **A line** | From each uplink straight down to the plate its cards sit on, then across that plate to each of them. Cards under one uplink share the way down |
| **A small ring** | Where a line from the plate above lands |

While the map is opened up, a row of controls sits beside **Flat | Exploded | 3D**:

| Control | What it does |
|---|---|
| **⟲ / ⟳** | Turn the view an eighth of a turn left or right (also **[** and **]**). **Alt+drag** on the map turns it freely, the near side following your hand |
| **Spread** slider | How far the plates are pulled apart. All the way left is the flat map, and leaves the view |
| **Split** slider | Pulls each branch of the network away from the others, onto plates of its own: a switch and everything under it, or each site's firewall and its network. The branches are the ones under the first card the tree forks at |

Everything else works as on the flat map: click a card for its inspector and its lit path to the internet (the rest dims), **Ctrl+click** to add cards, right-click for the menu, search, **Layers**, the legend, **Fit** and the zoom buttons. Opening the view shows the whole map; on a big site that is small, so zoom in on the plate you want. **Esc** lets go of the selected cards, and pressed again with none selected goes back to the flat map.

What the view leaves out, for now:

- **Cards and boxes don't drag.** A drag pans the map. Cards you moved on the flat map keep their places on their plates.
- **Site and zone boxes aren't drawn** (the plates stand in for them), so a site can't be folded from here; fold it on the flat map and it stays folded.
- **The Site report**, and Export's **/mapnetwork map**, **draw.io**, **Mermaid**, **Graphviz** and **CSV**, are of the flat map: they describe what connects to what, which doesn't change.

**Saving a picture of it.** **Export ▾ › SVG image** and **PNG image** save the map as the canvas shows it: opened up, with its plates and their names, each line down to its plate, the legend (when shown) and the findings under it. Flat, they save the flat map as before.

**Saved with the map.** **Save** keeps the view with the map: whether it was opened up, how far, turned which way, and how far split. A saved map opens as it was saved; one saved flat, or before this view existed, opens flat. As with pan and zoom, changing only the view of a saved map doesn't count as a change to save.

With **Animate** off the view opens, turns and closes at once.

#### 3D

**3D** (the last of **Flat | Exploded | 3D**, or **3**) turns the opened-up map into a thing in space, seen from a point: nearer cards are drawn bigger and farther ones smaller, each plate floats above the next, and you can look at it from any side and any height. From the flat map it opens the map up first. Pick **Exploded** (or press **3** again) for the exploded drawing; **Flat**, **E** or **Esc** (with nothing selected) for the flat map.

| On screen | What it is |
|---|---|
| **A plate** | A lit sheet in its role's colour, ruled with a grid and named at its corner, floating above the plate below it |
| **A card** | The same card, upright, bigger the nearer it is. What's nearer covers what's farther, whatever plate either is on; you click a card at the size it's drawn |
| **The circle** | The ground the map stands on, under its lowest plate, in the accent colour |
| **A line** | As in the exploded view: straight down from each uplink to the plate its cards are on, then across to each |

| To | Do |
|---|---|
| Turn it and tip it | **Drag** the map: across turns it, the near side following your hand, up and down tips it, from nearly edge on to nearly straight down |
| Move it | **Shift+drag**, or the arrow keys |
| Zoom | Scroll or pinch, **+** and **−**; **Fit** frames it again |
| Turn it a step | **⟲ / ⟳**, or **[** and **]** |
| Let it turn by itself | **Spin**, in the row of controls: once round in about 40 seconds. It holds still once the map has been left alone for half a minute, and needs **Animate** on |

Selecting, the inspector, lit paths, search, **Layers**, **Spread** and **Split** work as in the exploded view. A saved map keeps 3D and the height you looked from. **Export ▾ › SVG** and **PNG** save the exploded drawing from the same side, since a picture's cards are all one size.

### Boxes

In **Zones** each role has a box (*Switches*, *Access points*, *Servers / NAS*, *Clients* …); in **Sites** each site does.

- **Click a role box's title** to select all its cards (**Ctrl+click** or **Shift+click** adds them to the selection). A box whose cards are all selected is outlined. A site box's title folds the site instead, as before.
- **Drag the title** to move the box (see *Moving around*). A move is one undo step (*Undo: move the Clients box*) and is kept in saved maps.
- **Right-click the title, or the box's empty background,** for **Select its N cards**, **Add its N cards to the selection**, **Put back in the layout** (cards you dragged), **Collapse** or **Expand** its site (in Sites), **Put the box back** (once it's been moved), **Move group** (left, right, up or down a step; drag the title to place it freely) and **Copy group name**, then the map's own items: **Fit**, **Centre**, **Clear selection**, **Re-layout**, **Links**, **Legend** and **Export**. Boxes cover most of the map in Zones and Sites, so those stay a right-click away.

### Links

**Right-click the background or a box's title › Links** picks which links the map draws:

| View | Draws |
|---|---|
| **All links** | Every link (the default) |
| **Common links only** | The backbone: links that more than one device's traffic runs over, from the internet to firewalls, switches and access points. A link to an end device (a server, a printer, a laptop) is left out; an access point whose clients aren't drawn but counted on it still counts |
| **Confirmed links only** | The links the data shows (a controller, a firewall, a /mapnetwork map); the grey dotted ones a sweep placed by guess are left out |

A selected card's lit path always shows, whatever the view. While a view other than **All links** is on, a pill in the map's top right corner, under **Legend**, says which; click it to show all links again. The legend lists only the lines drawn, and **Export ▾** draws what the map shows. The view is an undo step and is kept in saved maps.

### The legend

The **Legend** panel in the bottom left corner says what everything on the map means, listing only what this map has, with counts:

- **Roles:** each role's colour, as a small card. Click a role to fade those cards out, or back in (as in the left panel).
- **Cards:** the internet, collapsed sites and **+N more** cards, cards *not in the latest data* (red, dashed), pinned cards (📌), the amber **!** of a card with warnings, cards with a note (the small folded sheet), the chips cards carry (an uplink's port, or a tag such as *inferred*), the *drawn* chip of cards drawn by hand on a plan or a training map, and the **+N** and **−** chips of cards with clients to show or hide.
- **Links:** the internet uplink, wired (solid, in the colour of the card it leads to), wireless (dashed), inferred (grey dots: placed by a sweep, not shown by the data), links folded into one line into a box (**×N**), and how a selected card's path lights up.
- **Boxes:** site boxes (Sites) or role boxes (Zones).

Each swatch is drawn exactly as the map draws it. Hover an entry for a word on it. **×** hides the legend; **Legend** at the top right, **L** (when no text box has the keyboard) or **Legend** in the background's right-click menu brings it back. **Fit** keeps the map clear of it, above it or beside it. It spreads into columns side by side first, so it covers a low strip of the map rather than a tall block; when there isn't room across, it grows taller, and past that it scrolls. **Export ▾** puts the same legend under the map in an **SVG** or **PNG** image while it's shown.

### Undo and saved maps

**Undo** (↩, **Ctrl+Z**) and **Redo** (↪, **Ctrl+Shift+Z** or **Ctrl+Y**) step through what you changed by hand: cards or boxes dragged (a whole drag is one step) or put back, **Re-layout**, the **Links** view, the layout, **Clients**, clients shown or hidden on one card (**+N**, **−**, **Show all**), pins, sites collapsed or expanded, roles faded out, notes written, changed or taken off (*Undo: note on ACME-FS01*). Selecting cards isn't a step. The last 100 steps are kept; another map (an example, a file loaded) starts a fresh history.

**Saved maps** keep a map as it is, with your moves, pins, folds, notes and layout, to come back to later or compare with on the next visit. Each site has its own (see [Sites](#sites)).

- **Save** (bottom right, beside the zoom controls, or **Ctrl+S** on the Map) does what it says:

  | On show | Save |
  |---|---|
  | **Live** | Keeps a copy of the map as it is now, named with the date and time (*Map 2026-11-11 14:05*), ready to be renamed; you stay on Live, which goes on updating |
  | A saved map with changes (**•**) | Writes the changes into it |
  | A saved map with no changes | Greyed out: nothing to save |

- **The bar along the bottom** lists them: **Live** (the map from the sweep and the files loaded now), then a tab for each saved map. Click one to open it. A **•** after its name means it has changed since it was saved; closing is-alive then asks first (**Save** writes every changed saved map, with the notes if they need saving too; **Don't save** or **Cancel**), and a map that couldn't be written stays open with its changes. The bar opens by itself once a map is saved; its **×** hides it and **More › Saved maps** shows it again.
- **Right-click a tab** to **Rename…** it, **Update with current** (keep its changes, or replace it with the map showing), **Duplicate**, **Save JSON…** to share it, or **Delete…** it.
- **Open files…** (here, **More › Open…** or Config Export, or dropping the file on the window) opens a saved map's `.json`, someone else's too, as a new tab; the same dialog opens backups, exports and `/mapnetwork` maps for the live map. A saved map opened from a file keeps the date it was saved (in its tab's tooltip and in **Compare**), so a colleague's map from last month isn't taken for today's visit. It's copied into this site's saved maps; if one already has its name, it gets a number: *HQ visit (2)*.
- **Right-click a tab › What it is** marks it **As found** (what was discovered on a network), a **Plan** (drawn by hand: a network to build) or **Training** (made up for practice). A plan or a training map says so on its tab, under the map's toolbar and under the title of an exported picture or draw.io diagram, so it's never taken for what was found; a map saved from the blank example starts as a plan. A card drawn by hand has a *drawn* chip (*drawn link* when only its link up was), in exported pictures and draw.io diagrams too; a client's tile carries no chips, so hover it or open its inspector. A training map's answer key is never shown, only how many faults it holds (in the tab's tooltip), and a file made for a purpose this version doesn't know isn't opened.

A saved map doesn't change with the files: **Reload** and **Clients** are greyed out on it, while **Sweep** goes back to Live and sweeps. Saved maps are kept in the `maps` folder beside the settings, one `.json` file each.

### Compare with the last visit

Back at a site, **More › Compare** (on the live map) lists this site's saved maps, newest first; pick one (the last visit) and the live map shows what changed since. **Other sites ›** lists every other site's saved maps under the site's name: the same network kept as another site (one per visit), or a sister office to set beside this one. The comparison is named with its site (*HQ visit (Acme HQ, October)*).

- **NEW** on a card (green) is a device that wasn't on the saved map; **CHANGED** (amber) is one whose address, open ports or name changed. Zoomed far out, each is a dot on the card's corner.
- **Since** *date*, at the top of **Layers** (which opens there when the comparison starts), lists them: **New**, **Changed** (with what: *IP 10.0.0.5 → 10.0.0.9*, *Newly open: 3389 (rdp)*, *No longer open: 22 (ssh)*, *Name OLD-PC → NEW-PC*) and **Gone**, the devices on the saved map that aren't on the map now. Click a device, or a heading for all of them, to show it on the map. **Copy** puts the list in a ticket or a report; **Stop comparing** takes the marks off.
- **A pill** in the map's top right corner, *Since HQ visit ×*, says a comparison is on, with Layers shut too; click it to stop comparing.
- A selected card's inspector says the same under **Since** *date*.

**How devices are matched:** by MAC first, so a device DHCP moved is the same device with a new IP, not one gone and one new. A device with no MAC (known only by IP, past a router) is matched by IP, then by its card (a /mapnetwork card keeps its id when its address changes). Two devices at one IP with different MACs are one gone and one new. One MAC on several cards (a router's interfaces, a VM host) pairs card for card by address, so nothing reads as moved.

**What isn't compared, and why:**

- **Open ports**, for a device whose ports were checked on both maps (a sweep with **Mgmt ports** on **Smart** or **All hosts**). A device **Smart** skipped on either isn't compared, so its ports don't read as *no longer open*.
- **New clients** (phones, laptops), unless the saved map was saved with **Clients: All**: a map holds only the clients it shows, so one saved with **Some** can't say whether a client is new. Clients gone or changed are still listed, since the live map is compared with every client, whatever **Clients** shows now. To compare clients next time, set **Clients: All** before **Save** (bottom right, or Ctrl+S).
- Only maps marked **As found** are offered (not a plan or a training map), and not on an example. Opening another site stops the comparison.

**Example: what changed at the office since October?** Sweep (with **Mgmt ports** on), then **More › Compare › HQ visit, October**. *New: DESKTOP-7Q2 · 10.0.0.50* is a PC nobody mentioned; *Changed: File server: Newly open: 3389 (rdp)* is Remote Desktop turned on since; *Gone: Office printer · 10.0.0.30* is a printer that's off or replaced. **Copy** for the visit report, then **Save** (bottom right, or Ctrl+S) to keep today's map for next time.

### Selecting cards

- **Click a card** to select it. Its [inspector](#the-inspector-right) opens on the right, and its whole path up to the internet lights up, with dots flowing along each link toward the uplink: the route its traffic takes. Leave the map alone for 30 seconds (no mouse, keys or scrolling) and the dots stop where they are; they go on as soon as you move the mouse.
- A lit link takes the colour of the card it leads to. Where the links to several cards share a line (a column, or the line above a row), it keeps their colour while they share one; where their colours differ, it's in the colour of the card they hang from, and the dots flowing up it take turns in each card's colour (a grey card's dots are hollow rings). Each card's own end of the line is always in its colour. While **Animate** (in [Settings](#theme)) holds things still there are no dots, and the colours alone show the way.
- **Ctrl+click** or **Shift+click** (⌘ on a Mac) adds a card to the selection or takes it out. With several cards selected, only the links that join them light up: two access points on one switch light their two links and that switch; nothing beyond the topmost selected card lights.
- **Esc** clears the selection (pinned cards stay).
- **Trace to WAN**, at the top of the inspector, lights every selected card's whole path to the internet instead.

### The right-click menu

Right-click a card, or click **⋯** at the top of it in the inspector. Under the card's name (its role and IP in small text), the items come in groups:

| Item | What it does |
|---|---|
| **Pin** / **Unpin** | A pinned card stays selected while you click others, and keeps its place in the inspector |
| **Select** / **Select only this card** | Just this card (*Select* when nothing is selected yet) |
| **Add to selection** (Ctrl+click) / **Remove from selection** | Add it to what's selected, or take it out if it's already in |
| **Clear selection** (Esc) | (Several cards selected) Let go of them all; pinned cards stay |
| **Select with its uplink** | This card and the one it hangs off |
| **Select its path to the WAN** | This card and every uplink up to the internet |
| **Select with its direct children** | This card and the cards straight under it |
| **Select with everything below it** | This card and every card under it, all the way down |
| **Add note…** / **Edit note…** / **Remove note** | Write a note on the card, change it or take it off (see *Notes on cards* below). On several selected cards: **Add note to N cards…** puts the same note on each (in place of any they have), and **Remove notes** takes theirs off |
| **Show 8 more clients** / **Show all N clients** (once some show, **Show the other N clients**) / **Hide** or **Fold clients** | (A switch, AP or firewall with clients not drawn, or its **+N more** card) The same as its **+N** and **−** chips: the next few clients, best first, all of them, or back to what **Clients** shows |
| **Ping**, **Port Check**, **Traceroute** | (A card with an IP) The inspector's quick check, run on this card: it joins the selection if it wasn't in it (other selected cards stay), and the inspector scrolls to the result under **Quick checks** in its section. Greyed out while that check is still running on it |
| **Open in a tab** ▸ | (A card with an IP) A full Ping, Port Check or Traceroute of its IP in that tab |
| **Web** | (Firewalls and gateways, switches, access points and other network gear; servers and devices that have a web page: a NAS, ESXi or Proxmox, iDRAC/iLO/IPMI, a backup appliance, a UPS or PDU card, or any with a web port known to be open) Its web page in your browser: `https://` and its IP, or the port its open ports point to |
| **Wake (Wake-on-LAN)** | (A card with a MAC known from a sweep of this network or a backup) A Wake-on-LAN packet to wake a computer that's asleep or switched off. It goes out as a broadcast on the device's network, so it reaches a device on this computer's own network, or further only if the router passes it on (a card inside a range a sweep covered whole also gets that range's broadcast, which only helps if the range is its real subnet and the router forwards directed broadcasts: off by default on most); the device wakes only if Wake-on-LAN is turned on in its BIOS and network card. Ping it a minute later to see it come up. A private (randomized) MAC gets no item: phones and virtual adapters don't wake this way. On several selected cards, **Wake all (N)** wakes each one with a MAC, and one message says how many went out |
| **Copy name** | The card's name |
| **Copy IP** / **Copy MAC** | (When it has one) The address, shown on the right of the item |
| **Copy all details** | The card as text: name and role, the line under the name, flags, details and its note |
| **Put back in the layout** | (A card you've dragged) Back where the layout had it |
| **Collapse / Expand** *site* | (Sites layout, on a map with two or more sites) Fold the card's site into one card, or open it. A long site name is cut short; hover the item for all of it |

Each item shows only when it applies, with how many cards it takes, and a line sets each group apart. Selections made from this menu light only the links that join the selected cards, like Ctrl+click.

**Right-clicking one of several selected cards applies the item to all of them:** the menu says how many, **Pin all N** pins them all, **Copy all details of all N** copies them all, **Select only this card** keeps just the one you clicked, and the Select items work from every selected card (for example, *Select their paths to the WAN* on three selected access points selects all three paths). **Ping all N** and **Port Check all N** run the quick check on each selected card with an IP (up to 32 at once; three probe at a time, the rest wait their turn), each result in its own section of the inspector; a message says so and the inspector scrolls to the first. A card already running that check is left to finish: the item then reads, for example, **Ping the other 2**. **Copy names**, **Copy IPs** and **Copy MACs** copy one per line, for pasting into a list of hosts.

**⋯ in the inspector is the same menu:** the same items, doing the same things, for the card whose ⋯ you clicked (all of the selected cards, if there are several). Pick an item, click elsewhere or press **Esc** to close it; **Esc** closes only the menu, not the selection.

### The inspector (right)

A card's details open in the [inspector](#how-every-tab-is-laid-out), the same panel a device opens in on Subnet Sweep. From 1440 points wide it sits beside the map, 360 wide; on a smaller window (a laptop) it floats over the map's right edge, so the map keeps its size and its zoom: the selected card is kept clear of it, and **Layers**, **Legend** and the zoom controls move beside it. On the smallest windows Layers and Legend go into **More** while it's open. **×** or **Esc** lets the card go (pinned cards stay).

Each selected card gets a section, newest on top. A whole site or role box picked at once can be hundreds of cards: the top 20 get a section, the rest stay lit on the map, and a line at the bottom says how many more are picked.

- **The role and name**, with its address (or what stands for one: *WAN …*, a site's hosts), its zone and tags; **⋯** (the card's right-click menu, see above), the 📌 pin button and **×** at the top.
- **Ping**, **Port Check**, **Traceroute**: a quick check of this device, right here (one term for these, here and on the card menu: *quick checks*). The short result (`4/4 replies · avg 0.34 ms · 0% loss`, `Open: 22, 80, 443 · 12 closed`) shows under **Quick checks**, right below the buttons, and the inspector scrolls to it; click the check's name (or the arrow beside it) for the details, **⟲** to run again, **■** to stop, **×** to clear, or **Open in a tab** for a full run in that tab. Up to three run at once. These spot checks stay with the card but don't go to the Results tab.
- **SNMP** asks this device over SNMP what it is: model, firmware (or software) version, serial, a printer's supplies, the switch port it's on. The reading shows in an **SNMP** section under the buttons (after **Quick checks**) and goes to the Results tab as an **SNMP** run. It's the same read, and the same session-only community, as [Subnet Sweep's](#reading-a-device-over-snmp): a device read in one shows the same in the other.
- **Web** (when the device has 443, 8443 or 80 open) opens its web page in your browser.
- **SSH** (when port 22 is open) and **RDP** (when 3389 is open) connect to the device in the computer's own client, which asks for the log-in; is-alive stores no passwords. On Windows, SSH opens `ssh` (built into Windows 10 and 11) in a console window that stays open when it ends, so a refused connection can be read; RDP opens Remote Desktop Connection (`mstsc`). On Linux, SSH opens in the desktop's terminal (Konsole, Ptyxis, GNOME Terminal and others); RDP uses Remmina or FreeRDP. A button is left out when the computer has no client for it. Hover one to see what it runs.
- **Action items:** the card's own warnings and the findings that name it.
- **Details:** its IP (when the line under its name says something else), MAC and what saw it (sweep, backup, map), then everything the source said about it. Each line shows once. A device that answers the sweep on a second address with the same MAC (an alias, a second IP on one network card) stays one card, and that address's lines start with *Also at 10.0.0.252:*.
- **Open ports**, each with what it's for (`22 ssh`, `443 https`).
- **Note:** the note you wrote on it, with **Edit…** and **Remove**, and where it's kept (see below); **Add note…** starts one. On a card with a note, the note mark beside 📌 at the top brings it into view.
- **Connections:** its uplink and what hangs off it; click one to show that card, **Ctrl+click** to add it to the selection.

**Copy all details**, **Wake** and the rest are in **⋯**. Every value in the inspector can be selected and copied too: right-click it for **Copy**.

With several cards selected, the inspector's header says how many and offers **Trace to WAN** and **Copy all**, and each card has a frame of its own. Drag a card's grip (⠿) to reorder; **×** takes a card out.

### Notes on cards

Write a few lines on a card: where the spare is, who to call before rebooting it, what you changed. **Add note…** on its right-click menu (or ⋯) or in its inspector, **N** with one card selected, or a double-click on a card's note mark opens the editor in the card's inspector. Up to 2,000 characters, several lines; **Save** (**Ctrl+Enter**) keeps it, **Cancel** (**Esc**) leaves it as it was. Starting a note on another card while one is open saves what you typed first, and so does its card leaving the map (a new sweep, a site folded): the note is there when the card comes back. Several cards selected: **Add note to N cards…** writes one note onto each.

A card with a note has a small folded sheet on its top edge, at every zoom, and **Has a note** in the legend. Hovering the card shows the note's first lines; **Search** finds it; **Copy all details** and the exports carry it.

**Redaction works as in Notes**, with the same lists: select a value in the editor and press **Ctrl+R** (or right-click, **Redact**) to hide it wherever it appears, in Notes too; a secret from a backup loaded in Config Export (a Wi-Fi key, an admin password) is caught by itself. What will be hidden is highlighted, with a count (*🔑 1 redacted: by hand*). **Unredact** keeps a value as written, and a value kept in Notes is kept here too. The note is kept as typed only while is-alive runs: saved maps, the notes kept on this computer, copies, exports, the tooltip and the Claude Handoff only ever get the redacted text.

**Where a note is kept**, so it never shows up on another customer's card with the same address (`10.0.0.1` is everywhere):

- **A saved map** keeps its notes in its file, like its other changes: **Update with current** saves them. A value redacted later (by hand, or a backup's secret loaded) is redacted in the file at once, as in `notes.md`; a map opened from a file is kept redacted the same way.
- **An example** keeps them on this computer, with that example. **The blank map** doesn't: it's a start for any site, so its notes last only until is-alive closes or another map starts. Save the map to keep them.
- **The live map** keeps a card's note on this computer by the device's hardware address: its note comes back on any map that shows that device, and on no other card. When a card's address is another device's after a rebuild (another network, or DHCP moved it), the note leaves that card and stays with its own device. A card with no MAC to go by (known only by IP, a randomized address, a shared one such as a router pair's or a firewall HA pair's, a MAC two cards show, this computer) keeps its note only until is-alive closes or another map starts, and a card known only by IP until another sweep starts; its inspector says so. **Save** (bottom right, or Ctrl+S) keeps them all in a saved map.

Notes kept on this computer are in `map-notes.json` beside the settings. The **Claude Handoff** can carry the live map's card notes (*Card notes*, `card-notes.json`; not an example's).

### Layers and findings

**Layers** (top right, or the findings chip) opens the panel on the left, 272 points wide. It lies over the map's left edge rather than squeezing it, so the map keeps its zoom; the toolbar and the legend move beside it. From 1440 points wide it sits flush with the edges; on a smaller window it floats, with a shadow. It's shut when the map opens; **×** shuts it again, and so does **Esc** on a window under 1100 points wide (once no cards are selected: the first Esc lets them go). On a window under 1440 points wide, opening it shuts a card's floating inspector, so the two don't cover the map between them: the cards stay selected and lit, and picking a card (or shutting Layers) opens the inspector again. On a window too small for both side by side, picking a card shuts Layers instead.

- **The map's summary** at the top: what it is and how much it holds.
- **Sites:** each site with a ▾/▸ toggle to collapse or expand it; **Collapse all**, **Expand all**; click a site's name to select its cards and bring it into view. You can also click a site's title on the map.
- **Roles** with counts; click one to fade those cards out.
- **Action items** (the findings), worst first, each marked **high**, **med** or **low**; click one to select the devices it's about. The findings chip in the toolbar opens Layers here.

**Findings** come only from evidence: telnet open, FTP open, management only over plain HTTP, an address answering from two MACs (a duplicate IP), devices on a self-assigned 169.254.x.x address (DHCP didn't answer them: check the DHCP server or scope and the switch port), a client on the address of the gateway, a switch, an access point, a server or other network gear (an address clash, naming both; high on the gateway's), firewall management allowed on a WAN interface, unidentified uplinks, end-of-life models, mixed firmware on one model, devices in the swept range that didn't answer, and more. **More › Copy findings** puts them in a ticket.

**Topology findings** look at how the site is put together, from the configs you opened and what this computer sees:

| Finding | When | What it says |
|---|---|---|
| **Phones outside the voice network** (med) | A voice network is known: a UniFi network, a SonicWall interface or zone, or a Meraki VLAN named *Voice*, *VoIP*, *Phones* or *Telephony*; a `/mapnetwork` zone named for voice; or the voice VLAN the switch port this computer is plugged into announced (**Which port?**), when a config gives that VLAN's subnet. Nothing is said without one | Desk phones (Poly, Yealink, Mitel/Aastra, Avaya, Grandstream, Snom, Fanvil, Obihai, Htek, Sangoma, and Cisco's by name; an HP prefix only when its page says Poly) on another subnet, with their addresses. Likely cause: plugged into a data port, or behind an unmanaged switch, so no voice VLAN tag and no LLDP-MED. Each such card is flagged *Outside the voice VLAN* |
| **Which WAN the LAN leaves by** | The scanner's public address (Host info's WAN), or the first public hop of the last traceroute, matches a firewall's WAN: a SonicWall WAN interface, a Meraki uplink (its address, public address or block) or a UniFi WAN | The firewall's link to the internet is labelled **LAN leaves by X1**, and the firewall and internet cards say which address matched |
| **Leaving by a backup WAN** (med) | The matching WAN is the backup: a Meraki *wan2* when *wan1* isn't active beside it, a UniFi WAN2 set to failover, or a SonicWall WAN after the first (SonicOS's default order; the export doesn't hold the Failover & LB group, so check it there) | The primary may be down, failing or not preferred. The firewall is flagged *Running on backup WAN* |
| **Public address on none of the WANs** (med) | The public address matches no WAN, and every WAN's address is known and public (not on DHCP with no address in the config, not behind the ISP's router) | Traffic leaves by another router or the ISP's gateway, not through the firewall, or this computer uses a VPN or cloud proxy |
| **Wi-Fi outside the firewall** (high) | An access point (UniFi, or a Meraki MR) or a UniFi Wi-Fi network is on a firewall's WAN side (the ISP router's LAN), or on a subnet no firewall interface serves, while others from the same backup are behind it | Its traffic skips the firewall's rules: put it on a firewall VLAN, or confirm the subnet is routed through the firewall. The APs are flagged *Outside the firewall* |

The WAN findings need this computer at the site: a sweep that found the firewall (or a Meraki device, or a matching WAN address). A backup read back at the office compares nothing. A Meraki export isn't drawn on the map, but its VLANs, uplinks and access points feed these findings.

### Example: walking a site with the Acme example

1. Open the **Map** tab, click **More › Examples**, and pick **Acme Distribution: one campus, HA firewalls, dual WAN**.
2. Click the **SonicWall NSA 3700** card. Its inspector shows it's the primary of an HA pair with a high-priority action item (*WAN2 failover not recently tested*), and the line to the internet lights up.
3. Right-click a server card and choose **Select its path to the WAN**: the switch, firewall and internet link it depends on light up. If that switch failed, everything under it would lose its connection.
4. Switch to **Zones** to see the devices grouped by role, then back to **Cluster**.
5. Open **More › Examples** again and pick **Contoso Health: 23 clinics, 81 devices** for a multi-site map in the **Sites** layout. Click a clinic's title to collapse it.
6. **More › Examples › Close the example** goes back to this network's map.

**The accuracy note.** A map built from a sweep and configs is a quick picture, not a survey: a note under the toolbar says so and offers **Claude Handoff…**: make one and Claude draws an accurate map from everything the visit found (the skills that draw it come inside the zip). **Don't show again** hides it for good; **Settings → Show the accuracy note** brings it back.

**Updating.** The map rebuilds by itself as a sweep finds devices and when a file is loaded in Config Export. Rebuilds keep pins, selections, moved cards and quick-check results. A pinned card that's no longer in the data stays, drawn in red with a dashed outline and marked *Not in the latest data*, so you can check it before unpinning it.

---

## 12. Notes

**What it's for:** writing up the visit as you go, in Markdown, saved automatically and kept free of passwords.

### Writing

Everything is in one row above the notes:

- **Outline** shows or hides the outline on the left (below). It's open on a window 1440 points wide or more, and folded on a smaller one until you open it.
- **Edit / Split / Preview**: the editor only (default), the editor and the formatted preview side by side, or the preview only. In Split, drag the divider (double-click it for half and half). Split needs a window 1100 points wide or more (and room beside the outline): on a smaller one it's greyed, and Notes shows Edit until the window is wide enough again. The preview uses the app's own font, as the Site report and a saved web page do; code stays monospace.
- **B**, ***I*** and **</>** (code) format the selection (**Ctrl+B**, **Ctrl+I**, **Ctrl+E**). **H ▾** makes the line a heading, level 1 to 3, or plain text again (**Ctrl+Alt+1**, **2**, **3**, **0**). **•** starts a bullet and **☐** a task box you can tick in the preview.
- **Insert ▾** holds the rest:
  - **Time**: the date and time with the time zone and where this computer's clock syncs from (useful when comparing with device logs).
  - **Host info**: this computer's name, domain, LAN, MAC, gateway and WAN, and its DHCP server, lease (obtained and expires, on a DHCP address), DNS servers and DNS suffix once they've been read (on start with the public-IP lookup on, on **Refresh** or by a full scan).
  - **Photo or file…** (**Ctrl+O**): see *Getting it out* and *Photos* below.
  - **Link** (**Ctrl+K**): makes the selection a link, `[text](https://)` with the cursor in the address; a selected address becomes `[](address)` with the cursor on the text.
  - **Table**: a table to fill in (`| Device | IP | Note |`), which Preview draws as a grid.
  - **Numbered list**, **Quote**, **Strikethrough** and **Horizontal rule**.
- **☺** opens the emoji menu, grouped into Status, People, Notes and Tech (a server rack, Wi-Fi, network, firewall, printer, camera, disk and more). Hover an emoji to see what it's for and its shortcode (`:white_check_mark:`, `:fire:`, `:wireless:`); typing the shortcode works too, and Preview draws it as the emoji. The server rack is the file cabinet emoji (🗄, `:file_cabinet:`): Unicode has no server, so other apps show a cabinet.
- **Redact** (see *Redaction* below).
- On the right: when the notes were last saved (or **Not saved** with **Save**, with Autosave off), how much is redacted (*🔑 2 redacted*: click it to highlight them in the editor or stop), and **File ▾** (below). When the row has no room for them, they move to a row of their own under it.
- **Undo** and **redo**: **Ctrl+Z** and **Ctrl+Y** (or **Ctrl+Shift+Z**).
- **Lists continue**: press **Enter** at the end of a list item and the next one starts; Enter on an empty item ends the list.
- **The font and size** are in [Settings](#17-settings-and-themes) under **Notes**: Sans, Mono, and the log-friendly monospace fonts this computer already has; 8 to 32 points.

### The outline

**Outline** opens a panel on the left with:

- **Headings**, indented by level. Click one to go to it in the editor, with its line selected (from Preview, Notes switches to Split).
- **Tasks**: how many are open and done, with a bar.
- **Redacted**: what's hidden, **Highlight in the editor**, and **By hand (n)**: the values you redacted or kept by hand, each with × to undo.
- The word and line count.

**×** closes it; **Outline** opens it again.

**Emoji styles.** Emoji are drawn a size up in one of four styles: **Match theme** (monochrome; neon in the Miami and RGB themes), **Monochrome**, **Colour** (each emoji in its own colour: faces yellow, ✅ green, ❌ red) and **Miami neon**. The **Style** row at the top of the emoji menu offers **Same as app** (follows Settings), **Monochrome**, **Colour** and **Miami neon**, for the emoji you insert from then on (with emoji selected, it restyles those too), so one note can mix styles. Emoji inserted in a style of their own keep it. Emoji inserted with **Same as app** follow the **Emoji** setting in Settings, so with *Match theme* they change with the theme.

### Find and replace

**Ctrl+F** opens **Find** above the notes (with the selected words, if any); **Ctrl+H** opens it with **Replace**. Every match is tinted and the selected one stronger, with *3 of 12* beside the field. **Enter** goes to the next, **Shift+Enter** (or **↑**) to the one before, and the editor scrolls to it and selects it, so **Ctrl+R** can redact it at once. **Aa** matches case. **Replace** swaps the selected match and moves to the next; **Replace all** swaps every one. **Esc** or **×** closes it.

### Getting it out

**File ▾** (right end of the toolbar):

| Item | What it does |
|---|---|
| **Save** (**Ctrl+S**) | With Autosave off: save the notes now |
| **Save as Markdown… / plain text… / web page…** | Save a copy, redacted, dated `notes-<date>`: **Markdown** as written (**Ctrl+Shift+S**); **plain text** with the marks taken out, headings underlined and tables lined up, for a ticket or an email; **web page** formatted, photos included, to send or to print as PDF from the browser. Nothing in the notes becomes code in the page: every character is escaped, and only `http`, `https` and `mailto` links stay links |
| **Copy** | Copy the notes, redacted, each photo as its *Photo N* marker: for a ticket or a chat |
| **Copy with photos** | When the notes have photos: copy them redacted, as Markdown with each photo in full (much longer) |
| **Raw copy** | Copy them exactly as written, secrets included (click twice) |
| **Open…** (**Ctrl+O**) | Open notes (`.md` or `.txt`, up to 5 MB): **Replace the notes** with them, **Add at the end**, or **Read only**. Add a photo (below). Or open a config file or log in a read-only tab beside Notes, with line numbers. A file opened to read is never saved, redacted or bundled |
| **Autosave** | On or off (below) |
| **Clear** | Empty the notes (click twice) |

**Dropping files on Notes:** a photo (PNG, JPEG, WebP) or notes (`.md`, `.txt`) dropped on the Notes tab is taken as **Open…** takes it: the photo goes in at the end, and notes ask **Replace the notes**, **Add at the end** or **Read only** (one file at a time, when several are dropped). Anything else dropped here (a backup, an export, a map) goes to [Config Export](#10-config-export); see [Dropping files](#dropping-files).

**Autosave** (on by default): the notes save themselves, redacted, half a second after each change to the open site's folder (see [Sites](#sites) and [Settings](#17-settings-and-themes)), and are there next time you open the app; each site has its own. Untick it (**File ▾ › Autosave**) to save only when you choose: the toolbar then says **Not saved** after a change, with **Save** beside it (or press **Ctrl+S** anywhere on the Notes tab). Closing is-alive with changes not saved asks first, as it does for a saved map with changes: **Save**, **Don't save** or **Cancel**. The choice is remembered. If a save fails (a full disk, a read-only folder), the notes say why, the toolbar says **Not saved** with **Save** to try again, and closing or switching site asks first, autosave on or off; a site switch whose notes can't be saved stays on the site. Every file is written whole or not at all, so a power cut mid-save leaves the last good copy.

### Photos

**Insert ▾ › Photo or file…** (or **File ▾ › Open…**, **Ctrl+O**, or dropping it on the Notes tab) takes a photo (PNG, JPEG or WebP, up to 20 MB): a rack, a label, a patch panel. It's added at the end of the notes, and Notes shows it: from Edit it switches to **Split** (or **Preview** on a window too small for Split); in Split or Preview it stays. The photo is shrunk to fit 1600 × 1200 and saved as JPEG, which leaves out its metadata (camera, place, time) and keeps a photo to a few hundred KB, and it's kept inside the notes: autosave, **Copy with photos**, **Save as** (Markdown and the web page; plain text says *[Photo]*) and the Claude Handoff carry it along. **Copy** gives its *Photo N* marker instead. Photos don't count against the notes' 1,000,000 characters of text; they have 32 MB of their own (dozens of photos), and one that would go past it is refused with a message saying so. Notes from before keep their PNG photos.

- In the editor a photo is one short line, `![Photo 1](attachment:is-alive-photo-1)`. Move the line to move the photo; delete it to take the photo out. **Split** and **Preview** draw the picture.
- Saved Markdown, and **Copy with photos**, hold the picture itself (a `data:image/png` link). Most Markdown viewers show it; some block pictures of this kind.
- A photo that would take the notes past their size limit is refused.
- **Photos aren't redacted.** Check what's in the picture (names, screens, labels with passwords) before you share the notes.

### Redaction

Notes never get scanned and mangled: only what you mark, and the secrets of the configs you've opened, are hidden.

- **By hand:** select a password (or anything private) and click **Redact** (**Ctrl+R**). It's hidden there and everywhere else it appears, as a `[🔑 REDACTED: …]` marker. With the cursor on a redacted value, the button becomes **Unredact**. **By hand (n)** in the outline lists them, with × to undo.
- **From configs:** every password, pre-shared key and secret that Config Export removed from a loaded backup or export is held in memory and hidden wherever it appears in Notes, so the staff Wi-Fi password can't slip into a note you send. They stay hidden until is-alive closes, even after the file is closed or the map cleared.

Autosave, **Copy**, **Save as** and the Claude Handoff all get the redacted text. Only **Raw copy** gives the original, and only until is-alive closes: what's saved holds the marker, so after a restart what you redacted by hand is gone (hover **Redact** or *🔑 n redacted* for the same reminder).

Right-click in the editor for Cut, Copy, Paste, Select all, Redact/Unredact and the formatting. In **Split** and **Preview**, the formatted text can be selected: right-click it for **Copy selected text** (when you right-click what you selected) or **Copy all** (the notes as Markdown, with what's redacted kept redacted and each photo as its marker).

### Example: a visit write-up

```markdown
## Site visit: Harbor Dental, front office

**Reported:** phones drop calls in the afternoon ☎️

- [x] Full scan from the front desk PC
- [x] Speed test: bufferbloat **C** while the backup runs 🔥
- [ ] Enable SQM on the firewall, shaped to 90% of the line
- [ ] Re-test after 3 pm ⏰

Guest Wi-Fi password: Sunny-Harbor-2026
```

Select `Sunny-Harbor-2026` and press **Ctrl+R**: the line becomes `Guest Wi-Fi password: [🔑 REDACTED: …]` in every copy and save, and the status row shows what's hidden.

---

## 13. Speed Test

**What it's for:** measuring the line's speed and, more importantly for phones and video calls, how latency, jitter and loss behave when the line is busy.

### Controls

| Control | What it does |
|---|---|
| **Server** | **Cloudflare / Download / Upload**, with **▶ Start** right after it (Start stays put whichever you pick; hover each choice for its full name). **Download** (default) downloads a file: Cloudflare's 25 MB test file, or any large file's direct link. **Cloudflare** is Cloudflare's full test (speed.cloudflare.com), download and upload, and it names the data centre and ISP. **Upload** posts data to a URL that accepts and discards it, such as your own server or a LibreSpeed server's `…/backend/empty.php` |
| **The link** | (Download and Upload) The file's or upload URL's address, after **▶ Start**, or on a row of its own under the choice on a narrow window. Enter in it starts the test |
| **Servers ▾** | Beside the link: free public test servers by region (US East, Central, West, Canada, Europe) from Cloudflare, Hetzner, Vultr, OVH, ThinkBroadband and LibreSpeed hosts. Picking one fills in the link; the one in use is highlighted, and hovering **Servers ▾** names it |
| **Duration** | Seconds per direction (5–60, default 10) |
| **Streams** | Parallel connections (1–16, default 4; 4 suits most lines) |
| **Download / Upload** | Which directions to test (a file can only be downloaded; an upload URL only uploaded) |

A test runs in three phases: 40 latency probes with the line idle, then the download, then the upload, measuring latency the whole time. The first part of each transfer (1 to 3 seconds of the connection getting up to speed) is left out of the result. With **Download** or **Upload**, latency is measured to `1.1.1.1`, so it reads your line rather than the path to that server.

**The test fills the line while it runs.** On a gigabit line that's over 1 GB each way: mind metered or mobile connections, and warn anyone on a call.

### Reading the result

| Figure | Meaning | Good for calls |
|---|---|---|
| **Download / Upload** | Throughput in Mbps, and how much was moved | Enough for the site's users |
| **Latency** | Round-trip time with the line idle; *loaded* is while it's busy | Under 150 ms |
| **Jitter** | How much latency varies from one reply to the next | Under 30 ms |
| **Loss** | Replies that never came back | Under 1% |
| **VoIP MOS** | A call-quality score from latency, jitter and loss (simplified ITU-T G.107 E-model): 4.34+ Excellent, 4.03 Good, 3.6 Fair, 3.1 Poor, below that Bad | 4.0 or more |
| **Bufferbloat** | How much latency rises under load, graded A+ to F (below) | A or A+ |

A line above the figures says where the test ran (with **Cloudflare**, the data centre and the ISP) and how latency was measured (*latency by ICMP to 1.1.1.1*). The table under the graphs gives every figure per phase (Idle, Download, Upload), with **Added** (latency added under load) and **MOS**. Below it, the findings say in plain words what's over target.

### Bufferbloat grades

Bufferbloat is latency that rises when the line is busy, because a router or modem queues too much data. The speed looks fine, but calls break up whenever someone uploads a file or a backup runs.

| Grade | Latency added under load | What it means |
|---|---|---|
| **A+** | under 5 ms | Excellent: no effect on calls |
| **A** | under 30 ms | Good |
| **B** | 30–60 ms | Noticeable on calls when the line is full |
| **C** | 60–200 ms | Calls break up whenever someone fills the line |
| **D** | 200–400 ms | Calls and video unusable under load |
| **F** | 400 ms or more | Severe |

**B or worse gets a finding.** The fix is smart queue management (SQM, also called fq_codel or CAKE) or bandwidth management on the firewall, shaped just below the line's real speed so the queue stays in the firewall, where it's managed.

### Example: why do calls drop in the afternoon?

A run at a dental office where calls drop in the afternoon measured:

- **Download 575 Mbps**: plenty of speed.
- **Latency 27.6 ms** idle, **loaded 97.8 ms**: **+70.2 ms under load**, so **Bufferbloat C**.
- **Jitter 0.44 ms** idle, **65.8 ms** while downloading: over the 30 ms target, so it's called out in red.
- **VoIP MOS 4.39** (Excellent) idle, **4.07** (Good) loaded.

Reading it: the line is fast, and calls are fine while it's quiet. The moment something fills it (an afternoon cloud backup, say), latency jumps by 70 ms and jitter by 65 ms, and calls start to break up. More bandwidth won't fix that; enabling SQM on the firewall, shaped to about 90% of the measured speed, will. Run the test again afterwards: the grade should be A or A+.

### Common problems

- **A direction fails with a 403, or the test is blocked** (an upload the server refused every time is a failure with the server's answer, not a speed): web filters (SonicWall Content Filtering, DNS filtering) often block speed test sites, and Cloudflare limits back-to-back tests. Pick **Download** and another nearby server from **Servers ▾**, or wait a minute.
- **"ICMP got no replies, so latency was measured with TCP connects to port 443"**: ping is blocked on the way; the test carried on with TCP, where loss is less reliable.
- **"IPv6 to … didn't connect, so the test ran over IPv4"**: this network's IPv6 looks broken: it hands out IPv6 addresses but can't route IPv6. Worth fixing (devices will be slow to connect elsewhere too), and the test carries on over IPv4.
- **A link to a download page rather than the file**: the test says so. Use the file's direct link.

**CSV columns:** server, ip, phase (idle/download/upload), mbps, mb, seconds, streams, probe, probes, lost, latency_avg_ms, latency_min_ms, latency_max_ms, jitter_ms, loss_pct, added_ms, mos.

---

## 14. Subnet Calc

**What it's for:** working out subnets without pen and paper: what a block holds, whether an address is in it, how to split it, and which blocks cover a range. It works offline.

### Controls

| Control | What it does |
|---|---|
| **Subnet** | A block (`10.0.0.0/22`), an address with a netmask (`10.0.0.5 255.255.252.0`) or an ACL wildcard (`10.0.0.5 0.0.3.255`), an IPv6 block (`2001:db8::/48`), or a range (`10.0.0.5-10.0.1.20`); hover the box for the forms it takes. It starts with this computer's subnet. What it can't read is said in red under it |
| **This network** | Put this computer's subnet back in the box |
| **Check address** | Is this address inside the block, and which number is it? |
| **Split into** | Split the block into smaller ones of this size; **Copy list** copies them one per line |
| **Sweep** | Send the block or range to [Subnet Sweep](#7-subnet-sweep) and start it (IPv4, up to 65,536 addresses) |
| **Copy / Save…** | The block's details as text |

**The status row** names the block and how many usable hosts it has (*192.0.2.0/24 · 254 usable*), or the range and the blocks that cover it (*10.0.0.0 - 10.0.0.5 · 6 addresses in 2 CIDR blocks*).

**The details:** Address, Block, Type (private, public, CGNAT, link-local, loopback, multicast…), Netmask, Wildcard, Mask in binary, Network, Broadcast, First host, Last host, Addresses, Usable hosts, and the Previous and Next blocks of the same size. Click any value to copy it.

### Example: splitting a /24 for VLANs

A site has `192.168.10.0/24` and needs four VLANs of equal size.

1. Type `192.168.10.0/24` in **Subnet**.
2. Set **Split into** to `/26`. It says *4 blocks of 64 addresses (62 usable each)* and lists them:

   | # | Block | First host | Last host | Broadcast |
   |---|---|---|---|---|
   | 1 | 192.168.10.0/26 | 192.168.10.1 | 192.168.10.62 | 192.168.10.63 |
   | 2 | 192.168.10.64/26 | 192.168.10.65 | 192.168.10.126 | 192.168.10.127 |
   | 3 | 192.168.10.128/26 | 192.168.10.129 | 192.168.10.190 | 192.168.10.191 |
   | 4 | 192.168.10.192/26 | 192.168.10.193 | 192.168.10.254 | 192.168.10.255 |

3. Type `192.168.10.77` in **Check address**: *✔ Inside 192.168.10.0/24 (address #77)*. In the split list, it falls in block 2.

Each VLAN gets one block; its gateway is usually the first host (`.1`, `.65`, `.129`, `.193`), and every VLAN's devices need the mask `255.255.255.192`.

### Example: a firewall rule for a range

A rule must cover `10.0.0.5` to `10.0.1.20`, but the firewall only takes CIDR blocks. Type `10.0.0.5-10.0.1.20`: the fewest blocks that cover it exactly are listed (`10.0.0.5/32`, `10.0.0.6/31`, `10.0.0.8/29`, … `10.0.1.20/32`), ready to copy into an address group.

---

## 15. Domain join

**What it's for:** saying at a glance how this computer is joined, and to which domain: Active Directory, Microsoft Entra ID (Azure AD), both (hybrid), only registered with a work account, or nothing (a workgroup). On Windows it asks `dsregcmd /status`, as you would at a prompt; on Linux it asks realmd (`realm list`). It looks only at this computer; dsregcmd's own diagnostics may contact the domain.

It's checked once when is-alive opens, and the answer is in the status bar as **Domain …** (see [The status bar](#the-status-bar-bottom)). Click it to open this tab.

The tab has two halves, picked at its top: **This computer** (the rest of this chapter up to *Other computers*) and **Other computers**, which asks computers you name whether they're in an Active Directory domain.

### Controls

| Control | What it does |
|---|---|
| **▶ Check** | Ask again, and log the answer to [Results](#16-results) as a **Domain join** run. The check on start and the status bar's **Refresh** aren't logged |
| **Everything** | Show every field the tool printed, the signed-in account and diagnostics among them. Off: only the fields that say how it's joined and whether that works, which is what Results keeps |
| **Copy / Save…** | What's on screen as text: the Results summary, or with **Everything** on, the tool's output as printed |

### What it shows

The verdict in bold under the controls, then the names it found, then the fields by the section the tool printed them in.

| Verdict | Meaning | The status bar says |
|---|---|---|
| **Hybrid joined: Active Directory and Entra ID** | `DomainJoined` and `AzureAdJoined` are both YES | **Domain corp.example.com + Entra** |
| **Joined to Active Directory** | `DomainJoined` is YES (on Linux: realmd says it's a member) | **Domain corp.example.com** |
| **Joined to Entra ID** | `AzureAdJoined` is YES, `DomainJoined` NO | **Domain Entra · tenant name** |
| **Not joined; a work account is registered** | Only `WorkplaceJoined` is YES (Entra registered: a personal device with a work account) | **Domain none (registered)** |
| **Not joined to a domain (workgroup)** | All NO; on Linux, realmd lists no domain it's a member of | **Domain none** |
| **Couldn't tell** | dsregcmd didn't answer, or realmd isn't installed; the reason is shown in amber | **Domain unknown** |

| Name | Where it comes from |
|---|---|
| **AD domain** | The domain's DNS name: from dsregcmd's **Device Name** (`PC01.corp.example.com`), else this computer's primary DNS suffix; on Linux realmd's `domain-name` |
| **Short name** | The domain's NetBIOS name (dsregcmd's `DomainName`, `CORP`) |
| **Entra tenant** | dsregcmd's `TenantName` |
| **Asked** | `dsregcmd /status` or `realm list` |

The fields that matter most when a join is broken: **DeviceAuthStatus** (*SUCCESS* when the device can prove itself to Entra ID), **AzureAdPrt** (*YES* when the user has a Primary Refresh Token, needed for single sign-on to Microsoft 365), **TpmProtected**, **MdmUrl** (set when the device is enrolled in Intune or another MDM), and the diagnostic tests **DRS Discovery Test**, **AD Connectivity Test** and **DC Test**. YES and SUCCESS are shown in green, NO dimmed.

**In Results**, a Domain join run reads like *hybrid · corp.example.com*. It keeps the verdict, the domain and the fields above, not the signed-in account's name, so a Claude Handoff or Site report doesn't carry it. **Compare** matches fields by name, so a join that broke since the last visit shows as a change (`AzureAdPrt` YES → NO).

**On Linux**, only a join made through realmd (`realm join`, used by sssd) is seen. A computer joined with winbind or set up by hand reads as *Couldn't tell* when realmd isn't installed, or as a workgroup when it is.

### Example: is this laptop on the client's domain?

1. Click **Domain** in the status bar (or open **Domain join** in the nav).
2. It reads *Hybrid joined: Active Directory and Entra ID*, **AD domain** `corp.example.com`, **Entra tenant** *Example Ltd*.
3. **AzureAdPrt** reads NO, and the user is asked to sign in to Outlook again and again. That's the missing Primary Refresh Token: sign out of Windows and back in while the computer can reach a domain controller, then **▶ Check** again.

### Other computers

**What it's for:** finding out, from your own laptop and without an account, whether a PC or server is joined to the client's Active Directory domain, and what it calls itself.

| Control | What it does |
|---|---|
| **Computers** | One computer or several, by name or address, separated by commas or spaces: `pc-01, 10.0.0.7`. 32 at most. A range or a subnet (`10.0.0.0/24`, `10.0.0.1-20`) is refused: this asks the computers you name, never a network |
| **▶ Start** / **■ Stop** | Ask them, eight at a time (or press Enter); stop a run |
| **Copy** / **Save…** | The answers, a line each |

**How it asks.** It starts a sign-in on SMB (port 445) and stops at the server's first reply. That reply, an NTLM challenge, names the computer and its domain before any user name or password is asked for, and is-alive sends neither: no account is tried, so nothing can be locked out. If 445 is shut it does the same on RDP (3389), which works when the computer takes Network Level Authentication (the default on Windows).

| Column | What it shows |
|---|---|
| **Asked** | What you typed |
| **Computer** | Its own short (NetBIOS) name |
| **Domain** | Its domain's short name; its own name again when it's in none |
| **DNS domain** | Its domain's DNS name (`corp.example.com`) |
| **Verdict** | See below; hover it for why, and for what each port said |
| **Port** | 445 or 3389: the one that answered with names |

| Verdict | Meaning |
|---|---|
| **AD: corp.example.com** (green) | Its reply names a domain that isn't itself, with a DNS name: a member of that domain, or one of its domain controllers |
| **Not AD-joined (Entra not checked)** | It names no domain but itself. It may still be joined to Entra ID: that shows only to someone signed in, so is-alive never calls it a workgroup machine as a fact |
| **Answers, but doesn't say** (amber) | A port answered, but not with names: SMB 1 only, NTLM turned off there, RDP without Network Level Authentication, or a name that didn't resolve. The hover says which |
| **No answer on 445 or 3389** | Both shut or filtered: off, firewalled (Windows blocks both from other subnets by default), or not a Windows computer |

**From the Map or a sweep.** Right-click a card, **Open in a tab › Domain join**, or **Domain join** among a Subnet Sweep row's actions, puts that address in the box and opens this view. It never starts by itself, and it is never part of a sweep or a Full scan.

**In Results**, the run is **Domain join (others)** and reads like *2 of 5 in Active Directory*, with a row per computer.

**Who sees it.** The computer asked logs a sign-in that was started and not finished (as anything browsing to it would cause), from your laptop's address. A domain's security monitoring may count several of those in a row; ask before running it across a client's servers.

---

## 16. Results

**What it's for:** everything you ran at this site in one place, with start and end times, to copy into a ticket or export for a report.

Every finished run from every tab is logged here (Full scan runs too), and so is each **SNMP** read from an inspector: one row per value read, its list line the device's name and model, or *no answer*. The community it used is never in it. Each [MTU](#path-mtu-to-a-host-mtu) run from Ping is a **Path MTU** run, its list line the largest packet through (*1420 B through*) or *black hole above 1380 B*. Each [Which port am I on?](#which-port-am-i-on) attempt is a **Switch port** run: the switch, port and VLANs it heard (its list line *Gi1/0/12 on sw-example-01*), or *nothing heard*, *can't listen*, *no wired link* with the reason.

Before the first run, the list says *No runs yet.*, and **Full scan** beside it takes a first look at the network to fill it.

**The list** on the left has every run, newest first, under the day it ran (**Today**, then earlier dates), with what's still going at the top under **Running**. Each row has the tool, its target and the time, and a few words on what it found: *2 open of 14 checked*, *37 alive*, *Down 412 · up 38 Mbps*, *1 failed · 2 warnings*, or a ping's totals. Click a run to open it beside the list. The newest opens by itself, and after a **Full scan** its first run does.

**The run** shows the tool and its target, when it started and ended (to the second) and how long it took, then one row of buttons (it wraps on a narrow window): what you can do with the run on the left, **Copy**, **Save…** and **Export ▾** on the right, **Remove** apart at the end. **Run again**, **On map** and **Compare ▾** show only where they apply. Under them:

| Button | What it does |
|---|---|
| **Run again** | The same tool on the same target, with its tab's settings as they are now (a ping sends 4); the new run opens here as it goes. Not for DNS Lookup, whose record type and resolver a rerun wouldn't repeat. Greyed out, saying why when you hover it, where a rerun wouldn't repeat the run: a Wake (it would only ping), a TCP ping (it sends ICMP), a Port Check of other ports than **Common** (it checks Common); and while that tool is running (stop the run first: what it found goes to Results), the same for a test started from the inspector or a Map card |
| **On map** | Select its target on the Map, when the target is an address. Greyed out, saying *Not on the map*, when the live map has no card at that address |
| **Copy / Save…** | This run as text. In **Table**, **Copy** copies the table instead, tab-separated with its headings, to paste into a spreadsheet |
| **Export ▾** | This run as **CSV**, **JSON**, **Markdown** or **HTML** |
| **Compare ▾** | The other runs of the same tool, those of the same target first; pick one to see what changed between them (below). Not shown when the tool has no other run |
| **Remove** | Take this run out of Results (click twice; it reads **Remove: sure?** after the first). With **Keep with site** on, it goes from the saved copy too. The next newest run opens in its place |
| **Output / Table / Compare** | The output as the tool printed it, the run's data as a table (the columns its CSV has, headed in words: *RTT (ms)*, *Open ports*), or the comparison. Shown when there's more than one to pick |
| **Wrap** | Beside them, for the output: long lines wrap to the width (on by default). Off, each line stays whole, for output in columns, and the view scrolls sideways |
| **Scan Wi-Fi** | Only on a Network checks run that looked at Wi-Fi: has the Wi-Fi adapter scan now and logs the access points it hears as a **Wi-Fi scan** run ([Full scan](#full-scan) says more). Faint while any test runs (an inspector's SNMP read too), since the scan would disturb it |

**Compare** sets the earlier run as *before* and the later as *after*, and lists what's **New** (green), **Gone** (red) and **Changed** (amber), with **Stop comparing** to go back. Rows are matched by what they're about, and timing noise isn't counted as a change:

| Tool | Matched by | A change is |
|---|---|---|
| Subnet Sweep | IP | its MAC, vendor, name or open ports |
| Port Check | IP and port | its state, service or certificate |
| Traceroute | hop | its address or name |
| DNS Lookup | the answer itself | an answer new or gone |
| Domain Health | section and check | its status or text |
| Domain join | the field's section and name | its value (`AzureAdPrt` YES → NO) |
| Domain join (others) | the computer asked | its verdict, name or DNS domain |
| SNMP | the device, and the value's section and name | the value (a new serial, firmware, a toner level; uptime changes every read) |
| Switch port | the field (switch, port, VLAN …) | its value: plugged in somewhere else |
| Wi-Fi scan | the access point's BSSID | its network name or channel (signal changes every time, so it isn't counted) |
| Speed Test | phase | its speed, latency, jitter, loss or MOS, with how much it moved (*412 → 380 (−32)*). |
| Ping | | replies, loss and Avg / Min / Max side by side, with the difference |

Only a measurement (a speed, a time, a loss) says how much it moved; a number that names something, such as a VLAN, just shows before → after. Runs with no table compare their lines. **Copy** copies the comparison while it's on screen. A sweep from the last visit (kept with the site) against today's says at a glance which devices are new, gone or renamed.

At the top of the list:

| Control | What it does |
|---|---|
| **Filter** | Show only runs whose tool name or output contains this text (`FAIL`, `443`, `timeout`, a hostname). × clears it |
| **All runs ▾ › Copy all / Save all…** | Every run listed, as text |
| **All runs ▾ › Export ▾** | Every run listed, as **CSV**, **JSON**, **Markdown** or **HTML** |
| **All runs ▾ › Keep with site** | Save Results in the open site's folder (on by default), so they're there the next time the site opens. Off: in memory only, gone when is-alive closes, and the site's saved runs are taken off disk (they stay on screen until you close). In Scratch it reads **Keep for a day**: the same setting, keeping Scratch's runs for 24 hours |
| **All runs ▾ › Clear all** | Empty the log (click twice: the menu stays open and the button reads **Clear all: sure?** for three seconds); with **Keep with site** on, the saved copy too. Runs still going stay under **Running** and are logged when they finish |

Copy, Save and Export always follow the filter, so filter to one customer's hosts and export just those. For the whole visit on one page (map, findings, devices and notes, with these runs if you choose), use the [Site report](#site-report).

**CSV** uses each tool's own columns, one row per result, with the run's start time first, so repeated runs stack and filter cleanly in Excel. Exporting several tools at once gives one CSV with a `tool` column. **HTML** gives a report you can attach or print.

**Where it's kept.** At a site, with **Keep with site** on, in the site's `results.json`, readable by your user account only, and written as each run finishes. In Scratch, in `results.json` in your profile folder, for 24 hours from each run. With it off, in memory only: export what you need before closing. Either way the newest 500 runs (or 8 MB, tables included) are kept and older ones dropped, and the list says how many. A `results.json` that can't be read (cut short, damaged, from a newer version) is never written over: it's kept beside it as `results.bad.json`, a message says so, and a new list starts.

### Example: a report for the ticket

1. After a Full scan and a few tests, open **Results**.
2. Type `FAIL` in **Filter** to see only runs that found a failure, or a hostname to see everything about one device.
3. **All runs ▾ › Export ▾ → HTML**, save, and attach it to the ticket.

---

## 17. Settings and themes

Click **Settings** at the foot of the nav to open it (its row stays lit while it's open; **×**, Esc or a click outside closes it). Changes apply at once and are remembered. In a small window, scroll it for the rest. What the app does comes first (**Files**, **Network**, **Notes**, **Map**), then how it looks (**Theme**, **Emoji**, **Animate**).

### Files

Where saved files go. Every **Save…**, **Export**, **Save as**, the [Site report](#site-report) and the Claude Handoff open the system's Save dialog; you can always pick another folder there.

| Setting | What it does |
|---|---|
| **Save to** | The folder that dialog starts in. Until one is chosen, the first **Save…** of a session asks for it (*Choose the folder is-alive saves to*) before its Save dialog, and keeps it; cancel, and that save goes ahead where the system says and the next session asks again. **Choose folder…** picks it here; **Reset** forgets it, so the next Save… asks again. A folder that isn't there (an unplugged drive) is shown in amber, and saves start where the system says until it's back |
| **A folder for each site** | Inside it, a folder named after the open site, made on the first save, so each client's files stay together (a save you cancel leaves no empty folder behind). Scratch saves straight into the folder |

### Network

- **Look up the public IP on start** (on by default): one DNS query to OpenDNS when the app opens, for the WAN address in the status bar. Off, nothing leaves the computer until you run something.
- **Check for updates on start** (on by default): one request to GitHub for the latest version. **Check now** checks at any time and says if you're up to date or why it couldn't check.

### Notes

- **Font**: the notes' text size (8 to 32 points) and font: Sans, Mono, and the log-friendly monospace fonts this computer already has (Consolas, Cascadia Mono, DejaVu Sans Mono…). The editor uses it; the preview keeps the app's own font at that size.

### Map

- **Show the accuracy note**: brings back the note under the Map's toolbar if you closed it.

### Theme

The themes to work in come first; the four showpieces are folded under **More themes** (open while one of them is picked).

| Theme | Look |
|---|---|
| **Dark** (default) | Graphite and blue: the one the app is designed in |
| **Slate** | Soft blue-grey, easy on the eyes |
| **Blueprint** | White lines on drafting blue |
| **Light** | For bright rooms and screenshots in tickets |
| **Paper** | Warm light, like a printed site map |
| **High contrast** | Black and white, bright colours |
| *More themes:* **Phosphor** | Green-screen terminal |
| **RGB** | Neon on black, with a rainbow line under the tabs |
| **Scanner** | Gloss black, red and amber like a car's dashboard at night, with a red light sweeping across and back along the line under the tabs (still in the middle with **Animate** off) |
| **Miami** | Midnight purple, hot pink and teal, over a 16-bit sunset |

The dots beside each name are that theme's Map colours for each role. Every theme has the same controls: buttons, fields and choices are the same shape and at least 28 points tall in each, the one main action of a screen (**Start**, **Full scan**) is filled with the theme's accent, and a choice of views (**ICMP / TCP**, **Edit / Split / Preview**) is one tray with the picked one filled.

**Emoji** sets how emoji are drawn across the app: **Match theme**, **Monochrome**, **Colour** or **Miami neon**. Emoji added in Notes in a style of their own keep it (see [Notes](#12-notes)).

**Animate** (in every theme) lets things move: a tab's content fades in, the nav folds, a panel slides in from its edge, cards glide to their places, the Map tab pulses after a Full scan, dots flow along the Map's lit links, a card's amber **!** pulses three times when the Map shows it, and in Miami the backdrop and the line under the title bar drift (the RGB line too). It all runs as smooth as the screen allows (60 times a second on most laptops, more on a faster screen); only Miami's 16-bit backdrop keeps its own 10 frames a second. Every transition takes one of two lengths, about a tenth or a fifth of a second. Everything pauses while the window isn't in front.

| Animate | Moves |
|---|---|
| **On** (the default) | Always, on battery too |
| **When plugged in** | The battery-saving choice: while the laptop is on its charger. On battery everything holds still, so it lasts longer on site. It checks every half minute; a desktop always counts as plugged in. *On battery now* shows under the choices when that's why nothing moves |
| **Off** | Never: nothing fades, slides or glides (a tab, a panel or a folded nav is just there), the Map tab lights up still instead, a lit path keeps its colours with no dots, and the rest holds still. A running tool's spinner still turns, slowly, so you can see it's working. For when motion bothers you |

### Miami backdrop

Shown only while Miami is the theme picked. Its panels sit over a backdrop: **16-bit sunset scene** (drawn by the app), **Your image…** (a picture of your own with a slow pan; only its location is saved, the picture never leaves the computer), or **None**.

- While **Animate** (above) lets things move, the scene moves at 10 frames a second, paused when the window isn't in front.
- **Glow** adds a soft glow to the bright parts.
- **VHS** plays the scene like a worn video tape (needs a graphics card).

What draws the backdrop (graphics card or processor, and why) goes in `startup.log` (see [Troubleshooting](#21-troubleshooting)), not in Settings.

### MAC vendor table

A line near the bottom of Settings gives the date of the vendor table built into the app, and how many prefixes it holds (*MAC vendor table: 2 Nov 2026 (53438 prefixes)*). It is what names a device's maker from its MAC address in Subnet Sweep and on the Map. The table is checked against the IEEE registry every week and comes with each release; a device from a maker registered since that date shows no vendor.

### Where settings and notes are kept

The bottom of Settings shows the folder. Unless is-alive is portable (below), it is in your profile:

- **Windows:** `%APPDATA%\is-alive` (for example `C:\Users\you\AppData\Roaming\is-alive`)
- **Linux:** `~/.config/is-alive`

It holds `settings` (theme and the choices above, plain text), `notes.md` (your notes, redacted), `startup.log` (how each start opened the window), `maps` (saved maps), `map-notes.json` (notes on the live map's and the examples' cards, redacted) and, if you've unredacted a detected value, `notes-allow.json` (the values you chose to keep, in notes or card notes). Those are Scratch's. Each site has a folder of its own in `sites` (for example `sites/harbor-dental`) with its own `notes.md`, `maps`, `map-notes.json` and `notes-allow.json`, `results.json` (its Results, unless **Keep with site** is off) and `site.json`: its name, when it was made and last opened, and the paths of its configs. The window also reopens at the size you last closed it.

### Portable mode

When a folder named `is-alive-data` sits beside the program (beside `is-alive.exe`, or beside the `.AppImage` file), is-alive keeps everything in it: settings, sites, notes, saved maps, runs and `startup.log`. Nothing is written to the computer's profile. Settings then reads *Portable: everything is kept beside the program, in* and the folder.

- **To turn it on:** close is-alive, make the empty folder `is-alive-data` beside the program, start it again. It starts as new: what was in the profile stays there, untouched. To bring it along, copy the profile folder's contents into `is-alive-data` first.
- **To turn it off:** remove or rename the folder. The next start uses the profile again.
- It's decided as is-alive starts. A folder made or removed while it runs changes nothing until the next start.
- Files you save with **Save…** or **Export** still go where the Save dialog says. Point **Save to** at a folder on the stick to keep those with it as well.
- The stick has to be writable. A read-only one starts, but nothing is remembered.

### Remove everything is-alive saved

At the bottom of Settings, **Remove everything is-alive saved…** is for a client's computer you're done with. It lists what's in the folder (settings, how many sites, Scratch's notes, saved maps and runs, the startup log, and the number of files in all) and asks. **Remove it all and close** deletes every one of them and closes is-alive without writing anything on the way out; the next start is as new. Running portable on a computer where is-alive once ran installed, it offers to remove that run's folder in the profile too (ticked). The system's own recent-files lists (Recent items and Quick Access in Windows, Recent in Linux file managers) can still name files opened or saved with is-alive; the dialog says to clear those in the system's settings.

- In a profile, the `is-alive` folder goes too. In portable mode the `is-alive-data` folder is emptied and stays, so is-alive is still portable there.
- Files you saved elsewhere with **Save…** or **Export** (reports, bundles, exported maps) are yours and stay. So does the program file itself: delete that by hand.
- It can't be undone. If a file can't be removed (open in another program), it says which.

---

## 18. Keyboard and mouse

| Keys | Where | What it does |
|---|---|---|
| **Ctrl+1** … **Ctrl+9** | Anywhere but a dialog | Ping, Port Check, Traceroute, Subnet Sweep, DNS Lookup, Domain Health, Config Export, Map, Notes |
| **Ctrl+0** | Anywhere but a dialog | Results |
| **F1** | Anywhere | Open the manual at the chapter about this tab (same as **Help → This tab**) |
| **Enter** | A tool's field | Start the run |
| **Esc** | A window over the app (Claude Handoff, Site report, the manual, a certificate) | Close it (the top one; once no text box or menu has the Esc) |
| **Esc** | While a tool runs | Stop the run (once no text box, menu, window or floating inspector has it) |
| **Ctrl+C / Ctrl+X / Ctrl+V / Ctrl+A** | Any text box | Copy, cut, paste, select all (also on the right-click menu) |
| **Ctrl+C** | Selected text anywhere | Copy it |
| **Ctrl+B / Ctrl+I / Ctrl+E** | Notes | Bold / italic / code |
| **Ctrl+K** | Notes | Link |
| **Ctrl+Alt+1 / 2 / 3 / 0** | Notes | Heading 1, 2, 3 / plain text |
| **Ctrl+F / Ctrl+H** | Notes | Find / find and replace (**Enter** next, **Shift+Enter** previous, **Esc** closes) |
| **Ctrl+O** | Notes | Open notes, a photo or a file to read |
| **Ctrl+Shift+S** | Notes | Save a copy as Markdown |
| **Ctrl+S** | Notes | Save the notes now (with Autosave off, the only way they're saved) |
| **Ctrl+S** | Map | Save the map: a copy of Live, or a saved map's changes (as **Save** by the zoom controls) |
| **Ctrl+R** | Notes, the Claude Handoff's Known problems, a card's note | Redact the selection, or unredact the value under the cursor |
| **Enter** in a list | Notes | Start the next item (on an empty item, end the list) |
| **Enter** | Map search | Select the first match |
| **Esc** | Map | Clear the selection (pinned cards stay); with none to clear, leave the exploded view; else, on a window under 1100 points wide, shut Layers |
| **E** | Map | Open the map up into the exploded view, or put it back flat |
| **3** | Map | 3D: the opened-up map seen from a point (it opens the map up first), or back to the exploded drawing |
| **[** / **]** | Map, exploded view | Turn the view left / right |
| **Esc** | The inspector, on a window under 1100 points wide (on the Map, under 1440) | Close it |
| **N** | Map, one card selected | Write or edit its note |
| **Ctrl+Enter** / **Esc** | A card's note | Save it / leave it as it was |

On a Mac, **⌘** takes the place of **Ctrl**. Speed Test, Subnet Calc and Domain join have no number shortcut; hover a tool in the title bar or a row in the nav for its shortcut.

| Mouse | Where | What it does |
|---|---|---|
| Drag the background | Map | Pan |
| Scroll / pinch | Map | Zoom |
| Double-click the background | Map | Fit the whole map in the room the open panels leave |
| Double-click a card | Map | Zoom to that card |
| Double-click a card's note mark | Map | Open its note |
| Click a card | Map | Select it and light its path to the internet |
| Ctrl+click or Shift+click a card | Map | Add to or take out of the selection |
| Right-click a card (or ⋯ on it in the inspector) | Map | Pin, add a note, select related cards, collapse its site, copy (for every selected card, if it's one of several) |
| Drag a card | Map | Move it (and the rest of the selection with it) |
| Click a site's title | Map | Collapse or expand the site |
| Click a role box's title (Zones) | Map | Select its cards (Ctrl/Shift+click: add them) |
| Drag a box's title | Map | Move the box with its cards |
| Right-click a box's title | Map | Select its cards, put the box back, Links |
| Right-click | Any text box | Cut, Copy, Paste, Select all |
| Drag across text, then right-click it | Anywhere | Copy selected text |
| Right-click a value | The inspector, the status bar | Copy it whole |
| Right-click a row or a cell | Subnet Sweep, a Results table | Copy its IP, name, MAC or vendor; the cell or the row |
| Drop a file on the window | Map | Open it there: Config Export reads it and the Map redraws (a saved map opens as one) |
| Drop a file on the window | Notes | A photo or notes go into Notes; anything else to Config Export |
| Drop a file on the window | Any other tab | Open it in Config Export |

---

## 19. Claude Handoff

This chapter is about handing the visit to Claude. For a document people read, use the [Site report](#site-report).

is-alive works with two Claude skills: **`/unifidump`**, which reads a UniFi export, and **`/mapnetwork`**, which builds an accurate, interactive network map and findings from everything you collected. **Claude Handoff** (in the nav under **VISIT**, or **Claude Handoff…** in the site menu) gathers it all into one zip, in five steps that each say what they're for: no wiki needed.

### The steps

The steps run across the top of the window: done ones ticked in green, this one lit. Click any to go straight there; **‹ Back** and **Next ›** at the bottom move one at a time. Skip any step you have nothing for. One button at a time is filled in as the one to press: a step's own (**Open files…**, **Sweep**) until it has something, then **Next ›**.

| Step | What's there |
|---|---|
| **1 Site** | How the handoff works, in four lines. **Site name**: the client and building; it names the zip (`<site>.bundle.zip`) and the map, and is filled in from a UniFi backup's site when you open one. **Known problems (optional)**: anything you already know is wrong ("Closet 2 switch flaky"); it goes straight into the map's findings. **Redact** (**Ctrl+R**) works here as in Notes, and an amber line says when the text still looks like it holds a password, an email or a patient's details |
| **2 Configs** | **Open files…** picks UniFi backups, SonicWall and Meraki exports, and last visit's map (`.dc.html`); they open in Config Export and on the Map too. A row for each file open, to tick or untick, and **Last visit's map**: Claude updates it rather than drawing a new one. **Where to get them** says where each kind is downloaded: UniFi under *Settings › System › Backups*, SonicWall under *Device › Settings › Firmware & Settings › Export Configuration*, Meraki as an API export |
| **3 Sweep** | **Ranges**, filled in from Subnet Sweep's **Ranges** (this computer's network until you've set them there; add others with spaces between), and **Sweep** to run a Subnet Sweep from here (**Sweep again** once there's one). Ranges typed here stay as typed; a sweep from here puts them in Subnet Sweep too. A warning says to tell the site's IT contact first: a sweep probes their devices. Rows for **Sweep inventory** and the **Results log** |
| **4 Notes** | **Tech notes** and **Card notes**, each saying what was redacted. They go in as Notes redacts them: what you marked with **Redact**, and the passwords and keys of the configs loaded; nothing else is taken out. When a ticked part still looks like it holds something secret (a password, an email, a card number, a patient's details), an amber line says what, and so does its row on **5 Save**: redact it in Notes or untick the part. **Client devices (phones, laptops)**: **Client names**, what becomes of their names, which are often people's (**anonymized** by default: names replaced with tokens like `client-1a2b3c4d`, made from the MAC so a device reads the same in every file; or **none** or **full**). It covers the UniFi client table (none leaves it out), and the names of phones, laptops and PCs in the sweep inventory and Meraki DHCP reservations: anything the Map wouldn't call network gear, a NAS, a printer or a camera, the gateway aside. And **Draw them on the map** (off: infrastructure only) |
| **5 Save** | **Check and save**: every row, ticked or not, saying what it is or what to do to have one. **Save for Claude…** writes the zip and copies the kickoff prompt; it's greyed out until something is ticked that has something in it |

**What can be included:**

| Item | From | Default |
|---|---|---|
| UniFi backups | Every UniFi backup open in Config Export, each converted again with the handoff's client setting | on when loaded |
| SonicWall exports | Every SonicWall export or report open in Config Export | on when loaded |
| Meraki exports | Every Meraki export open in Config Export, its DHCP reservation names as the handoff's **Client names** says | on when loaded |
| Last visit's map | The `/mapnetwork` map open in Config Export, from an earlier visit: Claude updates it rather than starting over. It goes in as it was opened, so its row starts *Check it: …* when it holds a secret from the configs open now, a value marked in Notes, a key, token, email address or patient detail, and when it names client devices (a phone's or laptop's own name) while **Client names** isn't *full* | on when loaded |
| Sweep inventory | The last finished Subnet Sweep, with phones', laptops' and PCs' names as **Client names** says (the Sweep's own **Export ▾ › Save inventory…** keeps them all) | on when there is one |
| Results log | Every run in Results. Off by default: it can include other clients' hosts and domains, so the row lists its targets for you to check | off |
| Tech notes | The Notes tab, redacted (the row says how much) | off |
| Card notes | The notes on the live map's cards, redacted, each with its card's name, role, IP and MAC (`card-notes.json`) | on when there are any |
| Claude skills | The two skills themselves (about 700 KB), for a Claude that doesn't have them installed | on |

The zip also holds `manifest.json` (what each file is, this computer's LAN, gateway and WAN, and the answers to `/mapnetwork`'s questions) and `prompt.txt`, the kickoff prompt.

**Several of a kind** (two sites' UniFi backups and firewall reports, say) each go in as a file of their own, in the order opened: the first under the usual name, the next numbered.

| Open in Config Export | In the zip |
|---|---|
| One UniFi backup | `unifi.unifidump.json` |
| A second, third… | `unifi-2.unifidump.json`, `unifi-3.unifidump.json` |
| SonicWall exports | `sonicwall.json`, `sonicwall-2.json`, … |
| Meraki exports | `meraki.json`, `meraki-2.json`, … |

`manifest.json` names the file each came from, and the prompt tells Claude to run `/unifidump` on each UniFi export and that each is a separate controller or firewall. Untick a row to leave that file out; the numbers close up, so the first one left in keeps the usual name.

**After saving**, step 5 says the zip's name and lists what to do in Claude, using that name: open a new chat, attach the zip, paste (**Ctrl+V**) and send, then save the map Claude sends back and drop it on the Map tab. **Copy the prompt again** copies it once more. Only sanitized data goes in: raw backups and secrets never do.

### The round trip

1. **On site:** run a Full scan, open the site's UniFi backups and SonicWall or Meraki exports (every controller and firewall the visit covers), take notes. Or do it all from the handoff's steps.
2. **Hand off:** click **Claude Handoff** in the nav, go through the steps and **Save for Claude…**.
3. **In Claude:** start a chat, attach the zip and paste (the prompt is already on the clipboard). It tells Claude to read the manifest, run `/unifidump` on each UniFi export, then `/mapnetwork` with everything else.
4. **Back in is-alive:** open the `.dc.html` map Claude makes: on the Map with **More › Open…** (or drop it on the Map), or in Config Export. The Map redraws it, and a sweep of the same network marks which devices answer. (The zip itself isn't read back: it says so if you open it.)
5. **Next visit:** open that map in step 2 when you make the next handoff. Claude updates the existing map, under its original name, instead of starting again.

**No map from Claude yet?** The Map's **Export ▾ › /mapnetwork map (.dc.html)** saves the map is-alive drew as a `/mapnetwork` page. Open it in step 2 like one Claude made, and Claude builds on it rather than starting from nothing.

---

## 20. Privacy and security

is-alive was built for sites with regulated data (healthcare, finance): it sends as little as possible and keeps secrets out of everything it writes.

- **On start, two requests, both optional:** the public IP (one DNS query to OpenDNS) and the update check (one HTTPS request to GitHub, carrying only the app's version). Turn both off in **Settings → Network** and opening the app sends nothing at all: then the status bar's domain isn't read at start either (on Windows that runs `dsregcmd /status`, which can ask the domain); **Refresh**, Domain join and a Full scan read it.
- **A crash report keeps out what it was handling.** If is-alive ever stops with an error, `startup.log` keeps where it happened and the error's wording, with any long quoted text (a note, a name, a config line) replaced by its length and the rest redacted like notes, since that log is what a bug report attaches.
- **Everything else only when you run it.** No telemetry, no accounts, no analytics. A **Domain Health** run looks up this network's public address (one DNS query to OpenDNS) and asks the blacklists about it with the domain's mail servers, so the lists' operators see it; its MTA-STS and RDAP lookups go over HTTPS only. The manual is built in and opens with no network. Links (Help's online entries, the update link, a card's Web button) open in your own browser; **Report a problem** fills in only the version and the system (Windows or Linux), and sends nothing until you submit the form on GitHub.
- **Which port am I on? only listens.** It sends nothing: it waits on the wired adapter for the switch's own LLDP or CDP announcement, which the switch sends to every port anyway, and parses it with a reader tested against damaged and random frames. On Windows it uses Npcap only if you installed it, never promiscuous; while it listens (65 seconds at most) Npcap lets all multicast frames through to that capture, and drops that when it closes. On Linux it needs the raw-socket capability, or reads what lldpd or systemd-networkd, already running, heard; it never suggests installing or starting lldpd, which would announce this computer to the switch. Port descriptions can hold a person's name (*J. Smith desk*): they go to Results and the Claude Handoff as the switch gave them. Its optional **Ask** sends SNMP to the one switch you type, asking for this computer's MAC only.
- **SNMP only when you ask, to the one device you pick.** The inspector's **SNMP** sends to that device's UDP 161 and nothing else; a sweep and a Full scan never send SNMP. The community you type is kept in memory for the session only: never in settings, Results, the Site report or a Claude Handoff zip.
- **Port Check's VPN probes start a handshake and stop.** On UDP 500, 4500 and 1194 it sends the first packet of an IKEv2 or OpenVPN handshake with random bytes where the keys would go, reads the reply from that host and port only, and goes no further: no login, no pre-shared key, no certificate. Nothing about the VPN is stored beyond the Details line.
- **Configs are sanitized on this computer** before anything is saved or shared, as described in [Config Export](#10-config-export). Notes and Known problems are redacted as described in [Notes](#12-notes).
- **The clipboard:** on Windows, everything the app copies is kept out of clipboard history (Win+V), cloud clipboard sync and clipboard managers; when another program is holding the clipboard, nothing is copied and a message says so, rather than a copy that would land in history. On Linux, the app's copies are marked for clipboard managers (Klipper and others) to leave out of their history. When the app closes, it clears the clipboard if it still holds the app's last copy.
- **At rest** there are only the settings file, `startup.log` (which renderer opened the window), `notes.md` (redacted, with any photos added to it), `map-clients.txt` (the live map's **Clients** choice) and, if you unredacted a detected value, `notes-allow.json` (the values you chose to keep); the notes files are readable only by your user account. Each site's folder holds the same kinds of files, plus `site.json` with the *paths* of its configs: the configs themselves are never copied. A site's folder also holds `results.json`, its Results (hosts, addresses, DNS and port results as the runs showed them), readable only by your user account; **Keep with site** off on the Results tab keeps them in memory only and takes the file away. Scratch's Results go in `results.json` in the profile folder, readable only by your user account, and each run is dropped 24 hours after it started. On Linux and macOS the data folder itself is readable by your user only (mode 700, set at every start), so other accounts can't list the sites in it either. On Windows the profile folder already is; a portable `is-alive-data` folder keeps the permissions of wherever you put it. A config a site remembers on a network share (`\\server\share\…`) isn't opened by itself when the site opens or the app starts: open it from Config Export when you're on that network.
- **Files are treated as untrusted:** only regular files up to 2 GB are read, unpacking and what's parsed are capped, and the readers are tested against damaged and random input. An imported Advanced IP Scanner export is capped at 64 MB and 65,536 rows, and an XML document type (where entity tricks live), nesting deeper than 16 levels or an element with more than 128 attributes is refused before it's parsed.
- **An imported Advanced IP Scanner scan leaves people out:** its logged-on users are never read, and shares and printers are counted, never named, so they can't reach the report, the Map or the Claude Handoff (see [Subnet Sweep](#importing-an-advanced-ip-scanner-scan)).
- **The network is treated as slow or hostile:** a device's web page (Subnet Sweep's web titles) and a TLS handshake (Port Check's certificates) each have a deadline for the whole exchange, not only for each read, so a device that sends a byte at a time can't hold a run or its Stop. An MTA-STS policy longer than a policy can be is refused rather than listed line by line.
- **Nothing it writes can run:** a save keeps the type it offers (a name typed as `notes.bat` saves as `notes.bat.txt`), and CSV cells that start with `=`, `+`, `-` or `@` are escaped so Excel shows a hostile hostname as text instead of running it as a formula.
- **Input is checked:** every field limits how much it takes (255 characters for most fields, 2,048 for a link, 1,000,000 characters in Notes, 20,000 characters in Known problems) and what kind of value it accepts, so a stray paste can't swell a field or start a run with nonsense.

⚠️ **Scanning is visible.** Port Check, Subnet Sweep (with its **Mgmt ports**, **Smart** by default) and Full scan send probes that intrusion detection and endpoint protection may flag. Where you mustn't port-scan, set **Mgmt ports** to **Off**: the sweep and Full scan then check no ports. Agree it with the site first; where it's sanctioned, the security team can exclude the tool or your computer.

---

## 21. Troubleshooting

### The .exe doesn't open

- **SmartScreen ("Windows protected your PC"):** click **More info → Run anyway** (see [Download and first start](#windows)).
- **Nothing happens at all:** right-click `is-alive.exe` → **Properties**. If there's an **Unblock** tick box at the bottom of the General tab, tick it and click **OK**. Then check your antivirus hasn't quarantined it (port scanners sometimes get flagged); restore it or ask IT to allow it.
- **An error box about graphics:** is-alive draws its window with OpenGL. If that can't start (a virtual machine, remote desktop, or an old or missing graphics driver), it tries Direct3D 12 instead (works without a graphics card) and keeps using it from then on. If neither works, it shows an error box saying why. Every start is written to `startup.log` in the settings folder (`%APPDATA%\is-alive\startup.log`): send that file with your problem report.
- **To choose the renderer yourself**, start it from a command prompt with `--renderer=wgpu` (Direct3D, Vulkan or Metal) or `--renderer=glow` (OpenGL):

  ```bat
  is-alive.exe --renderer=wgpu
  ```

  A shortcut works too: right-click it → **Properties** → add the option to the end of **Target**. `--renderer=wgpu` is remembered; start once with `--renderer=glow` to go back to OpenGL. The `IS_ALIVE_RENDERER` environment variable works too.

### The AppImage doesn't start (Linux)

- **Nothing happens on double-click:** it isn't executable yet: `chmod +x is-alive-x86_64.AppImage`.
- **"FUSE" or "libfuse.so.2" errors:** run it with `./is-alive-x86_64.AppImage --appimage-extract-and-run`, or install your distribution's FUSE 2 package (`libfuse2` on Ubuntu and Debian).
- **"GLIBC_2.35 not found":** the system is older than Ubuntu 22.04 / Debian 12.

### A generic icon in the title bar (Linux)

On Wayland, is-alive hands its icon to the desktop itself, because an AppImage installs no menu entry for the desktop to take it from. Recent KDE Plasma and other desktops that take icons this way show it in the title bar and task switcher. Where the desktop doesn't (older ones, or GNOME, which shows no title-bar icons), it shows its own placeholder; nothing else changes. On X11 the icon always shows.

### Ping doesn't work on Linux

is-alive pings without root using the kernel's unprivileged ping sockets, which most distributions allow. If yours doesn't (`net.ipv4.ping_group_range` doesn't include your group), it falls back to the system `ping` command; if that's missing too, Ping stops at the first ping and says so (*ping not found. That's this computer, not the network*). Allow it with:

```sh
sudo sysctl -w net.ipv4.ping_group_range="0 2147483647"
```

### Wake-on-LAN doesn't wake it

**Wake & wait** says *No answer*, or the device stays dark:

- **Wi-Fi adapters rarely wake.** Wake-on-LAN is for wired network cards; most laptops on Wi-Fi don't wake from sleep this way and almost none from shutdown. Plug it into a cable.
- **Windows Fast Startup often blocks waking from shutdown.** A "shut down" Windows PC with Fast Startup on is really hibernating, and many network cards don't listen then. Turn it off (**Control Panel › Power Options › Choose what the power buttons do › Turn on fast startup**), or wake it from sleep instead.
- **Wake-on-LAN off.** It has to be on in the BIOS or UEFI (*Wake on LAN*, *Power on by PCI-E*) and in the network card's settings in Device Manager (*Wake on Magic Packet*; on the **Power Management** tab, *Allow this device to wake the computer*).
- **Another network.** The packet is a broadcast: past a router it only arrives if the router passes it on (directed broadcast, usually off). Wake it from a computer on its own network.
- **It woke but drops ping.** Windows' firewall drops ping by default: try **TCP** to port 3389 or 445.

### Results look wrong

| Symptom | Likely cause |
|---|---|
| Every ping times out, browsing works | ICMP blocked on the way: use **TCP** mode, port 443 |
| Port Check: everything *filtered* | A firewall between you and the device, or the device is off |
| Sweep finds few devices on a remote subnet | Only ping counts past a router, and firewalls drop it |
| Domain Health: SMTP says port 25 is probably blocked | The ISP or office firewall blocks outbound mail: normal, not the domain's fault |
| DNS Lookup's WHOIS: *Cannot reach …:43* | The network blocks outbound TCP port 43: try from another network |
| Domain Health: blacklists *couldn't check* | Those lists refuse public resolvers: set **Options › Resolver** to the office's DNS |
| Speed Test blocked or 403 | Web filtering, or Cloudflare rate-limiting: pick **Download** and a server from **Servers ▾**, or wait a minute |
| Map empty | Nothing seen yet: **Sweep this network**, or **Open files…** for a backup or map |
| Status bar WAN says *unknown* | No internet, or OpenDNS blocked; *not looked up* means it's turned off in Settings |
| Security software alerts during a scan | Expected: agree scans with the site and use the **Gentle** speed |

### Help or a link doesn't open the browser

The manual doesn't need one: **Help → Manual** (or **F1**) works offline. For the online links, is-alive uses the system's own launcher. If nothing happens, check a default browser is set (Windows: **Settings → Apps → Default apps**; Linux: `xdg-settings get default-web-browser`).

### Reporting a problem

**Help → Report a problem** opens a new GitHub issue with the version and system filled in. Include what you ran and what you saw. **Copy** on the tab, or the run's **Copy** in Results, gives the exact text. For a start-up problem on Windows, attach `startup.log` (`%APPDATA%\is-alive\startup.log`).

---

## 22. Glossary

| Term | Plain meaning |
|---|---|
| **IP address** | A device's number on a network, like a phone number (`192.168.1.20`, `1.1.1.1`) |
| **IPv4 / IPv6** | The old (`192.168.1.1`) and new (`2001:db8::1`) kinds of address; most networks use both |
| **Subnet / CIDR** | A block of addresses written as start/size: `/24` is 256 addresses, `/26` is 64 |
| **Netmask** | The same size written as `255.255.255.0`; a **wildcard** is its inverse (`0.0.0.255`), used in ACLs |
| **Gateway / router** | The device that connects the local network to other networks and the internet |
| **LAN** | The local network in a building |
| **WAN / public IP** | The address the internet sees for the whole network |
| **CGNAT** | Carrier-grade NAT (`100.64.0.0/10`): the provider shares one public address between many customers |
| **VLAN** | A separate network running over the same switches (staff, guests, phones) |
| **MAC address** | A device's hardware address; the first half says who made it |
| **ARP** | How a device finds the MAC address for an IP on the same network |
| **ICMP / ping** | A small "are you there?" message that measures response time |
| **TTL** | A counter in each packet that each router lowers by one; traceroute uses it to find each hop |
| **Latency / RTT** | Time for a message to get there and back, in milliseconds (ms) |
| **Jitter** | How much latency varies from one packet to the next; calls suffer above 30 ms |
| **Packet loss** | Messages that never arrive; calls suffer above 1% |
| **Bufferbloat** | Latency that rises when the line is busy, because too much data is queued |
| **SQM** | Smart queue management (fq_codel, CAKE): keeps latency low on a busy line |
| **MOS** | Mean opinion score: call quality from 1 (bad) to about 4.4 (excellent) |
| **Mbps** | Megabits per second: line speed |
| **SNMP** | Simple Network Management Protocol: how a switch, firewall, printer or NAS answers questions about itself (model, firmware, toner) on UDP 161, to anyone who knows its **community**, a shared password that is often `public` |
| **TCP port** | A numbered door on a device for one service (443 secure web, 3389 Remote Desktop, 25 mail) |
| **Open / closed / filtered** | A service answers / the device says nothing's there / no answer at all (usually a firewall) |
| **DNS** | The internet's phone book: names to addresses |
| **Resolver** | The DNS server that looks names up for you |
| **Authoritative server** | The DNS server that holds a domain's own records |
| **Split DNS** | A name that gives different answers inside and outside the office |
| **A / AAAA record** | A name's IPv4 / IPv6 address |
| **MX record** | Which servers receive a domain's email |
| **TXT record** | Free text in DNS; SPF, DMARC and verification codes live here |
| **PTR record** | Reverse lookup: address to name |
| **SPF** | The list of servers allowed to send email for a domain |
| **DKIM** | A digital signature on outgoing email proving it wasn't forged |
| **DMARC** | What receivers should do with email that fails SPF and DKIM: nothing, junk it, or reject it |
| **Blacklist (DNSBL)** | A shared list of addresses known for spam; being on one sends mail to junk |
| **DNSSEC** | Signatures on DNS records so answers can't be forged |
| **MTA-STS / TLS-RPT** | Make other mail servers use encryption when sending to a domain / report when they can't |
| **Firewall** | The device that decides what traffic may pass between networks |
| **Switch** | A box with many network sockets that connects wired devices |
| **Access point (AP)** | Provides Wi-Fi |
| **Uplink** | A device's connection towards the internet |
| **LLDP** | How switches, phones and APs tell their neighbours what they are and which port they're on |
| **CDP** | Cisco's own version of LLDP, which Cisco switches send as well or instead |
| **Markdown** | Plain text with simple marks for formatting (`**bold**`, `- list`, `## heading`) |
| **Redact** | Hide a value (a password) in everything that leaves the app |

---

## 23. Updating this manual

*For maintainers.*

The manual is text only: no screenshots to fall out of date. Each chapter is updated in the same pull request as the change it describes, so the copy built into each version (**Help**, **F1**) always matches it.

- Say what's on screen in words, with the names the app shows (**▶ Start**, **More › Examples**), and a table where it helps.
- An emoji or one of the app's own symbols (⋯, ▶, ■, ⟲, 📌, 🔑) where it makes a line quicker to find, not as decoration.
- Chapters keep their numbers and titles: **Help › This tab** and **F1** find a tab's chapter by its title.

To check a change to the window by eye, the scene tour (`IS_ALIVE_SHOTS=<dir> IS_ALIVE_SHOTS_SCENES=1`, in `src/shots.rs`) runs each tool and saves a picture of every tab, the Map with cards picked, Settings and the Help windows, at the window size in the settings. The wiki's [Developing](https://github.com/hammerknife404/is-alive/wiki/Developing) page has the details.
