# Atmos

Preferences for [Omarchy](https://omarchy.org), in one window: how the desktop looks, sound, network,
displays, keyboard, power, updates, and what the machine is doing, now and over the last month.

What a page shows is read from the machine, and a change is read back before Atmos says it worked. What
can't be read says why.

## Install

```sh
curl -fsSL https://raw.githubusercontent.com/csfh/atmos/rune/install.sh | sh
```

It installs for your user only, in `~/.local`, on x86_64 (processors from about 2009 on) and ARM. Later, `atmos update` gets the newest
release and `atmos uninstall` removes it again. Where the original Atmos is installed, it takes the place of
that, and the settings you changed there stay.

## Use

```sh
atmos                  # open the window
atmos sound            # on a page; an open window goes there
atmos search wifi      # with what the search finds
atmos get cpu.usage    # print a reading
atmos service          # is the background service running?
atmos reset            # undo every setting Atmos has changed
atmos help             # the rest
```

Press `/` in the window to search pages and settings.

- Changes to the display and the keyboard layout are undone after 15 seconds unless you keep them.
- What needs an administrator asks for your password in the system's own dialog. Atmos never sees it.
- Hyprland settings go in one file, `~/.config/hypr/atmos.lua`. Your own files only get one line, which loads it.
- The Changes page lists what was changed, and can take it back.

### Coding agents

The Agentic page connects Claude Code, Codex, Gemini and Cursor to `atmos mcp`, an MCP server. An agent can
read what the pages show, except environment variables, reminders and Compose sequences. It can change most
settings, those of devices included, such as the zoom of a webcam or the power limit of a graphics card. It sees
what was changed, and can undo that. It can't change security, accounts, hooks, kernel tweaks, or system settings
such as the hostname. What needs an administrator still asks you for the password, and a change on trial is only
kept if you say so in the window.

## How it works

`atmos` is the window and the command, in Rust on [Rune](https://github.com/anomalyco/rune). `atmosd` is a
service in Go that runs as your user. It does all the reading and changing, and records history in
`~/.local/state/atmos`, which the Monitor page can pause. Small previews of your wallpapers and app icons are in
`~/.cache/atmos/previews` and can be deleted at any time. The two talk CBOR over a local socket.

Everything Atmos knows is a *metric*, registered once in `backend/internal/metrics` with its name, how it is
read and written, and how long it is kept. The Rust side of that list is generated. Pages are data too, in
`src/pages/hubs`.

### Where things are

| | |
|---|---|
| `src/pages` | what each page holds: settings, lists, names and search |
| `src/ui` | how it is drawn. `src/ui/kit` has a file per kind of control |
| `src/state` | what the window remembers, and what pressing something does |
| `crates/metrics` | what `atmosd` reports, as data. Mostly generated from `backend/internal/metrics` |
| `src/metrics` | the readings the window has, and its connection to `atmosd` |
| `src/cli` | the commands of `atmos` |
| `tests/ui` | tests that drive the window, by topic |
| `backend/internal/metrics` | every metric and action, in a file per subject |
| `backend/internal/metric` | the engine behind them: reading, history, changes and trials |

To add a setting, register it in `backend/internal/metrics`, run `just build`, and put it on a page in
`src/pages/hubs`.

## Build

You need Rust 1.96, Go and [just](https://just.systems).

```sh
just run        # build and open the window
just test       # everything that must pass
just bench      # how long each page takes to draw
just install    # install this build
just tune       # record once which code draws the pages, and later installs are faster. Needs Docker
just package    # the archives of a release, which needs Docker
just release    # publish them, see RELEASE.md
```

## License

[MIT](LICENSE)
