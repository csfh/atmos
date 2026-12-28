# Releasing Atmos

Releases are made on your own machine with `just release`. Nothing is built or published by GitHub.

- [A normal release](#a-normal-release)
- [Moving people from the original Atmos](#moving-people-from-the-original-atmos)

## A normal release

You need Docker, and `gh` signed in to GitHub.

1. Raise the version in `Cargo.toml`, build once so that `Cargo.lock` follows, then commit and push.
2. Run `just release`. It runs all tests, builds for x86_64 and ARM, and publishes `v<version>` with the checksums.
   From any branch but `main` it is a **pre-release**, which nobody is offered. Give a candidate a number of its own,
   such as `0.5.0-rc.1`: whoever has it is then updated to `0.5.0`.
3. Try it:

   ```sh
   ATMOS_RELEASES=https://api.github.com/repos/csfh/atmos/releases/tags/v0.5.0 atmos update
   ```

4. Give it to everybody:

   ```sh
   gh release edit v0.5.0 --prerelease=false --latest
   ```

Atmos only ever updates to the release that GitHub marks as the **latest**. It never goes back to an older one.
People get it with `atmos update`.

## Moving people from the original Atmos

The original is the Quickshell app, versions 0.4.0 and older. It updates from the `stable` branch and builds
itself from what is there, so it can't install this Atmos. It first needs 0.4.1, a last version of the original
whose updater can. People press Update twice.

### What they see

**1. From 0.4.0 to 0.4.1.** In System → Atmos they press Check, then Update. They get 0.4.1 from `stable`. It is
the same app, but its updater asks GitHub for the latest release first.

**2. From 0.4.1 to this Atmos.** Opening System checks for it. Once the latest release has a build for their
machine, it says "Atmos 0.5.0 is a new app that replaces this one. Your settings stay." When they press Update and
confirm:

1. The download is checked against its checksum. If it is damaged, nothing changes.
2. The old window closes, its services stop, and the old app is moved aside.
3. This Atmos is installed in its place, with the same `atmos` command and launcher entry, and its service starts.
4. If that worked, the old app is deleted and the new window opens. If not, the old app is put back and a
   notification says why.

Until such a release is out, and for anybody offline, 0.4.1 follows `stable` as 0.4.0 does.

### What carries over

| | |
|---|---|
| Settings | Stay. They are in people's own configuration files. |
| Favorites | Are lost. |
| Connected AI agents | Should keep working, but the Agentic page shows them as not connected. |

### Launching it

Do these in order.

1. **Put 0.4.1 on `stable`.** It is one commit on top of `stable`, on the local branch `stable-next`. This is safe
   to do early, as nothing changes for people until step 4.

   ```sh
   git push origin stable-next:stable
   ```

   Don't tag it. People get it from the branch, so it needs no release. A tag would make GitHub publish one, from
   the workflow that is still on that branch, and that could take the place of 0.5.0 as the latest.

2. **Publish 0.5.0-rc.2 as a pre-release** with `just release` on `rune`.

3. **Try the switch on a real desktop** with 0.4.1 installed, in a terminal:

   ```sh
   export ATMOS_RELEASES=https://api.github.com/repos/csfh/atmos/releases/tags/v0.5.0-rc.2
   ~/.local/share/atmos/bin/ratmos task update-atmos check
   ~/.local/share/atmos/bin/ratmos task update-atmos apply
   ```

   So far it was only rehearsed in a sealed home, with stand-ins for the system services and without windows. Look
   at whether the old window closes, the new one opens, the settings are as they were, and no `ratmos` service is
   left in `systemctl --user list-units --all 'ratmos*'`.

4. **Release 0.5.0 and mark it as the latest.** Raise the version to `0.5.0`, commit, push and run `just release`. Then
   comes the switch: from now on everybody on 0.4.1 is offered it.

   ```sh
   gh release edit v0.5.0 --prerelease=false --latest
   ```

5. **Replace `install.sh` on `stable`** with the one from `rune`, so that the old install command gets new people
   this Atmos. Before step 4 it would find nothing to install.

### If something is wrong

Make 0.4.0 the latest release again, as it is today. Nobody else is offered the switch then. Whoever has switched stays on 0.5.0.

```sh
gh release edit v0.4.0 --latest
```

### Afterwards

- Keep the `stable` branch, with the original on it. Whoever still has 0.4.0 needs it to get to 0.4.1.
- Never point `stable` at `rune`. The original's updater would refuse it with "not an Atmos source tree".
- Every later release has to have the builds for x86_64 and ARM and be marked as the latest, or people on 0.4.1
  are no longer offered the switch.
