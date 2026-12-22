# SubDesk

Windows CLI for running apps, scripts and automation in a separate local child session (RDP session) without taking mouse or keyboard focus from the main desktop.

## Commands

```text
subdesk status
subdesk enable
subdesk disable
subdesk sessions
subdesk logoff <session-id> --yes
subdesk rdp-file [--output PATH] [--width 1920] [--height 1080] [--audio]
subdesk connect [--rdp-file PATH] [--dry-run]
```

## Build

```bash
cargo build --release
```

## Notes

- Uses Windows WTS APIs and `mstsc.exe`.
- Child sessions depend on Windows edition and policy.
- Not a sandbox.
- Non-Windows builds compile, but session commands return a Windows-only error.

## Limitations

- Connects through `mstsc.exe`; direct `ConnectToChildSession` ActiveX mode is not implemented.
- No in-session command runner or GUI yet.

## License

AGPL-3.0-only. See `LICENSE`.
