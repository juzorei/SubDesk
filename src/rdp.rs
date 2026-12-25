// SPDX-FileCopyrightText: 2026 juzorei
// SPDX-License-Identifier: AGPL-3.0-only

//! Generation of localhost `.rdp` profiles and the matching `mstsc.exe` command.

use std::io::{self, Write};
use std::path::Path;
use tempfile::NamedTempFile;

pub const DEFAULT_WIDTH: u32 = 1920;
pub const DEFAULT_HEIGHT: u32 = 1080;
pub const MIN_WIDTH: u32 = 640;
pub const MAX_WIDTH: u32 = 8192;
pub const MIN_HEIGHT: u32 = 480;
pub const MAX_HEIGHT: u32 = 8192;

pub const LOCALHOST: &str = "localhost";
pub const MSTSC_PROGRAM: &str = "mstsc.exe";

/// Validated settings for a generated RDP profile.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RdpProfile {
    pub width: u32,
    pub height: u32,
    pub audio: bool,
}

impl Default for RdpProfile {
    fn default() -> Self {
        Self {
            width: DEFAULT_WIDTH,
            height: DEFAULT_HEIGHT,
            audio: false,
        }
    }
}

impl RdpProfile {
    /// Creates a profile after validating the desktop dimensions.
    pub fn new(width: u32, height: u32, audio: bool) -> Result<Self, String> {
        validate_dimension("width", width, MIN_WIDTH, MAX_WIDTH)?;
        validate_dimension("height", height, MIN_HEIGHT, MAX_HEIGHT)?;
        Ok(Self {
            width,
            height,
            audio,
        })
    }

    /// Renders the profile using CRLF line endings, as expected by Windows tools.
    pub fn render(&self) -> String {
        let mut lines = Vec::with_capacity(19);

        lines.push(format!("full address:s:{}", escape_rdp_value(LOCALHOST)));
        lines.push("screen mode id:i:1".to_string());
        lines.push("use multimon:i:0".to_string());
        lines.push(format!("desktopwidth:i:{}", self.width));
        lines.push(format!("desktopheight:i:{}", self.height));
        lines.push("session bpp:i:32".to_string());
        lines.push(format!("audiomode:i:{}", if self.audio { 0 } else { 2 }));
        lines.push(format!(
            "audiocapturemode:i:{}",
            if self.audio { 1 } else { 0 }
        ));
        lines.push("clipboard:i:1".to_string());
        lines.push("redirectclipboard:i:1".to_string());
        lines.push("redirectprinters:i:0".to_string());
        lines.push("redirectcomports:i:0".to_string());
        lines.push("redirectsmartcards:i:0".to_string());
        lines.push("redirectposdevices:i:0".to_string());
        lines.push("autoreconnection enabled:i:0".to_string());
        lines.push("bandwidthautodetect:i:1".to_string());
        lines.push("networkautodetect:i:1".to_string());
        lines.push("enablecredsspsupport:i:1".to_string());
        lines.push("promptcredentialonce:i:1".to_string());

        let mut rendered = lines.join("\r\n");
        rendered.push_str("\r\n");
        rendered
    }
}

/// Parses `--width` for clap.
pub fn parse_width(value: &str) -> Result<u32, String> {
    parse_dimension(value, "width", MIN_WIDTH, MAX_WIDTH)
}

/// Parses `--height` for clap.
pub fn parse_height(value: &str) -> Result<u32, String> {
    parse_dimension(value, "height", MIN_HEIGHT, MAX_HEIGHT)
}

fn parse_dimension(value: &str, name: &str, min: u32, max: u32) -> Result<u32, String> {
    let parsed: u32 = value.parse().map_err(|_| {
        format!("{name} must be an integer between {min} and {max} pixels, got '{value}'")
    })?;
    validate_dimension(name, parsed, min, max)?;
    Ok(parsed)
}

fn validate_dimension(name: &str, value: u32, min: u32, max: u32) -> Result<(), String> {
    if (min..=max).contains(&value) {
        Ok(())
    } else {
        Err(format!(
            "{name} must be between {min} and {max} pixels, got {value}"
        ))
    }
}

/// Escapes a string value so it stays on one `key:type:value` line.
///
/// The current profile only writes the fixed `localhost` address, but keeping
/// the serializer strict prevents option injection if more string fields are
/// added later.
fn escape_rdp_value(value: &str) -> String {
    let mut escaped = String::with_capacity(value.len());
    for ch in value.chars() {
        match ch {
            '\\' => escaped.push_str("\\\\"),
            '\r' => escaped.push_str("\\r"),
            '\n' => escaped.push_str("\\n"),
            '\0' => escaped.push_str("\\0"),
            other => escaped.push(other),
        }
    }
    escaped
}

fn staged_profile(path: &Path, profile: &RdpProfile) -> io::Result<NamedTempFile> {
    let parent = path
        .parent()
        .filter(|p| !p.as_os_str().is_empty())
        .unwrap_or(Path::new("."));
    let mut file = NamedTempFile::new_in(parent)?;
    file.write_all(profile.render().as_bytes())?;
    file.as_file().sync_all()?;
    Ok(file)
}

/// Replaces the previous profile only after a complete write.
pub fn write_profile(path: &Path, profile: &RdpProfile) -> io::Result<()> {
    staged_profile(path, profile)?.persist(path)?;
    Ok(())
}

pub fn create_default_profile(path: &Path) -> io::Result<()> {
    staged_profile(path, &RdpProfile::default())?.persist_noclobber(path)?;
    Ok(())
}

