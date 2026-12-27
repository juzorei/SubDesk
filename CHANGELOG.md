# Changelog

All notable changes to SubDesk are documented in this file.
The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/).

## [Unreleased]

### Fixed
- Report all `doctor` checks on partial failure and reject a directory in place of `mstsc.exe`.
- Align session columns by display width for wide characters and combining marks.
- Publish RDP profiles only after a complete write and avoid overwriting a concurrent default profile.
- Reject directories before launching the RDP client and distinguish Win32 codes from other HRESULTs.

## [1.0.0] - 2026-12-23

### Added
- `status [--json]` child-session state report with current session and session count.
- `doctor` environment check for child sessions and `mstsc.exe` availability.
- `enable` / `disable` commands backed by Windows Terminal Services child-session APIs.
- `sessions` listing with protocol and state for local WTS sessions.
- `logoff <id> --yes` with explicit confirmation.
- `rdp-file` profile generator for localhost with width, height and optional audio settings.
- `connect` launcher for `mstsc.exe` with `--dry-run` support.
- Unit tests for CLI parsing, RDP profile generation and WTS helpers; CI on Windows and Linux.

### Changed
- Version 1.0.0.
