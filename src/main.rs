// SPDX-FileCopyrightText: 2026 juzorei
// SPDX-License-Identifier: AGPL-3.0-only

//! SubDesk: run apps and automation in a separate local Windows child session.

mod rdp;
mod wts;

use std::io::ErrorKind;
use std::path::{Path, PathBuf};
use std::process::{Command as ProcessCommand, ExitCode};

use anyhow::{Context, Result, bail};
use clap::{Parser, Subcommand};

const DEFAULT_RDP_FILE: &str = "subdesk.rdp";
const PLATFORM_ERROR: &str = "SubDesk supports Windows only";

#[derive(Debug, Parser, PartialEq, Eq)]
#[command(
    name = "subdesk",
    version,
    about = "Run apps, scripts, and automation in a separate local Windows child session",
    long_about = None
)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Debug, Subcommand, PartialEq, Eq)]
enum Commands {
    /// Show child-session support, current session id, and session count
    Status {
        /// Print machine-readable JSON
        #[arg(long)]
        json: bool,
    },
    /// Check the environment and report common setup problems
    Doctor,
    /// Enable Windows child sessions
    Enable,
    /// Disable Windows child sessions
    Disable,
    /// List local WTS sessions
    Sessions,
    /// Log off a local WTS session
    Logoff {
        /// Numeric WTS session id
        session_id: u32,
        /// Confirm that the session should be logged off
        #[arg(long)]
        yes: bool,
    },
    /// Generate a localhost .rdp profile
    RdpFile {
        /// Destination path for the generated profile
        #[arg(long, value_name = "PATH", default_value = DEFAULT_RDP_FILE)]
        output: PathBuf,
        /// Desktop width in pixels (640-8192)
        #[arg(
            long,
            value_name = "PIXELS",
            default_value_t = rdp::DEFAULT_WIDTH,
            value_parser = rdp::parse_width
        )]
        width: u32,
        /// Desktop height in pixels (480-8192)
        #[arg(
            long,
            value_name = "PIXELS",
            default_value_t = rdp::DEFAULT_HEIGHT,
            value_parser = rdp::parse_height
        )]
        height: u32,
        /// Enable audio playback and microphone redirection
        #[arg(long)]
        audio: bool,
    },
    /// Launch mstsc.exe with an RDP profile
    Connect {
        /// Use an existing .rdp file instead of the default subdesk.rdp
        #[arg(long, value_name = "PATH")]
        rdp_file: Option<PathBuf>,
        /// Print the mstsc.exe command without creating files or launching anything
        #[arg(long)]
        dry_run: bool,
    },
}

fn main() -> ExitCode {
    let cli = Cli::parse();
    match run(cli) {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("error: {error:#}");
            ExitCode::FAILURE
        }
    }
}

fn run(cli: Cli) -> Result<()> {
    ensure_supported_platform()?;

    match cli.command {
        Commands::Status { json } => show_status(json),
        Commands::Doctor => doctor(),
        Commands::Enable => set_child_sessions(true),
        Commands::Disable => set_child_sessions(false),
        Commands::Sessions => show_sessions(),
        Commands::Logoff { session_id, yes } => request_logoff(session_id, yes),
        Commands::RdpFile {
            output,
            width,
            height,
            audio,
        } => write_rdp_file(&output, width, height, audio),
        Commands::Connect { rdp_file, dry_run } => connect(rdp_file.as_deref(), dry_run),
    }
}

fn ensure_supported_platform() -> Result<()> {
    if cfg!(windows) {
        Ok(())
    } else {
        bail!(PLATFORM_ERROR)
    }
}

fn show_status(json: bool) -> Result<()> {
    let enabled = wts::child_sessions_enabled()?;
    let current_session = wts::current_session_id()?;
    let session_count = wts::list_sessions()?.len();

    if json {
        println!(
            "{{\"child_sessions_enabled\":{},\"current_session\":{},\"session_count\":{}}}",
            enabled, current_session, session_count
        );
        return Ok(());
    }

    println!(
        "Child sessions: {}",
        if enabled { "enabled" } else { "disabled" }
    );
    println!("Current session: {current_session}");
    println!("Sessions: {session_count}");
    Ok(())
}