/// Builds the command line displayed by `connect --dry-run`.
pub fn format_mstsc_command(rdp_file: &Path) -> String {
    format!("{MSTSC_PROGRAM} \"{}\"", rdp_file.display())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    #[test]
    fn auto_creation_cannot_replace_a_profile_created_in_parallel() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("subdesk.rdp");
        create_default_profile(&path).unwrap();
        assert_eq!(
            fs::read_to_string(&path).unwrap(),
            RdpProfile::default().render()
        );
        let custom = RdpProfile::new(1024, 768, true).unwrap();
        write_profile(&path, &custom).unwrap();
        assert_eq!(
            create_default_profile(&path).unwrap_err().kind(),
            io::ErrorKind::AlreadyExists
        );
        assert_eq!(fs::read_to_string(&path).unwrap(), custom.render());
        assert_eq!(dir.path().read_dir().unwrap().count(), 1);
    }

    fn lines(content: &str) -> Vec<&str> {
        content.lines().collect()
    }

    #[test]
    fn replacing_a_profile_does_not_truncate_the_previous_file() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("session.rdp");
        let previous = dir.path().join("previous.rdp");
        fs::write(&path, b"previous profile").unwrap();
        fs::hard_link(&path, &previous).unwrap();
        let profile = RdpProfile::default();
        write_profile(&path, &profile).unwrap();
        assert_eq!(fs::read_to_string(path).unwrap(), profile.render());
        assert_eq!(fs::read(previous).unwrap(), b"previous profile");
    }

    #[test]
    fn default_profile_contains_expected_localhost_settings() {
        let content = RdpProfile::default().render();
        let parsed = lines(&content);

        assert!(content.ends_with("\r\n"));
        assert_eq!(parsed[0], "full address:s:localhost");
        assert_eq!(parsed[1], "screen mode id:i:1");
        assert!(parsed.contains(&"use multimon:i:0"));
        assert!(parsed.contains(&"desktopwidth:i:1920"));
        assert!(parsed.contains(&"desktopheight:i:1080"));
        assert!(parsed.contains(&"session bpp:i:32"));
        assert!(parsed.contains(&"clipboard:i:1"));
        assert!(parsed.contains(&"redirectclipboard:i:1"));
        assert!(parsed.contains(&"autoreconnection enabled:i:0"));
        assert!(parsed.contains(&"enablecredsspsupport:i:1"));
        assert_eq!(
            parsed
                .iter()
                .filter(|line| line.starts_with("full address:"))
                .count(),
            1
        );
    }

    #[test]
    fn audio_flag_toggles_audio_redirection() {
        let muted = RdpProfile::new(1920, 1080, false).unwrap().render();
        assert!(muted.lines().any(|line| line == "audiomode:i:2"));
        assert!(muted.lines().any(|line| line == "audiocapturemode:i:0"));
        assert!(!muted.lines().any(|line| line == "audiomode:i:0"));

        let audible = RdpProfile::new(1920, 1080, true).unwrap().render();
        assert!(audible.lines().any(|line| line == "audiomode:i:0"));
        assert!(audible.lines().any(|line| line == "audiocapturemode:i:1"));
        assert!(!audible.lines().any(|line| line == "audiomode:i:2"));
    }

    #[test]
    fn custom_dimensions_are_rendered() {
        let content = RdpProfile::new(1280, 720, false).unwrap().render();
        let parsed = lines(&content);

        assert!(parsed.contains(&"desktopwidth:i:1280"));
        assert!(parsed.contains(&"desktopheight:i:720"));
        assert!(!parsed.contains(&"desktopwidth:i:1920"));
        assert!(!parsed.contains(&"desktopheight:i:1080"));
    }

    #[test]
    fn accepts_dimension_boundaries() {
        assert_eq!(parse_width("640").unwrap(), MIN_WIDTH);
        assert_eq!(parse_width("8192").unwrap(), MAX_WIDTH);
        assert_eq!(parse_height("480").unwrap(), MIN_HEIGHT);
        assert_eq!(parse_height("8192").unwrap(), MAX_HEIGHT);
        assert!(RdpProfile::new(MIN_WIDTH, MIN_HEIGHT, true).is_ok());
        assert!(RdpProfile::new(MAX_WIDTH, MAX_HEIGHT, false).is_ok());
    }

    #[test]
    fn rejects_invalid_dimensions() {
        for (width, height) in [(639, 1080), (8193, 1080), (1920, 479), (1920, 8193)] {
            assert!(
                RdpProfile::new(width, height, false).is_err(),
                "expected {width}x{height} to be rejected"
            );
        }

        assert!(parse_width("abc").is_err());
        assert!(parse_width("-1").is_err());
        assert!(parse_width("639").is_err());
        assert!(parse_width("8193").is_err());
        assert!(parse_height("").is_err());
        assert!(parse_height("479").is_err());
        assert!(parse_height("8193").is_err());
    }

    #[test]
    fn escapes_rdp_values_and_prevents_line_injection() {
        let raw = "host\\name\r\ninjected:i:1\0";
        let escaped = escape_rdp_value(raw);

        assert_eq!(escaped, r"host\\name\r\ninjected:i:1\0");
        assert!(!escaped.contains('\r'));
        assert!(!escaped.contains('\n'));
        assert!(!escaped.contains('\0'));
        assert_eq!(escape_rdp_value("localhost"), "localhost");
    }

    #[test]
    fn mstsc_command_quotes_the_profile_path() {
        let command = format_mstsc_command(Path::new(r"C:\Users\Alice\subdesk.rdp"));
        assert_eq!(command, r#"mstsc.exe "C:\Users\Alice\subdesk.rdp""#);

        let default_command = format_mstsc_command(Path::new("subdesk.rdp"));
        assert_eq!(default_command, r#"mstsc.exe "subdesk.rdp""#);
    }
}
