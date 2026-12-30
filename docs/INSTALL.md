# Install

Grab the file for your platform from the
[Nightly-Rolling release](https://github.com/NanashiTheNameless/VRCX-0-Nanashi/releases/tag/Nightly-Rolling):

| Platform          | File                                                |
| ----------------- | --------------------------------------------------- |
| Windows           | `VRCX-0-Nanashi_<version>_windows_x86_64_setup.exe` |
| macOS (Universal) | `VRCX-0-Nanashi_<version>_macos_universal.dmg`      |
| Linux (AppImage)  | `VRCX-0-Nanashi_<version>_linux_x86_64.AppImage`    |

macOS packages can show up later than the rest of a release; see
[Why macOS shows up late](#why-macos-shows-up-late).

Each nightly release also carries the Self-hosted Recorder for Linux servers as
`vrcx-0-logger_<version>_linux_x86_64` and `vrcx-0-logger_<version>_linux_aarch64`, and for
Windows as `vrcx-0-logger_<version>_windows_x86_64.exe`. On Linux, most people should use the
install script or Docker image described in the [recorder guide](RECORDER.md)
instead of the bare binary.

New builds use NamelessNanashi's self-signed identity. This does not establish
Microsoft or Apple trust: Windows SmartScreen can still warn, and on macOS a
blocked first launch still needs **System Settings > Privacy & Security > Open
Anyway**.

Release downloads include matching `.nn-signature` files. Verify a download with
OpenSSL and a trusted copy of the public key in `signing/release-public-key.pem`:

```bash
openssl dgst -sha256 -verify NamelessNanashi-release-public-key.pem -signature DOWNLOAD.nn-signature DOWNLOAD
```

Success prints `Verified OK`. The release also includes the public key as
`NamelessNanashi-release-public-key.pem`; compare it with a copy you already
trust before using it to verify files. These signatures are separate from the
in-app updater's existing signatures.

## Why macOS shows up late

Windows and Linux packages are released the moment they build. macOS is not
allowed to hold them up, because GitHub's macOS runners are the worst part of
this entire pipeline: slow to start, slower to build, frequently never picked up
at all, and prone to falling over halfway through for no reason anyone can
explain. Letting a release wait on them would mean letting a coin flip decide
whether anyone gets an update today.

So macOS builds run on their own and are added to a release after it is
already published. When GitHub cannot be bothered to hand out a macOS runner at
all (often), [retry-unacquired-runners](../.github/workflows/retry-unacquired-runners.yml)
re-runs just the failed macOS jobs, and the packages are added to that release
whenever they finally finish. A macOS job that gets a runner and then dies
anyway can be brought back with "Re-run failed jobs", with the same result.
Installed macOS builds only update to releases that include macOS. If the
newest release has no `.dmg` yet, grab one from an earlier
[release](https://github.com/NanashiTheNameless/VRCX-0-Nanashi/releases), or
wait for the runners to wake up.

## In-app updates

Settings > System > Updates controls automatic checks: Off, Notify only, Auto
download, or Auto install on startup. Manual checks still work when automatic
checks are off. Auto install on startup installs an available update only during
the startup check; opening the updater or a later background check does not trigger
an automatic installation.

The updater immediately offers an update already found in the background while
checking again. If that check fails, the known update remains available. You can
also select a compatible version to reinstall or downgrade.

Verified downloads of newer versions survive restarts and are checked against the
release signature before reuse and installation. Partial or invalid downloads are
discarded. Stalled connections time out so you can retry.

## Upgrading from older builds

An existing fork profile always takes priority. During normal startup with no fork profile, the app
automatically imports upstream VRCX-0 first, then original VRCX. It follows
upstream VRCX-0's custom data-directory pointer and VRCX's custom database
location, including supported Wine installations on Linux. The source is read
only. Interrupted imports resume, and conflicting files are never overwritten.
Corrupt databases, unsupported newer VRCX schemas and missing custom databases
stop the import with an error instead of silently creating an empty profile.

When the source keeps its data in a custom location, the app asks where to keep
its own data before importing:

- **Default**: the standard data folder.
- **Automatic**: the custom location with its `VRCX-0` folder renamed to
  `VRCX-0-Nanashi` (for example `D:\Apps\VRCX-0` becomes
  `D:\Apps\VRCX-0-Nanashi`). Shown only when the path has a folder named
  `VRCX-0`.
- **Choose folder...**: any other folder, which must be separate from the
  source's folder.

Closing the prompt keeps the default. The choice becomes the data location, which
can be changed later in Settings > Advanced > Storage & cleanup > Data location.
An explicit `--data-dir` stays isolated: existing files there migrate, and an
empty directory starts a separate profile.

From 3.0.1, the desktop executable is `VRCX-0-Nanashi` (`.exe` on Windows).
The first launch copies `VRCX-0.sqlite3` and `VRCX-0.json` to
`VRCX-0-Nanashi.sqlite3` and `VRCX-0-Nanashi.json` in the same data directory.
The SQLite snapshot includes committed WAL data and must pass an integrity
check before it becomes active. The original files remain for recovery.
Older exports and profile backups remain importable. The updater blocks all
releases with a base version below 3.0.1, including older nightly builds.
Autostart entries are refreshed when the updated app starts.

History Sync waits until the database upgrade completes successfully. It stays paused if
an upgrade fails or the database belongs to an unsupported newer build.

## Opening a database from a newer build

If a newer build has already upgraded your database, startup stops before changing it.
Choose **Update to latest version** to install the latest compatible nightly and restart.
If an in-app update is unavailable or fails, the fork's releases page opens in your browser.
Preview and Dev Kit builds also use the releases page because in-app updates are disabled.

**Start with new database** is a secondary recovery option and requires confirmation. It
archives the current database and failed upgrade files in a recovery folder, then restarts
with an empty database. Settings, local history, and saved accounts from the old database
will not appear in the new one.

## Windows startup

If WebView2 reports that its data folder is still in use or a resource is busy,
the app retries opening its window up to 10 times, half a second apart. This can
help when restarting just after closing the app.

## macOS

VRChat itself does not run on macOS, but the app works with VRChat for Windows run through
Obelisk (a Wine wrapper). It finds Obelisk's VRChat installation and logs, so the Game Log,
launching and closing VRChat, focusing its window, and the app launcher work as they do on
Windows. VRChat runs in desktop mode only, so VR overlay settings are hidden. Chatbox can read
the track playing in supported media players (macOS asks once for permission to control them)
and show GPU use, VRAM and temperature. The menu bar icon is monochrome and follows the
system's light or dark menu bar.

## Linux

The system tray uses the desktop's StatusNotifierItem support over D-Bus; an
AppIndicator library is no longer required. If the tray cannot be created, the app
continues running without it.

On first launch, the AppImage removes its build version from the standard download
filename, leaving `VRCX-0-Nanashi_linux_x86_64.AppImage`. Custom filenames are kept,
and an existing file with the destination name is never replaced.

Hardware acceleration for the app interface is off by default. Turn it on under
**Settings > System > Hardware acceleration (experimental)**; if the interface doesn't
display properly, the app turns it back off automatically. NVIDIA GPUs on X11 or Hyprland
usually cannot use it. Forcing compatibility with
`WEBKIT_DISABLE_DMABUF_RENDERER=1` leaves this option visible but grayed out, with a note
explaining why it cannot be changed.

Chatbox can show the track playing in media players that support MPRIS, the standard Linux
media controls (Spotify, VLC and most browsers, for example). It reads them over the D-Bus
session bus and needs no extra setup.

[Back to the README](../README.md)