fn mstsc_path() -> PathBuf {
    std::env::var_os("SystemRoot")
        .map(PathBuf::from)
        .map(|root| root.join("System32").join("mstsc.exe"))
        .unwrap_or_else(|| PathBuf::from("mstsc.exe"))
}

fn doctor() -> Result<()> {
    write_doctor(
        std::io::stdout().lock(),
        wts::child_sessions_enabled().map_err(Into::into),
        wts::current_session_id().map_err(Into::into),
        wts::list_sessions()
            .map(|sessions| sessions.len())
            .map_err(Into::into),
        &mstsc_path(),
    )
}

fn write_doctor(
    mut out: impl std::io::Write,
    enabled: Result<bool>,
    current_session: Result<u32>,
    session_count: Result<usize>,
    mstsc: &Path,
) -> Result<()> {
    writeln!(out, "SubDesk doctor")?;
    writeln!(out, "platform: Windows")?;
    let disabled = matches!(enabled, Ok(false));
    let mut failed = false;
    for (label, result) in [
        (
            "child_sessions",
            enabled.map(|v| if v { "enabled" } else { "disabled" }.to_string()),
        ),
        ("current_session", current_session.map(|id| id.to_string())),
        ("sessions", session_count.map(|n| n.to_string())),
    ] {
        match result {
            Ok(value) => writeln!(out, "{label}: {value}")?,
            Err(err) => {
                failed = true;
                writeln!(out, "{label}: error: {err:#}")?;
            }
        }
    }
    let client_error = match mstsc.metadata() {
        Ok(meta) if meta.is_file() => None,
        Ok(_) => Some("not a file".to_owned()),
        Err(err) if err.kind() == ErrorKind::NotFound => Some("missing".to_owned()),
        Err(err) => Some(format!("error: {err}")),
    };
    writeln!(
        out,
        "mstsc: {} ({})",
        mstsc.display(),
        client_error.as_deref().unwrap_or("found")
    )?;
    if disabled {
        writeln!(out, "hint: run `subdesk enable` to enable child sessions")?;
    }
    if client_error.is_some() {
        writeln!(
            out,
            "hint: check the Remote Desktop Connection installation (mstsc.exe)"
        )?;
    }
    if failed || client_error.is_some() {
        bail!("one or more SubDesk checks failed");
    }
    Ok(())
}

fn set_child_sessions(enable: bool) -> Result<()> {
    wts::set_child_sessions_enabled(enable)?;
    println!(
        "Child sessions {}.",
        if enable { "enabled" } else { "disabled" }
    );
    Ok(())
}

fn show_sessions() -> Result<()> {
    let sessions = wts::list_sessions()?;
    println!("{}", wts::format_sessions_table(&sessions));
    Ok(())
}

fn request_logoff(session_id: u32, confirmed: bool) -> Result<()> {
    if !confirmed {
        bail!(
            "refusing to log off session {session_id} without confirmation; pass --yes to proceed"
        );
    }

    wts::logoff_session(session_id, false)?;
    println!("Logoff requested for session {session_id}.");
    Ok(())
}

fn write_rdp_file(path: &Path, width: u32, height: u32, audio: bool) -> Result<()> {
    let profile = rdp::RdpProfile::new(width, height, audio).map_err(anyhow::Error::msg)?;
    rdp::write_profile(path, &profile)
        .with_context(|| format!("failed to write RDP file '{}'", path.display()))?;
    println!("RDP file written to {}", path.display());
    Ok(())
}

fn connect_profile_path(rdp_file: Option<&Path>) -> PathBuf {
    rdp_file
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from(DEFAULT_RDP_FILE))
}

fn dry_run_line(rdp_file: Option<&Path>) -> String {
    rdp::format_mstsc_command(&connect_profile_path(rdp_file))
}

fn connect(rdp_file: Option<&Path>, dry_run: bool) -> Result<()> {
    let profile_path = connect_profile_path(rdp_file);

    if dry_run {
        println!("{}", dry_run_line(rdp_file));
        return Ok(());
    }

    prepare_profile(&profile_path, rdp_file.is_none())?;
    launch_mstsc(&profile_path)
}

