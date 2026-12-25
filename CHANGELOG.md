# Changelog

Notable changes to Atmos. Each section is a git tag on `main` and `stable`. Install and in-app Update follow the `stable` branch.

## [v0.4.1] - 2026-12-25

### Added

- The way to the next Atmos, which is a new app and a program of its own. Once the latest GitHub release has a build of it for this machine, **System → Atmos → Update** offers it, checks the download against its checksum, and puts it in the place of this app. Settings stay, and if the install fails this app is put back. Until then, and for whoever is offline, Update follows the `stable` branch as before.

### Changed

- Opening System looks for a newer Atmos by itself.

## [v0.4.0] - 2026-10-20

### Changed

- One daemon is the authority (`docs/adr/`). `ratmos daemon` starts on a socket, owns every read and write, and watches the files the settings come from. A window's `ratmos serve` is only a bridge to it: it asks the daemon for every request, and the daemon runs it in a child with the window's environment. Samples come from a separate, governed, idle-priority `ratmos sampler` process, and the window's rates run on the sample's own timestamp.
- Atmos does nothing without the daemon. A window that cannot reach one shows an unavailable screen, keeps looking for one, and starts one itself unless `ATMOS_NO_AUTOSTART=1`. A daemon older than the window is refused the same way.
- The settings snapshot is five topics the daemon holds (`settings.look|network|accounts|system|host`), read when a window needs them and again when a write, a job or a changed file says they are stale. The window reads no snapshot group and queues no read.
- Writes are typed and ordered on lanes with the reads they affect. The window shows what the backend read back and builds no patch of its own. Long jobs and interactive tools run in the daemon and outlive the window.

### Fixed

- A failed `hyprctl`, `systemctl` or `lsblk` is reported as an error and kept out of the pages. It used to show as an empty monitor list, service list or disk list.
- A tool that fails in the settings snapshot is listed in `_failed`, and the window keeps the last value it had instead of replacing it with a default. Diagnostics lists the stale keys.
- A brightness change no longer empties the monitor list.

## [v0.3.0] - 2026-10-16

### Added

- Sentinel hub, after Monitor. It flags processes that stay over a CPU limit, hold a large share of memory, or keep a TCP port listening for days (by the age of the owning process, since Linux does not record when a socket opened), and lists every listening port with the address it is bound to. Click a row to see its whole command. End and Force quit work on your own processes; ports owned by root services show without a process. The three limits are stored in `shell.json` under `atmos.sentinel`.
- The live sample carries `uptimeSec`, each process's `startTicks`, and per-socket `addr`, `port`, `uid` and `pid`.

## [v0.2.1] - 2026-10-14

### Fixed

- Updating from an install older than 0.2.0 failed. That updater copies `scripts/` from the new tree and runs `scripts/hypr-sentinel.py` to switch the Hyprland drop-in on, and both were gone. `scripts/` is back with a README and a shim that hands to `ratmos sentinel`; neither is used by Atmos itself and both can go once those installs are gone.
- The settings round trip no longer needs an Omarchy install to write the named workspace bar.

## [v0.2.0] - 2026-10-14

### Changed

- No Python and no helper scripts. Everything that was a Bash or Python script is now Rust inside `ratmos`: the Hyprland sentinel writers, the hardware, disk, service, app, account, and live inventories, the snapshot, search, and MCP server, and every `set-*` action (`ratmos task <name>`, with privileged steps re-run as `ratmos root`). `bin/atmos` and `install.sh` stay as one-line hand-offs to `ratmos launch` and `ratmos install`. `install.sh` and `atmos mcp` no longer need `python3` or `node`.
- Settings imports write through the same path as the window, so the file-backed tweaks (middle-click paste, Electron on Wayland, XWayland scaling) are applied by both.
- Changing workspace names renames the live workspaces from the window as well as from an import.

### Fixed

- The nightlight schedule and temperature are read from `hyprsunset.conf` the way they are written.

### Added

- Windows → Behavior → Opaque windows. Omarchy tags every window `default-opacity` and fades unfocused ones to 0.96, which looks like dimming and ignores both "Dim others" and the inactive-opacity slider. The toggle writes an override for that tag into the `atmos:windows` block (`-- atmos:windowOpaque = true`). Rule edits keep it, and Reset removes it.

## [v0.1.1] - 2026-10-11

### Added

- Apple Silicon (Asahi Linux) support in the hardware probes. The charge limit is found on any power supply with `charge_control_end_threshold`, so `macsmc-battery` works. The `asahi` GPU is integrated and shown as Apple. The machine name falls back to `/proc/device-tree/model` when DMI is empty. docs/install.md covers the install and what to expect. Untested on Apple hardware.
- `install.sh` names the missing Rust toolchain and prints the architecture it builds for.

### Fixed

- Theme gallery cards load their color dots again. They asked for a file read that had moved to the `host.themePack` request.
- `diag-report.sh` checks its mode and save path before the slow `omarchy-debug` collection, not after.

### Changed

- Hermetic test sandbox, golden recordings of every `ratmos` reply, backend unit tests, a file-size budget, and a staged-file guard in the pre-commit hook. The README is shorter and `docs/protocol.md` documents the window-to-backend protocol.

## [v0.1.0] - 2026-10-08

### Changed

- The update channel is `stable`, replacing `alpha`. Install and in-app Update follow the `stable` branch; an `alpha` channel in `~/.config/atmos/channel` is read as `stable`. The `alpha` branch is kept on v0.1.0 so older installs can update onto this release, then it is frozen.

