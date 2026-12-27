# <img src="assets/orbit.svg" width="34" height="34" alt="" align="absmiddle"> SubDesk

[![CI](https://github.com/juzorei/SubDesk/actions/workflows/ci.yml/badge.svg?branch=main)](https://github.com/juzorei/SubDesk/actions/workflows/ci.yml)
[![License: AGPL-3.0-only](https://img.shields.io/badge/license-AGPL--3.0--only-blue.svg)](LICENSE)
[![Rust](https://img.shields.io/badge/rust-stable-orange.svg)](https://www.rust-lang.org/)

Windows CLI for running apps, scripts and automation in a separate local child session (RDP session) without taking mouse or keyboard focus from the main desktop.

## Why SubDesk

- Keep automation and scripts off the main desktop.
- Inspect and manage Windows child sessions from one small CLI.
- Generate a localhost `.rdp` profile and launch `mstsc.exe`.
- No installer, service, Electron shell or background agent.

## Features

- `status [--json]` — child-session state, current session, session count.
- `doctor` — check child sessions and `mstsc.exe` availability.
- `enable` / `disable` — toggle Windows child sessions through WTS APIs.
- `sessions` — list WTS sessions with protocol and state.
- `logoff <id> --yes` — log off a session with explicit confirmation.
- `rdp-file` — generate a `.rdp` profile for `localhost`.
- `connect` — launch `mstsc.exe`, with `--dry-run`.

## Installation

Prebuilt Windows archives are attached to [GitHub Releases](https://github.com/juzorei/SubDesk/releases) as `subdesk-vX.Y.Z-x86_64-pc-windows-msvc.zip` together with a `subdesk-vX.Y.Z-SHA256SUMS.txt` checksum file. Extract the archive and place `subdesk.exe` on your `PATH`.

To build from source with a stable Rust toolchain:

```powershell
git clone https://github.com/juzorei/SubDesk.git
cd SubDesk
cargo build --release --locked
```

## Quick start

```powershell

.\target\release\subdesk.exe status
.\target\release\subdesk.exe sessions
.\target\release\subdesk.exe rdp-file --width 1920 --height 1080 --audio
.\target\release\subdesk.exe connect --dry-run
```

## Commands

| Command | Purpose |
| --- | --- |
| `subdesk status [--json]` | Show child-session status |
| `subdesk doctor` | Check environment and `mstsc.exe` |
| `subdesk enable` | Enable child sessions |
| `subdesk disable` | Disable child sessions |
| `subdesk sessions` | List local WTS sessions |
| `subdesk logoff <id> --yes` | Log off a session |
| `subdesk rdp-file [--output PATH] [--width N] [--height N] [--audio]` | Generate `.rdp` profile |
| `subdesk connect [--rdp-file PATH] [--dry-run]` | Launch `mstsc.exe` |

## How it works

SubDesk uses the Windows Terminal Services API (`WTSEnableChildSessions`, `WTSEnumerateSessions`, `WTSLogoffSession`, etc.) and starts `mstsc.exe` with a generated `.rdp` file pointing at `localhost`.

`doctor` reports all checks even if one Windows query fails. A failed query or a missing or non-file `mstsc.exe` gives a nonzero exit code. Disabled child sessions alone produce a hint; the command does not change any settings. `sessions` aligns names by terminal display width.

`rdp-file` stages a complete profile in the destination directory before replacing an existing file. `connect` requires a regular file; it only creates a missing default profile and never overwrites one that appeared concurrently. `--dry-run` prints the command without checking or writing the profile.

## Requirements

- Windows with child sessions supported by the edition and policy.
- Rust 1.89+ to build.
- Non-Windows builds compile, but session commands return a Windows-only error.

## Limitations

- Connects through `mstsc.exe`; direct `ConnectToChildSession` ActiveX mode is not implemented.
- Child sessions are not a sandbox.
- No in-session command runner or GUI yet.

## Development

```bash
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

## License

AGPL-3.0-only. See [`LICENSE`](LICENSE).