fn prepare_profile(profile_path: &Path, auto_create: bool) -> Result<()> {
    match profile_path.metadata() {
        Ok(metadata) if metadata.is_file() => return Ok(()),
        Ok(_) => bail!("RDP path '{}' is not a file", profile_path.display()),
        Err(err) if err.kind() == ErrorKind::NotFound => {}
        Err(err) => {
            return Err(err).with_context(|| {
                format!("failed to inspect RDP file '{}'", profile_path.display())
            });
        }
    }
    if !auto_create {
        bail!(
            "RDP file '{}' does not exist; create it first with `subdesk rdp-file --output \"{}\"`",
            profile_path.display(),
            profile_path.display()
        );
    }
    rdp::create_default_profile(profile_path).with_context(|| {
        format!(
            "failed to create default RDP file '{}'",
            profile_path.display()
        )
    })?;
    println!("Generated default RDP file: {}", profile_path.display());
    Ok(())
}

fn launch_mstsc(profile_path: &Path) -> Result<()> {
    match ProcessCommand::new(rdp::MSTSC_PROGRAM)
        .arg(profile_path)
        .spawn()
    {
        Ok(_child) => {
            println!(
                "Launched {} with {}",
                rdp::MSTSC_PROGRAM,
                profile_path.display()
            );
            Ok(())
        }
        Err(error) if error.kind() == ErrorKind::NotFound => bail!(
            "mstsc.exe was not found. Install Remote Desktop Connection or make sure mstsc.exe is available on this system"
        ),
        Err(error) => Err(error).with_context(|| {
            format!(
                "failed to launch {} with '{}'",
                rdp::MSTSC_PROGRAM,
                profile_path.display()
            )
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Cli {
        Cli::try_parse_from(args).expect("CLI arguments should parse")
    }

    #[test]
    fn parses_basic_subcommands() {
        assert_eq!(
            parse(&["subdesk", "status"]).command,
            Commands::Status { json: false }
        );
        assert_eq!(
            parse(&["subdesk", "status", "--json"]).command,
            Commands::Status { json: true }
        );
        assert_eq!(parse(&["subdesk", "doctor"]).command, Commands::Doctor);
        assert_eq!(parse(&["subdesk", "enable"]).command, Commands::Enable);
        assert_eq!(parse(&["subdesk", "disable"]).command, Commands::Disable);
        assert_eq!(parse(&["subdesk", "sessions"]).command, Commands::Sessions);
    }

    #[test]
    fn doctor_reports_independent_failures_and_the_remaining_results() {
        let dir = tempfile::tempdir().unwrap();
        let mut out = Vec::new();
        let result = write_doctor(
            &mut out,
            Err(anyhow::anyhow!("WTS unavailable")),
            Ok(91),
            Err(anyhow::anyhow!("enumeration failed")),
            dir.path(),
        );
        assert!(result.is_err());
        let text = String::from_utf8(out).unwrap();
        assert!(text.contains("WTS unavailable"));
        assert!(text.contains("current_session: 91"));
        assert!(text.contains("enumeration failed"));
        assert!(text.contains("not a file"));
        assert!(!text.contains("subdesk enable"));
    }

    #[test]
    fn doctor_requires_a_regular_client_but_disabled_sessions_are_a_hint() {
        let dir = tempfile::tempdir().unwrap();
        let client = dir.path().join("mstsc.exe");
        for present in [false, true] {
            if present {
                std::fs::write(&client, []).unwrap();
            }
            let mut out = Vec::new();
            let result = write_doctor(&mut out, Ok(false), Ok(2), Ok(4), &client);
            assert_eq!(result.is_ok(), present);
            let text = String::from_utf8(out).unwrap();
            assert!(text.contains("sessions: 4"));
            assert!(text.contains("subdesk enable"));
            assert!(text.contains(if present { "(found)" } else { "(missing)" }));
        }
    }

    #[test]
    fn parses_logoff_with_optional_confirmation() {
        assert_eq!(
            parse(&["subdesk", "logoff", "12"]).command,
            Commands::Logoff {
                session_id: 12,
                yes: false,
            }
        );
        assert_eq!(
            parse(&["subdesk", "logoff", "12", "--yes"]).command,
            Commands::Logoff {
                session_id: 12,
                yes: true,
            }
        );
    }

    #[test]
    fn parses_rdp_file_defaults_and_options() {
        assert_eq!(
            parse(&["subdesk", "rdp-file"]).command,
            Commands::RdpFile {
                output: PathBuf::from("subdesk.rdp"),
                width: 1920,
                height: 1080,
                audio: false,
            }
        );
        assert_eq!(
            parse(&[
                "subdesk",
                "rdp-file",
                "--output",
                "custom.rdp",
                "--width",
                "1280",
                "--height",
                "720",
                "--audio",
            ])
            .command,
            Commands::RdpFile {
                output: PathBuf::from("custom.rdp"),
                width: 1280,
                height: 720,
                audio: true,
            }
        );
    }

    #[test]
    fn parses_connect_defaults_and_options() {
        assert_eq!(
            parse(&["subdesk", "connect"]).command,
            Commands::Connect {
                rdp_file: None,
                dry_run: false,
            }
        );
        assert_eq!(
            parse(&[
                "subdesk",
                "connect",
                "--rdp-file",
                r"profiles\custom.rdp",
                "--dry-run",
            ])
            .command,
            Commands::Connect {
                rdp_file: Some(PathBuf::from(r"profiles\custom.rdp")),
                dry_run: true,
            }
        );
    }

    #[test]
    fn rejects_invalid_cli_arguments() {
        assert!(Cli::try_parse_from(["subdesk"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "unknown"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "logoff"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "logoff", "abc"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "rdp-file", "--width", "639"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "rdp-file", "--width", "8193"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "rdp-file", "--height", "479"]).is_err());
        assert!(Cli::try_parse_from(["subdesk", "rdp-file", "--height", "8193"]).is_err());
    }

    #[test]
    fn dry_run_formats_mstsc_command_for_default_and_custom_paths() {
        assert_eq!(dry_run_line(None), r#"mstsc.exe "subdesk.rdp""#);
        assert_eq!(
            dry_run_line(Some(Path::new(r"D:\work\my session.rdp"))),
            r#"mstsc.exe "D:\work\my session.rdp""#
        );
    }

    #[test]
    fn connect_dry_run_has_no_side_effects() {
        let missing = std::env::temp_dir().join(format!(
            "subdesk-dry-run-missing-{}.rdp",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);

        let result = connect(Some(&missing), true);

        assert!(result.is_ok());
        assert!(!missing.exists());
    }

    #[test]
    fn a_directory_is_never_a_profile() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(DEFAULT_RDP_FILE);
        std::fs::create_dir(&path).unwrap();
        for auto_create in [false, true] {
            assert!(prepare_profile(&path, auto_create).is_err());
        }
        assert!(connect(Some(&path), true).is_ok());
    }

    #[test]
    fn connect_rejects_missing_explicit_rdp_file() {
        let missing = std::env::temp_dir().join(format!(
            "subdesk-explicit-missing-{}.rdp",
            std::process::id()
        ));
        let _ = std::fs::remove_file(&missing);

        let error = connect(Some(&missing), false).expect_err("missing profile must be rejected");

        assert!(error.to_string().contains("does not exist"));
        assert!(!missing.exists());
    }

    #[cfg(windows)]
    #[test]
    fn run_accepts_connect_dry_run_on_windows() {
        let cli = parse(&[
            "subdesk",
            "connect",
            "--rdp-file",
            r"C:\subdesk-does-not-exist\profile.rdp",
            "--dry-run",
        ]);
        assert!(run(cli).is_ok());
    }

    #[cfg(not(windows))]
    #[test]
    fn run_rejects_commands_on_non_windows() {
        for args in [
            vec!["subdesk", "status"],
            vec!["subdesk", "rdp-file"],
            vec!["subdesk", "connect", "--dry-run"],
        ] {
            let error = run(parse(&args)).expect_err("non-Windows commands must fail");
            assert!(error.to_string().contains(PLATFORM_ERROR));
        }
    }
}