### Added

- Packaging for the Omarchy package repo. A `PACKAGED` marker in the app root makes Atmos leave updates to pacman: System → Atmos shows the package version and hides Channel and Update, and `update-atmos.sh` reports `packaged`.
- `atmos --setup [on|off|status]` adds or removes the Hyprland drop-ins for one user. `hypr-sentinel.py require reset` removes the requires.
- `packaging/atmos.hook` tells pacman users to run `atmos --setup off` before removing the package.
- A release workflow publishes `atmos-vX.Y.Z.tar.gz` and `SHASUMS256.txt` for each `v*` tag, after checking the tag against `backend/Cargo.toml` and running `./tests/run`.

## [v0.1.0-rc.2] - 2026-10-05

### Added

- `atmos mcp` lets installed agents read and change this machine. Agentic lists the agents on this machine and chooses which one Omarchy opens. Agentic → MCP installs the command for Grok, Claude Code, and Cursor.

### Fixed

- An alpha install keeps the running copy until ratmos is built, and Update repairs an install that is missing the launcher, backend, or shell.

## [v0.1.0-rc.1] - 2026-10-02

### Added

- Atmos reads and writes settings through `ratmos`, a Rust process started by `bin/atmos`. One `ratmos serve` process runs per window instead of one process per poll and request, and the backend pushes file, theme, and account changes. That removes about two process starts a second while the window is idle. If the server stops, the window says so, restarts it, and keeps working on single requests meanwhile. A `plain` backend answers the same requests with its own platform identity.
- The header always shows where you are as a breadcrumb, with the search field and a write status chip (Applying, Saved, Failed). Settings rows show the same status under their label after you change them.
- Home opens with a Quick access group of your starred settings.

### Changed

- The sidebar shows a compact identity row, collapses groups, and drops to an icon rail in a narrow window. Search no longer filters the sidebar, and typing a letter no longer starts a search; press `/` or Ctrl+F. The keyboard sheet is a button at the bottom of the sidebar.
- Primary buttons are solid, danger buttons use the urgent color, toggles are square, group headings are heavier, section help is always visible, and the favorite star shows dimly on every row. Dialogs share one footer, and empty states use one component. System puts Advanced last.
- Every `ratmos` failure is a JSON envelope with a code and a message, so the error banner shows the real reason. Commands run through `ratmos apply` end with a summary line, so the banner no longer guesses which stderr lines matter.
- `host.read`, `host.write`, and `host.open` refuse paths outside your home folder or containing `..`. Child processes have time limits, and file writes keep the mode of the file they replace. Settings snapshots arrive nested and only for the keys a page shows, and a write shows the value the backend read back.

### Fixed

- A theme click is no longer dropped while the theme poll is running, and Services status and Speed test requests no longer collide.
- Two files with the same name and different extensions no longer share a temp file when written.

## [v0.0.1-alpha.24] - 2026-09-28

### Changed

- A letter, digit, or mark starts settings search and inserts itself, unless a text field or dialog already has the keyboard. Up and Down, and Ctrl+J and Ctrl+K, move through hubs or search hits. Home and End jump to the ends. Enter opens the highlighted hub or setting. Ctrl+/ opens the shortcut sheet.

## [v0.0.1-alpha.23] - 2026-09-28

### Fixed

