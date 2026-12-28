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
atmos list audio       # what there is to read, set and run, here of sound
atmos list night light # the same, by what it is called
atmos get cpu.usage    # print a reading
atmos history cpu.usage   # how it went over the last day
atmos set idle.lock 600
atmos log              # what was changed, in the window, here or by an agent
atmos undo             # take back the last change
atmos reset            # undo everything Atmos has changed
atmos service          # is the background service running?
atmos help             # the rest
```

Press `/` in the window to search pages and settings.

- Changes to the display and the keyboard layout are undone after 15 seconds unless you keep them.
- What needs an administrator asks for your password in the system's own dialog. Atmos never sees it.
- Hyprland settings go in one file, `~/.config/hypr/atmos.lua`. Your own files only get one line, which loads it.
- The Changes page lists what was changed, in the window, in a terminal or by an agent. Each change can be undone
  and made again, also after a restart.

### Coding agents

The Agentic page connects Claude Code, Codex, Gemini and Cursor to `atmos mcp`, an MCP server. An agent can read
and change all that you can in the window. **That includes environment variables, which may hold keys, and
reminders, accounts, hooks and security**, so only connect one that you would trust with them. What needs an
administrator still asks you for the password. An agent's changes are in the same list as yours, and can be undone
in the same way.

## How it works

`atmos` is the window and the command, in Rust on [Rune](https://github.com/anomalyco/rune). `atmosd` is a
service in Go that runs as your user. It does all the reading and changing, and records history in
`~/.local/state/atmos`, which the Monitor page can pause. Small previews of your wallpapers and app icons are in
`~/.cache/atmos/previews` and can be deleted at any time.

The two talk CBOR over a local socket, `$XDG_RUNTIME_DIR/atmos/atmosd.sock`, that only your user can open. The commands
and the MCP server use the same socket, so they can read and change whatever the window can.

One rule says what goes over it: **what Atmos shows or sets of your system goes through `atmosd`. What the window needs
only to be a good window, it must read directly.** The same thing can be both, and then each use keeps to its own way:

| | Through `atmosd` | Directly |
| --- | --- | --- |
| Theme | the one that is set, those to choose from, and the colors of the preview of the desktop | the colors that the window is drawn in |
| Text size | the slider: what it shows, and what it sets | how large the window draws everything |
| Corners of windows | the level, and the preview of the desktop | how round the window's own corners are |
| Reduce motion, high contrast | the switches | whether the window moves things, and how strong its edges are |
| Fonts | the font that is set, and those to choose from | the font files that text is drawn with |
| Displays | the scale, resolution and place of each | the size and scale that the window is drawn at |
| Keyboard | the layout, repeat rate and keybindings | the keys that are pressed in the window |
| Clipboard, clock, graphics driver, screen readers | | copying a value, counting down, drawing, being read aloud |
| The last window | | the room that its lists took, so that nothing moves as the next one opens |

What is read directly is never shown as the value of a setting, and nothing of the system is set that way. The window
reads how the desktop looks in `src/desktop`, and what the last window left in `src/memory`.
[Rune](https://github.com/anomalyco/rune), which draws the window, sees to the rest. The commands open files and start
programs too, but only to install, start and update Atmos itself. `tests/sources.rs`,
`tests/ui/rule.rs`, `daemon/offered_test.go`, `pages/around_test.go` and `cmd/atmosd/around_test.go` check all of this.

`atmosd` also remembers every change and how to undo it, so they all share one history, and takes a risky change back
by itself unless somebody keeps it. It keeps your favorites, and has the open window come to the front instead of a
second one. `atmos` sees to it that `atmosd` runs before it opens the window, and systemd starts it again if it ends or
hangs.

Everything Atmos knows is a *metric*, registered once in `backend/internal/metrics` with its name, how it is read and
written, and how long it is kept. What the pages hold is in `backend/internal/pages`. `atmosd` makes each page from
both: every label, hint, value in words, reason why something can't be changed, and what a press asks for. It also
searches, checks what is typed in a dialog, and puts the charts together.

The window only presents that. It knows how a switch, a list or a chart is drawn, and what is open, focused, typed and
dragged, but not which settings there are. When you change something, it passes that on, and draws what `atmosd` says
came of it. It has words of its own only for when `atmosd` is gone.

### Where things are

Each file has one concern, on both sides.

| The service | |
|---|---|
| `backend/internal/metrics` | every metric and action, in a file per subject |
| `backend/internal/metric` | the engine behind them: reading, history, changes, undo and trials |
| `backend/internal/pages` | what each page holds, in a file per page, and how it is made |
| `backend/internal/rows` | the rows of the lists, in a file per list |
| `backend/internal/drawings`, `charts` | what is shown in drawings, such as the arrangement of displays, and in charts |
| `backend/internal/words` | how values, times and reasons are written |
| `backend/internal/search`, `entering` | the search, and what is typed in dialogs |
| `backend/internal/live` | telling an open window what is new |
| `backend/internal/daemon` | the operations of the socket |
| `backend/internal/mcp`, `terminal` | the MCP server, and what the commands print |

| The window | |
|---|---|
| `src/link` | the connection to `atmosd` |
| `src/desktop` | how the desktop looks, which the window reads by itself to look like it |
| `src/memory` | what the last window left for the next one |
| `src/feed` | what the window has of it: the open page, and what was asked for |
| `src/state` | what is open and going on in the window, in a file per subject |
| `src/ui` | how it is drawn. `src/ui/kit` has a file per kind of control |
| `src/live` | what goes on between two frames |
| `src/cli` | the commands of `atmos` |

| What they share | |
|---|---|
| `crates/protocol` | what the two say to each other, in Rust. Mostly generated from `backend/internal/view` |
| `backend/cmd/standin` | stands in for `atmosd` in the tests of the window, on a machine that the test describes |
| `tests/ui` | tests that drive the window, by topic |
| `tests/feed` | tests of the window's connection with the real `atmosd` |
| `tests/command` | tests that run the `atmos` command, and make every change and read everything by socket, MCP and command |

Each part of the window builds only on those before it: `link`, `feed`, `state`, `ui`, `live`, and then `window.rs`, which
opens it all. Only `src/link` talks to `atmosd`, and only `src/desktop` and `src/memory` read anything else. `src/cli`
starts `atmosd` before it opens the window, and becomes the new version after an update once the window has closed.
`tests/sources.rs` keeps it so, and that the window names no settings.

To add a setting, register it in `backend/internal/metrics`, add a change of it to `testdata/changes.json` there, put
it on a page in `backend/internal/pages`, and run `just build`. The window needs no change.

## Build

You need Rust 1.96, Go and [just](https://just.systems).

```sh
just run        # build and open the window
just test       # everything that must pass
just lint       # only the part of that which looks at how the code is written
just bench      # how long each page takes to draw
just install    # install this build
just tune       # record once which code draws the pages, and later installs are faster. Needs Docker
just package    # the archives of a release, which needs Docker
just release    # publish them, see RELEASE.md
```

## License

[MIT](LICENSE)