- Atmos opens again. PrefsChart declares the theme properties its change handlers attach to, so Home can load after install. ([#83](https://github.com/csfh/atmos/pull/83))

### Added

- The product site source lives in `site/` so Cloudflare Pages can build [atmos.csfh.dev](https://atmos.csfh.dev) from this repo. ([#84](https://github.com/csfh/atmos/pull/84))

## [v0.0.1-alpha.22] - 2026-09-27

### Added

- Monitor child pages chart the live sample: interrupt heatmap, stall ridgelines, core-frequency violins, softirq rose, free-page horizon, process treemap, memory sankey, cgroup sunburst, slab icicle, disk streamgraph, TCP beeswarm, interface radar, temperature calendar, RAPL waterfall, and process parallel coordinates. Missing RAPL, slab, and cgroup data stays empty.
- A chart opens over the page. The treemap focuses, pans, and zooms. Marks tween between samples and stay idle while off screen. Colors come from the theme palette. Each section says what the marks mean.
- Display mode, scale, rotation, refresh, and the other monitor-rule writes, plus keyboard layout and turning the touchpad off, apply immediately and then revert after 12 seconds unless you press Keep. Escape reverts too. The timer stays in the window. Quitting Atmos during those 12 seconds leaves the new setting in place.

### Fixed

- File pickers no longer abort the window on an Omarchy session. The launcher uses the desktop-portal theme instead of GTK 3. ([#74](https://github.com/csfh/atmos/pull/74))
- Network, Windows, Applications, and Appearance open their own subpages on the stack, so Wi-Fi, rules, startup, background, and boot do not reload the hub. ([#72](https://github.com/csfh/atmos/pull/72), [#73](https://github.com/csfh/atmos/pull/73))
- Monitor can end a setuid helper this user started. Ownership follows the real and saved uid. ([#75](https://github.com/csfh/atmos/pull/75))
- Older samples drop their process lists. Charts still read the scalar history. ([#76](https://github.com/csfh/atmos/pull/76))
- A live sample that never finishes times out, and stopping it keeps the stall message. ([#78](https://github.com/csfh/atmos/pull/78))
- A Dell charge limit stored in Adaptive mode shows as unset, and applying one switches to Custom in a single elevation. ([#80](https://github.com/csfh/atmos/pull/80))

### Removed

- System → Machine. Identity stays on Hardware, live load on Home and Monitor, and filesystems on Disks. `atmos system/machine` opens Hardware. Hardware shows fitted memory as a size. Drivers no longer repeats the BIOS row.

## [v0.0.1-alpha.21] - 2026-09-14

### Added

- Wide windows lay settings sections in two columns. The default window stays a single capped column. Process tables, meters, core bars, and similar full-bleed groups keep the full row.

### Fixed

- Occupied workspaces past the bar count stay on the strip, matching stock Hypr/Omarchy. ([#71](https://github.com/csfh/atmos/pull/71))

## [v0.0.1-alpha.20] - 2026-09-13

### Added

- **Monitor** hub next to Home. Overview meters cover CPU, memory, traffic, disk I/O, package temperature, and load, plus per-core bars and a stacked memory composition. Child pages: Processes (search, mine/all/kernel, state, sort, tree, CPU/RSS floors, row cap; End/Force quit after a confirm), CPU, Memory, Disk I/O, Traffic, and Sensors. Samples come from `scripts/live-stats.py` through a shared in-window poller (interval and pause on the hub). Nothing is written to disk. Home keeps the short glance and reads the same poller.
- Home lists GPUs from hardware inventory and charts package and GPU temperatures. Missing readings stay unknown; a sysfs 0 is not shown as 0 °C. ([#70](https://github.com/csfh/atmos/pull/70), from [#63](https://github.com/csfh/atmos/pull/63)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Hover **Installed themes** paints this window from that palette without committing it, matching Current theme. ([#65](https://github.com/csfh/atmos/pull/65), from [#58](https://github.com/csfh/atmos/pull/58)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).

### Fixed

- Tweaks off/reset actually run. `set-tweaks.sh` reads the mode from `$2`. Swappiness elevates through `as-root.sh` when `/etc/sysctl.d` is not writable. Snapshot reads the XWayland zero-scaling opt-out. ([#69](https://github.com/csfh/atmos/pull/69), from [#59](https://github.com/csfh/atmos/pull/59)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Optimistic apply matches the writers: night-light warmth no longer fabricates on/off, agents refresh below 30s clamps to 30, imported Kelvin stays in 3000–6500. ([#68](https://github.com/csfh/atmos/pull/68), from [#62](https://github.com/csfh/atmos/pull/62)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Look and full snapshots query the live swallow options instead of leaving clamp defaults. ([#67](https://github.com/csfh/atmos/pull/67), from [#60](https://github.com/csfh/atmos/pull/60)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Copy-Tip hints match the commands Atmos dispatches. Idle search no longer matches a leftover `tte` token. ([#66](https://github.com/csfh/atmos/pull/66), from [#61](https://github.com/csfh/atmos/pull/61)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).

## [v0.0.1-alpha.19] - 2026-09-12

### Added

- **Home** is the landing hub. Activity charts processor, memory, and network from a 2s `/proc` poll into in-memory sparklines (60 samples, this window only). Processes lists this user's pids; End sends SIGTERM, Force quit sends SIGKILL, both with a confirm. Pid 1, other users, and Atmos itself are refused. System → Machine stays the identity page. The poll is `scripts/live-stats.py` on the Home page, not `snapshot.sh`.

## [v0.0.1-alpha.18] - 2026-09-12

### Added

- **History** and **Preview** on System. Every real `runCommand` write is recorded in memory for this window (command, target file, source, time; newest first; cap 200). Preview holds the write and shows the command; Apply is the only path that runs held entries, and Discard clears them. Off by default and not persisted. ([#56](https://github.com/csfh/atmos/pull/56), from [#37](https://github.com/csfh/atmos/pull/37)) by Fred Nix ([@nixfred](https://github.com/nixfred)).
- **Machine** dashboard under System. Model, processor, graphics, load, memory, and battery from snapshot and hardware inventory already on hand. Diagnostics stays the copyable report. ([#54](https://github.com/csfh/atmos/pull/54), from [#36](https://github.com/csfh/atmos/pull/36)) by Fred Nix ([@nixfred](https://github.com/nixfred)).
- Concurrent Atmos windows. Writers serialize with flock and atomic rename (Hypr sentinel `_patch` merge, shared `shell.json` lock, sidecar locks on env/hyprsunset/tweaks/avatar/presentation). ([#55](https://github.com/csfh/atmos/pull/55))
- The prefs window **tiles**. Fresh seeds and the historical float seed migrate to `tile = true`; a hand-customized rule is left alone. ([#43](https://github.com/csfh/atmos/pull/43)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Displays **Refresh rate** is its own picker, split from resolution. ([#57](https://github.com/csfh/atmos/pull/57), from [#41](https://github.com/csfh/atmos/pull/41)) by Taha Sadough ([@tahadx](https://github.com/tahadx)).
- Live badges on sidebar hubs: failed units, connected Bluetooth, disabled outputs, wired/Wi-Fi, pending Omarchy/Atmos updates. Silent when there is nothing to say. ([#46](https://github.com/csfh/atmos/pull/46))
- Keyboard-first sidebar navigation and a shortcut sheet. ([#47](https://github.com/csfh/atmos/pull/47))
- Hover **Current theme** paints this window from that palette without committing it. ([#49](https://github.com/csfh/atmos/pull/49))
- Each section names the config file it writes. ([#50](https://github.com/csfh/atmos/pull/50))
- Advanced sections fold in Simple and still show up in search. ([#51](https://github.com/csfh/atmos/pull/51))
- PrefsButton uses an Omarchy-style chamfered cut corner. ([#53](https://github.com/csfh/atmos/pull/53))
- The whole settings row lights on hover and focus. ([#48](https://github.com/csfh/atmos/pull/48))

### Fixed

- Blocking pickers (file, theme) run off the mutation queue so they do not stall other writes. ([#45](https://github.com/csfh/atmos/pull/45))

## [v0.0.1-alpha.17] - 2026-09-09

### Added

- Workspaces **Show names in the bar** clones Omarchy's workspace widget so a name like `sadf` paints on the strip instead of the number.
- Hyprland keeps numbered workspaces 1–10 persistent. The Workspaces slider is how many of those the bar shows.

### Changed

- Look and input live as nested `hyprLook` / `hyprInput` on the snapshot. Apply patches are objects, not JSON strings through the emit parser.
- Snapshot emit keys are unique. Unused writer groups are gone.

### Fixed

- Super+mouse wheel uses `hl.dsp.focus` like Omarchy tiling, instead of spawning `hyprctl` per tick.
- The Workspaces hub writes wrap, wheel, names, monitors, and scratch rules live, and renames numbered workspaces that already exist.
- The workspace count slider no longer repeats the number on the label line.
- The bar strip follows the shown-count slider. Show names in the bar keeps its state after a count change.

## [v0.0.1-alpha.16] - 2026-09-08

### Fixed

- `./tests/run` no longer aborts when the developer's `input.lua` has an unmanaged workspace gesture. ([#26](https://github.com/csfh/atmos/pull/26)) by Fred Nix ([@nixfred](https://github.com/nixfred)).

## [v0.0.1-alpha.15] - 2026-09-08

### Added

- **Favorites** hub at the top of Desktop. Star a setting to pin it. Open jumps to the hub. Keys are hub plus label slug in `~/.local/state/omarchy/atmos-favorites.json`. Reset Atmos leaves that file.
- **Drivers** hub in Machine, after Hardware. GPU list, Active stack, hybrid GPU, and firmware updates. BIOS and TPM stay on Hardware.

### Changed

- The favorite star sits in a reserved gutter to the right of controls, top-aligned, and paints on row hover.
- Section extra-copy hover uses Atmos chrome and wraps inside the confirm width. The `?` glyph paints when the heading is hovered.

### Fixed

- Presentation Mode copy and the switch stay in sync on a second click. The writer uses stay-awake / allow-idle.
- The first row in a framed card no longer draws a hairline under the card edge.

## [v0.0.1-alpha.14] - 2026-09-07

### Changed

- Network's Bluetooth row is Open… to the Bluetooth hub. The radio toggle lives only on Bluetooth.

### Fixed

- Clicking …, a dropdown, or ? a second time closed the overlay and opened it again.

## [v0.0.1-alpha.13] - 2026-09-07

### Added

- **General** hub. System, Tweaks, and Omafile live there. Admin is Accounts, Security, and Services.
- **Omafile**. A shareable Markdown settings document. Identity starts off. Security is never imported.
- **Kernel** under System. Running kernel, Direct EFI/UKI boot, and swappiness. Direct EFI boot left Boot Advanced.
- Unique Remix line icon for each hub.

### Changed

- Idle is titled Idle.
- Tweaks Pointer rows share one Pointer section. Swappiness is on Kernel.
- Services is a compact list with search, filters, and a context menu.
- Named workspaces: one Open on login select, a bar name with Set, and a monitor picker from connected outputs.
- Night light schedule is the two times. Use schedule is the on switch.

### Fixed

- Atmos did not start on alpha.12: `inputLuaView` was a bare child of a `QtObject`. ([#24](https://github.com/csfh/atmos/pull/24)) by Fred Nix ([@nixfred](https://github.com/nixfred)).
- Extra-theme selector vanished after snapshot load because SettingRow walked child visibility while the row was hidden.
- Reset rows hid their button when the setting was already default.
- Hyprland 0.56.2 has no `cursor.warp_on_focus_change`. Atmos no longer writes it. Cursor follows focus is gone from Windows.
- Named workspace cards repeated persistence copy and treated Open on login as ten independent toggles.

## [v0.0.1-alpha.12] - 2026-09-07

### Added

- **Diagnostics** under System. One page for Omarchy, Atmos, Hyprland, failed units, disk, memory, kernel, GPU, portals, PipeWire, network, pacman, and recent errors. Copy report puts an Atmos summary plus `omarchy-debug --no-sudo --print` on the clipboard. Save and Ask my Agent use the same text.
- **Workspaces** hub. Count (1–10), names, persistent rules, monitor assignment, default-on-login, scratch workspaces, wrap switching, and Super+mouse-wheel. Writes `-- atmos:workspaces` in `~/.config/hypr/atmos.lua`.
- **Keybindings** as a Controls hub. Search by category, add or reset an Atmos override, show the generated `hl.unbind` / `o.bind` text, and Record shortcut from a key press.
- **Bluetooth** as a Machine hub (Network still links to it). Radio, discoverable, pair, connect, disconnect, forget, trust, and battery when BlueZ reports it.
- **Startup** under Applications. Enable without delete, delay (`sleep N &&`), and failed units this boot. Still `o.launch_on_start` in the autostart sentinel.
- **Tweaks** (Admin). Overflow settings that name the file they write and have Reset: flat pointer accel, natural scroll, middle-click paste, Electron Wayland, XWayland zero scaling, swappiness.
- **Services** (Admin). Failed units always listed. Start, stop, restart, enable, disable only for an allowlist (PipeWire, portals, NetworkManager, Bluetooth, CUPS, Docker, Tailscale, TRIM timer). Others stay status and logs.
- **Environment** under System. Read-only session values plus a user overlay in `~/.config/environment.d/10-atmos.conf` (PATH prepend and extra vars).
- **Profiles**. Coding, Gaming, and Battery apply through `Settings.commandFor`. Your own profiles are Markdown import documents.
- **Presentation Mode** on Power. Stay awake, do-not-disturb, screensaver off for the session (`~/.local/state/omarchy/atmos-presentation.json`).
- Per-output monitor rules in `~/.config/hypr/monitors.lua`: mode, scale, rotation, disable without deleting, VRR, bit depth, color. Desk, Laptop, and Docked layouts apply from the live outputs.
- Network extras on Wi-Fi and Network: this-link gateway and DNS, saved-connection metered / priority / MAC / static IPv4, WireGuard import, hotspot when the adapter can AP.
- Power read-only CPU governor and energy preference. Charge limit when the kernel exposes `charge_control_end_threshold`.
- Window leftovers: swallow, swallow regex, cursor-follows-focus, focus-under-fullscreen. Window rules can match title and set pin, fullscreen, opacity.

### Changed

- Sidebar order puts Workspaces and Profiles with the desktop hubs, Keybindings with Controls, Bluetooth with Machine, Tweaks and Services with Admin.
- Displays scale and mode apply per output, not only the focused monitor.

### Fixed

- Shrinking the workspace count no longer refilled 4–10. `commandFor` and `hypr-sentinel.py` now carry `count` (or derive it from numbered ids).

## [v0.0.1-alpha.11] - 2026-09-06

### Changed

- Settings import and the live controls share one write dispatcher (`Settings.commandFor`). Import still runs the same `omarchy` and `set-*.sh` writers as the matching row. ([#22](https://github.com/csfh/atmos/pull/22))

### Fixed

- Installing or updating extra themes now refreshes the Installed themes list. Nested clones under `~/.config/omarchy/themes` are watched with inotifywait. ([#22](https://github.com/csfh/atmos/pull/22))
- Omarchy replacing `~/.local/state/omarchy/current/theme` is followed from `Theme.qml`. The 800ms theme poll is gone. ([#22](https://github.com/csfh/atmos/pull/22))

## [v0.0.1-alpha.10] - 2026-09-05

### Fixed

- Choosing an avatar from a user-only FUSE mount (rclone without `allow_other`) failed on the privileged AccountsService copy. The image is staged locally first. Based on work by Fred Nix ([@nixfred](https://github.com/nixfred)). ([#15](https://github.com/csfh/atmos/pull/15))
- Every `runGumJob` failed with `scripts/stubs: Is a directory`. The wrapper put the stub dir on `PATH` as `$1` and then `exec "$@"` still started at `$1`. It now `shift`s before exec. Fingerprint, FIDO2, sshd, sudoless docker, channel, `omarchy update`, firmware, orphans, and prune all go through this. Based on work by Fred Nix. ([#19](https://github.com/csfh/atmos/pull/19), [#17](https://github.com/csfh/atmos/pull/17))
- A GUI import hung and blocked the queue. `runJob` wrote the plan to stdin and never closed it, and `apply-settings.sh` waits for EOF. ([#20](https://github.com/csfh/atmos/pull/20), [#18](https://github.com/csfh/atmos/pull/18))
- A second export wrote an empty file and reported success. `writeProc` cleared `stdinEnabled` for `cat` and never restored it. ([#20](https://github.com/csfh/atmos/pull/20))
- Importing `barVisible = false` showed the bar. `omarchy toggle bar` takes the state being turned off. ([#20](https://github.com/csfh/atmos/pull/20))
- Muting a device and setting its volume in one import left it unmuted. `set-audio.sh` unmutes before a volume write, and mute now runs after. ([#20](https://github.com/csfh/atmos/pull/20))

## [v0.0.1-alpha.9] - 2026-09-05

### Added

- Shared setting layout. `SettingRow` is the row: hairline splits, trailing On/Off status for values you cannot change here, captions, and an optional leading checkbox. `PrefsRow` stays an alias. `CollectionRow` is the list row (Install, Enable, Edit, Remove). `PrefsCheck` is the export inclusion box. `PrefsSliderStepper` is the compact slider plus numeric stepper used for text size and cursor size.
- Visual tokens in `Theme.qml` (type scale, control sizes, motion, `copyInset`). Page title, section heading, and setting label share one left edge.
- `hypr.atmos_layout` wraps dwindle `layoutmsg` (`togglesplit`, `swapsplit`, `preselect`) so Super+J on a scrolling workspace does not throw. Install copies `packaging/hypr-atmos-layout.lua` to `~/.config/hypr/atmos_layout.lua` and requires it before Omarchy defaults.
- Groups **Manage…** opens a membership dialog. You add or remove logins there instead of a Select action on the group row.
- Import and export cover more Hypr look and input keys (blur, shadow, dim, animations, column width, scroll inertia, scroll speed, layouts, and related).
- Night light warmth is written into a live `hyprsunset.conf` night profile, so a restart keeps the Kelvin you set.
- Mouse button 8 (back) pops a nested page, the same as the header chevron and Escape. Error and sudo dialogs keep the button. ([#14](https://github.com/csfh/atmos/pull/14))

### Changed

- Read-only booleans such as Secure Boot and lid close show On/Off status instead of a disabled switch.
- Empty collections say so (no hidden/pinned bar icons, no reminders waiting, no scripts) instead of a blank control or a second create button.
- Toggle labels and descriptions describe the same direction. Show bar is "Keep the bar visible. Turn this off to hide it."
- Volume, brightness, and gaps keep a full-width slider. Text size and cursor size use the compact slider plus stepper. Tick labels on the wide slider are thinned so they do not collide.
- Generic Open buttons name the destination: Configure…, Manage…, Choose…, Test…, Open folder.
- Section `?` only appears when the group has extra copy beyond the row text.
- List Remove stays visible. It used to appear on hover when Edit was already on the row, which is why a flat `theme-set` hook flashed Remove… as the pointer crossed it.
- After a touchpad or high-resolution wheel throw, the pane coasts with the velocity from that gesture instead of stopping the moment the events stop. Notch wheels stay stepped and stop with the clicks. Based on work by Fred Nix ([@nixfred](https://github.com/nixfred)). ([#13](https://github.com/csfh/atmos/pull/13))

### Fixed

- SettingRow toggles could stay hidden after child controls landed. The row now tracks `children.length`.
- Sentinel parsers skip commented autostart, bind, and window examples, keep live calls with comments inside the table, and treat Lua `\n` in a string as a newline.
- Importing a clock format onto a bar on the left or right writes `verticalFormat`, which is the key the bar reads.
- Typed fields (hostname, weather, SSH key, Hyprland layouts, full name) validate before Set, and Set stays off when the value is invalid or unchanged.

## [v0.0.1-alpha.8] - 2026-09-04

### Added

- **Import and export** hub. Atmos writes this machine's settings to a Markdown file with fenced `atmos:` blocks, then reviews a file before applying it. Cosmetic and behavior settings travel. Hostname, timezone, locale, and keyboard layout are off unless you opt in. sshd, passwordless sudo, sudoless docker, Snapper, and TRIM are written as prose and have no importer. Apply goes through the existing `omarchy` and `set-*.sh` writers and sudo mode. Based on work by Fred Nix ([@nixfred](https://github.com/nixfred)). ([#9](https://github.com/csfh/atmos/pull/9), [#7](https://github.com/csfh/atmos/issues/7))

### Fixed

- Nearby Wi-Fi and Bluetooth lists stay empty when Quickshell's device objects appear after the page first loads. The Wi-Fi page keeps the scanner on while it is open. Bluetooth paired and nearby rows come from the live BlueZ list. Turning a radio on queues a network snapshot.
- Touchpad and mouse-wheel scrolling in prefs panes. One `PrefsFlickable` handles the wheel on the viewport. `WheelHandler` never received those events here. Based on work by Fred Nix. ([#8](https://github.com/csfh/atmos/pull/8), [#6](https://github.com/csfh/atmos/issues/6))
- The wheel `MouseArea` used `anchors.fill` on a Flickable child, which Qt left at 0×0. It now binds `width` and `height` to the viewport.
- `set-idle.sh` and `set-bar-widget.sh` default `OMARCHY_PATH` before sourcing `omarchy-shell-config`, so a write outside a desktop session still works. ([#10](https://github.com/csfh/atmos/issues/10))
- A failed `hyprctl reload` no longer fails a sentinel write that already landed. ([#11](https://github.com/csfh/atmos/issues/11))
- Failed `omarchy` jobs show stdout as well as stderr, because the CLI prints errors on stdout. ([#12](https://github.com/csfh/atmos/issues/12))

## [v0.0.1-alpha.7] - 2026-09-04

### Added

- Failed settings work opens a centered **Error** dialog. Copy puts the message on the clipboard. Dismiss clears it. **Ask my Agent to work on this** launches the default coding agent with that error, the same path as Omarchy's crash toast (`omarchy agent prompt`).
- **Debug** at the bottom of System. Show error paints a sample `lastError` so you can try the dialog. Find a setting does not list it.
- GitHub Actions runs `./tests/run` on pull requests and on pushes to `main` and `alpha`. The live Omarchy snapshot step stays skipped on those runners.
- `tests/compile-python` parses `scripts/*.py` (ast and tabnanny) from pre-commit and `./tests/run`.

### Changed

- Appearance and the other look hubs (Displays, Windows, Bar, Notifications, Idle) read a look snapshot first, then `rest`. The look dump now includes bar, idle, Hypr look, monitors, DND, and reminders. Network, Disks, Accounts, and System each have their own snapshot group before `rest`.
- File watches enqueue `look`, `rest`, or `all` by path. A face or hostname change does not rerun hardware and disk inventory.
- Account name, host, face, and user lists live in `AccountsStore`. Omarchy still exposes the same properties. Those files are watched on the store, not through a full snapshot.
- Find a setting keeps one `SearchIndex.js serve` process for the pane and sends queries on stdin.
- Accessibility text size, animations, cursor hide/size, and touchscreen are shared `pages/rows` components used from Appearance, Windows, and Displays.
- Parser tests are split along `services/*.js`. `./tests/run` loops `tests/*.test.js`.
- The Face row always says Omarchy's greeter does not draw the file. The sidebar name and `user@host` lines keep a fixed height while snapshot data arrives.

## [v0.0.1-alpha.6] - 2026-09-04

### Added

- **Accounts** hub after Security. This account has a PNG or JPEG face (`~/.face.icon` and AccountsService), full name, and password. Users lists human logins (UID 1000 and up). Add copies `/etc/skel` and can put the login in wheel. Remove deletes the home directory. You cannot remove the session you are in. Groups shows wheel, docker, and extra groups. Select a group and toggle members. You cannot drop this session from wheel or delete wheel and docker. Omarchy's greeter still does not draw faces.
- Sidebar clusters with muted labels: Desktop, Controls, Machine, Apps, Admin. Remix line icons on each hub. Search flattens the list.
- Sidebar header: a round face, full name, and `user@hostname`. An empty face opens the image picker. The name opens Accounts.

### Changed

- Full name lives on Accounts. System stays the machine (hostname, locale, clock, updates).
- Root work asks for your password in an Atmos dialog and runs `sudo -S`. After that, sudo stays unlocked for the minutes on Security. pkexec is still the fallback when stdin cannot supply a password.

### Fixed

- Enabling sudo mode opened Polkit with the raw `bash -c` line from `set-passwordless-sudo.sh`.
- The sidebar photo stayed square because `clip` plus `radius` does not round an Image. It is masked with `MultiEffect` the same way Omarchy's image picker is.

## [v0.0.1-alpha.5] - 2026-09-03

### Added

- **Reset Atmos** on System. It strips Atmos-managed Hyprland look, input, autostart, bindings, and extra window-rule sentinels, keeps the floating window, and leaves theme, wallpaper, and `shell.json` alone. It also deletes `~/.cache/atmos/search.sqlite`.
- Remix Icon line SVGs for About, back, and row chevrons. They fill with the current theme (muted, foreground, or accent).
- **Scroll inertia** on Input → Pointer. Writes Hyprland `input.emulate_discrete_scroll` into the Atmos input sentinel: Smooth (`0`) keeps high-resolution wheel motion, Default (`1`) is Hyprland’s usual handling, Stepped (`2`) turns the wheel into clicks.
- A sudo-mode prompt before commands that need root (hostname, locale, timezone, NTP, layout, full name, pacman downloads, SSH, Snapper, TRIM, LUKS, snapshots, hibernation, updates, firmware, channel, Plymouth, fingerprint/FIDO2, Docker, Tailscale, Voxtype, hybrid GPU, software installs, and the other `pkexec` / `omarchy` root jobs). Confirming enables Omarchy passwordless sudo for the minutes set on Security. Scripts run through `scripts/as-root.sh` (passwordless `sudo` when that drop-in is on, otherwise `pkexec`).

### Changed

- Switching theme in Atmos paints from the theme’s `colors.toml` and `shell.toml` immediately, then starts `omarchy theme set` in the background the same way Omarchy’s Switch theme action does.
- Current theme maps `theme.name` slugs (`miasma`) onto the display names in the select (`Miasma`).
- Volume and display brightness sliders follow the pointer while dragged, keep the `%` caption, and write at most every 100ms, then again on release.
- An outside Omarchy Switch theme updates Atmos chrome and Current theme. FileView cannot follow `omarchy-theme-set` replacing `~/.local/state/omarchy/current/theme`, so Atmos watches that directory with `inotifywait` and re-reads `theme.name` on a short poll.

### Fixed

- Binding loop on `errorBanner` height (`errorText` no longer `anchors.fill`s the parent whose height it also drives). ([#4](https://github.com/csfh/atmos/pull/4), [#3](https://github.com/csfh/atmos/issues/3))
- `scripts/snapshot.sh` aborted under `set -euo pipefail` when bluetooth jq indexed `.address` against the connected-address array, or when a best-effort text-size, brightness, wifi-iface, or timezone probe failed. ([#5](https://github.com/csfh/atmos/pull/5), [#2](https://github.com/csfh/atmos/issues/2))
- Remix glyphs stayed off-theme because `Image` plus `MultiEffect` never saw `currentColor`. `PrefsIcon` draws the SVG paths as Qt Shapes and binds `fillColor`.
- Scroll inertia did not land in `~/.config/hypr/input.lua`. The live writer is `scripts/hypr-sentinel.py`, not the JS serializer used in tests.

## [v0.0.1-alpha.4] - 2026-09-03

### Added

- Settings search through a SQLite index of hub and `PrefsRow` haystacks (`node:sqlite` under `~/.cache/atmos/search.sqlite`, or `ATMOS_SEARCH_INDEX`). Find a setting no longer loads every page. Snapshot JSON can fill derived state in the same cache. The file is a cache only; settings still write through `omarchy` and Hyprland sentinels.
- oxlint and oxfmt on `services/` and `tests/`, run from `./tests/run`. Commits fail those checks via `.githooks/pre-commit` (`npm prepare` and `scripts/install-git-hooks.sh` set `core.hooksPath`).

### Changed

- Appearance (and other look hubs) queue a fast look snapshot first, then the full read, on the same lock as mutations. Partial JSON merges so a later read does not blank earlier fields. First paint no longer sets a window-wide busy flag.
- Every setting write goes through one I/O queue. Waiting writes coalesce by key. Toggles, selects, and spin boxes hold the chosen value until the worker applies it.

### Removed

- The global Updating banner. Controls enable from their own data and `jobBusy`.

### Fixed

- Brightness writes no longer kick a full snapshot that held the lock and overwrote the slider. Same-monitor writes coalesce; a snapshot that started before a later write is dropped.
- Sliders snapped back to the old model value on release before the queued write applied. The thumb holds the dropped value until `root.value` matches it.
- Theme/app removes, keyboard backlight, hooks, reminders, Wi-Fi QR, and reconstructed autostart, bindings, and windows lists were still assigning Omarchy properties off-queue.

## [v0.0.1-alpha.3] - 2026-09-03

### Fixed

- Super+Space (and the desktop file) opened nothing useful: `~/.local/bin/atmos` was a symlink, so the launcher treated `~/.local` as the app root. Install now writes a wrapper that `exec`s `~/.local/share/atmos/bin/atmos`, and the desktop `Exec`/`TryExec` point at that staged binary. `bin/atmos` resolves through `readlink -f` so a remaining symlink still finds `shell.qml`.

## [v0.0.1-alpha.2] - 2026-09-03

### Fixed

- A leftover `omarchy-prefs:input` sentinel could leave a second three-finger workspace swipe that shadowed the Atmos one. Applying or resetting the Atmos input block now strips those legacy look/input markers.

### Removed

- Injecting Atmos into Omarchy menu slots (`packaging/omarchy-menu.jsonc`). Install only stages the desktop launcher.

## [v0.0.1-alpha.1] - 2026-09-03

First public alpha. Standalone [Quickshell](https://quickshell.org) preferences window for [Omarchy](https://omarchy.org). Theme colors come from the current Omarchy theme. Mutations go through `omarchy` commands and Hyprland drop-ins (`~/.config/hypr/atmos.lua` with `-- atmos:* begin/end` sentinels). There is no private prefs store.

### Added

- Hubs: Appearance, Displays, Hardware, Windows, Input, Accessibility, Sound, Capture, Disks, Bar, Notifications, Defaults, Applications, Software, Network, Power, Idle and lock, Security, Hooks, System. Search is a Find-a-setting overlay over those hubs. Some hubs have subpages (background, boot, wifi, bluetooth, bindings, rules).
- Hardware inventory for GPU, CPU, NPU, memory, chipset, DMI, USB, NIC, and related units (`scripts/hw-inventory.py`). Disk inventory, Snapper, LUKS, and hibernation on Disks. Autostart on Applications.
- XDG install: `curl -fsSL https://raw.githubusercontent.com/csfh/atmos/alpha/install.sh | bash` (or `./install.sh` from a clone). Stages the app under `~/.local/share/atmos`, a launcher under `~/.local/bin`, a desktop file, and the Hyprland drop-in. System → Atmos Check/Update follows the **alpha** git branch.
- Keyboard use on controls (tab focus and activation). File watching of Omarchy/Hyprland paths so outside changes can refresh the snapshot. Shared page routing and content-column layout.
- MIT license. Contributions assign copyright to Christoffer Hallas ([CLA](CLA.md)).

[v0.1.0-rc.2]: https://github.com/csfh/atmos/compare/v0.1.0-rc.1...v0.1.0-rc.2
[v0.1.0-rc.1]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.24...v0.1.0-rc.1
[v0.0.1-alpha.24]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.23...v0.0.1-alpha.24
[v0.0.1-alpha.23]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.22...v0.0.1-alpha.23
[v0.0.1-alpha.22]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.21...v0.0.1-alpha.22
[v0.0.1-alpha.21]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.20...v0.0.1-alpha.21
[v0.0.1-alpha.20]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.19...v0.0.1-alpha.20
[v0.0.1-alpha.19]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.18...v0.0.1-alpha.19
[v0.0.1-alpha.18]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.17...v0.0.1-alpha.18
[v0.0.1-alpha.17]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.16...v0.0.1-alpha.17
[v0.0.1-alpha.16]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.15...v0.0.1-alpha.16
[v0.0.1-alpha.15]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.14...v0.0.1-alpha.15
[v0.0.1-alpha.14]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.13...v0.0.1-alpha.14
[v0.0.1-alpha.13]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.12...v0.0.1-alpha.13
[v0.0.1-alpha.12]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.11...v0.0.1-alpha.12
[v0.0.1-alpha.11]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.10...v0.0.1-alpha.11
[v0.0.1-alpha.10]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.9...v0.0.1-alpha.10
[v0.0.1-alpha.9]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.8...v0.0.1-alpha.9
[v0.0.1-alpha.8]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.7...v0.0.1-alpha.8
[v0.0.1-alpha.7]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.6...v0.0.1-alpha.7
[v0.0.1-alpha.6]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.5...v0.0.1-alpha.6
[v0.0.1-alpha.5]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.4...v0.0.1-alpha.5
[v0.0.1-alpha.4]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.3...v0.0.1-alpha.4
[v0.0.1-alpha.3]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.2...v0.0.1-alpha.3
[v0.0.1-alpha.2]: https://github.com/csfh/atmos/compare/v0.0.1-alpha.1...v0.0.1-alpha.2
[v0.0.1-alpha.1]: https://github.com/csfh/atmos/releases/tag/v0.0.1-alpha.1
