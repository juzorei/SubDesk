// SPDX-FileCopyrightText: 2026 juzorei
// SPDX-License-Identifier: AGPL-3.0-only

//! Windows Terminal Services (WTS) bindings used by SubDesk.
//!
//! On Windows the calls go through the `windows` crate's generated bindings.
//! On other targets the same public API is provided as stubs that return a
//! clear runtime error, so the project still compiles and most tests still run.

use std::fmt;
use unicode_width::UnicodeWidthStr;

/// Error returned by a WTS operation.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WtsError {
    operation: &'static str,
    code: Option<u32>,
    message: String,
}

impl WtsError {
    #[cfg(windows)]
    fn from_windows(operation: &'static str, error: &windows::core::Error) -> Self {
        let code = windows::Win32::Foundation::WIN32_ERROR::from_error(error).map(|code| code.0);
        let message = match code {
            Some(_) => error.message(),
            None => format!(
                "HRESULT 0x{:08X}: {}",
                error.code().0 as u32,
                error.message()
            ),
        };
        Self {
            operation,
            code,
            message,
        }
    }

    #[cfg(windows)]
    fn last_error(operation: &'static str) -> Self {
        let code = unsafe { windows::Win32::Foundation::GetLastError() }.0;
        let message = windows::core::Error::from_thread().message();
        Self {
            operation,
            code: Some(code),
            message,
        }
    }

    #[cfg(not(windows))]
    fn unsupported(operation: &'static str) -> Self {
        Self {
            operation,
            code: None,
            message: "SubDesk supports Windows only".to_string(),
        }
    }
}

impl fmt::Display for WtsError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.code {
            Some(code) => write!(
                formatter,
                "{} failed (Windows error {}): {}",
                self.operation, code, self.message
            ),
            None => write!(formatter, "{} failed: {}", self.operation, self.message),
        }
    }
}

impl std::error::Error for WtsError {}

/// Connection state of a WTS session.
// Constructed by the Windows backend; kept on other targets for formatting and tests.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionState {
    Active,
    Connected,
    ConnectQuery,
    Shadow,
    Disconnected,
    Idle,
    Listen,
    Reset,
    Down,
    Init,
    Unknown(i32),
}

#[cfg_attr(not(windows), allow(dead_code))]
impl SessionState {
    /// Maps the numeric `WTS_CONNECTSTATE_CLASS` value to a portable enum.
    pub fn from_raw(raw: i32) -> Self {
        match raw {
            0 => Self::Active,
            1 => Self::Connected,
            2 => Self::ConnectQuery,
            3 => Self::Shadow,
            4 => Self::Disconnected,
            5 => Self::Idle,
            6 => Self::Listen,
            7 => Self::Reset,
            8 => Self::Down,
            9 => Self::Init,
            other => Self::Unknown(other),
        }
    }

    /// Human-readable state name for the sessions table.
    pub fn label(self) -> &'static str {
        match self {
            Self::Active => "Active",
            Self::Connected => "Connected",
            Self::ConnectQuery => "ConnectQuery",
            Self::Shadow => "Shadow",
            Self::Disconnected => "Disconnected",
            Self::Idle => "Idle",
            Self::Listen => "Listen",
            Self::Reset => "Reset",
            Self::Down => "Down",
            Self::Init => "Init",
            Self::Unknown(_) => "Unknown",
        }
    }
}

/// Transport protocol reported for a WTS session.
// Constructed by the Windows backend; kept on other targets for formatting and tests.
#[cfg_attr(not(windows), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Protocol {
    Console,
    Ica,
    Rdp,
    Other,
}

#[cfg_attr(not(windows), allow(dead_code))]
impl Protocol {
    /// Maps the numeric `WTSClientProtocolType` value to a portable enum.
    pub fn from_raw(raw: u32) -> Self {
        match raw {
            0 => Self::Console,
            1 => Self::Ica,
            2 => Self::Rdp,
            _ => Self::Other,
        }
    }

    /// Human-readable protocol name for the sessions table.
    pub fn label(self) -> &'static str {
        match self {
            Self::Console => "console",
            Self::Ica => "ica",
            Self::Rdp => "rdp",
            Self::Other => "unknown",
        }
    }
}

/// A single local WTS session as shown by `subdesk sessions`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionInfo {
    pub id: u32,
    pub station_name: String,
    pub username: String,
    pub state: SessionState,
    pub protocol: Option<Protocol>,
}

/// Formats sessions as a plain-text table without a trailing newline.
///
/// An empty list produces a short message instead of a header-only table.
pub fn format_sessions_table(sessions: &[SessionInfo]) -> String {
    const HEADERS: [&str; 5] = ["ID", "STATION", "USERNAME", "STATE", "PROTOCOL"];
    const COLUMN_COUNT: usize = HEADERS.len();

    if sessions.is_empty() {
        return "No WTS sessions found.".to_string();
    }

    let header_cells: [String; COLUMN_COUNT] =
        std::array::from_fn(|index| HEADERS[index].to_string());
    let rows: Vec<[String; COLUMN_COUNT]> = sessions
        .iter()
        .map(|session| {
            [
                session.id.to_string(),
                or_dash(&session.station_name),
                or_dash(&session.username),
                session.state.label().to_string(),
                session
                    .protocol
                    .map(Protocol::label)
                    .unwrap_or("-")
                    .to_string(),
            ]
        })
        .collect();

    let mut widths = HEADERS.map(UnicodeWidthStr::width);
    for row in &rows {
        for (index, cell) in row.iter().enumerate() {
            widths[index] = widths[index].max(cell.width());
        }
    }

    let mut lines = Vec::with_capacity(rows.len() + 1);
    lines.push(format_row(&header_cells, &widths));
    for row in &rows {
        lines.push(format_row(row, &widths));
    }

    lines.join("\n")
}

fn or_dash(value: &str) -> String {
    if value.is_empty() {
        "-".to_string()
    } else {
        value.to_string()
    }
}

fn format_row(cells: &[String; 5], widths: &[usize; 5]) -> String {
    let mut line = String::new();
    for (index, cell) in cells.iter().enumerate() {
        if index > 0 {
            line.push_str("  ");
        }
        line.push_str(cell);
        if index + 1 < cells.len() {
            line.extend(std::iter::repeat_n(' ', widths[index] - cell.width()));
        }
    }
    line
}

#[cfg(windows)]
mod platform {
    use std::ffi::c_void;
    use std::mem::size_of;
    use std::ptr;
    use std::slice;

    use windows::Win32::System::RemoteDesktop::{
        ProcessIdToSessionId, WTS_CURRENT_SERVER_HANDLE, WTS_INFO_CLASS, WTS_SESSION_INFOW,
        WTSClientProtocolType, WTSEnableChildSessions, WTSEnumerateSessionsW, WTSFreeMemory,
        WTSIsChildSessionsEnabled, WTSLogoffSession, WTSQuerySessionInformationW, WTSUserName,
        WTSWinStationName,
    };
    use windows::Win32::System::Threading::GetCurrentProcessId;
    use windows::core::{BOOL, PWSTR};

    use super::{Protocol, SessionInfo, SessionState, WtsError};

    /// Frees memory allocated by WTS even if querying a session fails early.
    struct WtsAllocation<T>(*mut T);

    impl<T> Drop for WtsAllocation<T> {
        fn drop(&mut self) {
            if !self.0.is_null() {
                unsafe { WTSFreeMemory(self.0.cast::<c_void>()) };
            }
        }
    }

    fn wide_ptr_to_string(pointer: PWSTR) -> String {
        if pointer.is_null() {
            return String::new();
        }
        // SAFETY: WTS owns a valid NUL-terminated UTF-16 string here.
        unsafe { String::from_utf16_lossy(pointer.as_wide()) }
    }

    unsafe fn query_wide_string(
        session_id: u32,
        info_class: WTS_INFO_CLASS,
    ) -> Result<String, WtsError> {
        let mut buffer = PWSTR::null();
        let mut bytes_returned = 0u32;
        unsafe {
            WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                session_id,
                info_class,
                &mut buffer,
                &mut bytes_returned,
            )
        }
        .map_err(|error| WtsError::from_windows("WTSQuerySessionInformationW", &error))?;

        let allocation = WtsAllocation(buffer.0);
        if allocation.0.is_null() || bytes_returned == 0 {
            return Ok(String::new());
        }

        let units_len = bytes_returned as usize / size_of::<u16>();
        // SAFETY: WTS returned `bytes_returned` bytes in the allocated buffer.
        let units = unsafe { slice::from_raw_parts(allocation.0, units_len) };
        let end = units
            .iter()
            .position(|&unit| unit == 0)
            .unwrap_or(units.len());
        Ok(String::from_utf16_lossy(&units[..end]))
    }

    unsafe fn query_protocol(session_id: u32) -> Result<Protocol, WtsError> {
        let mut buffer = PWSTR::null();
        let mut bytes_returned = 0u32;
        unsafe {
            WTSQuerySessionInformationW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                session_id,
                WTSClientProtocolType,
                &mut buffer,
                &mut bytes_returned,
            )
        }
        .map_err(|error| WtsError::from_windows("WTSQuerySessionInformationW", &error))?;

        let allocation = WtsAllocation(buffer.0);
        if allocation.0.is_null() || bytes_returned < size_of::<u16>() as u32 {
            return Ok(Protocol::Other);
        }

        // SAFETY: Windows returns the protocol identifier in the first two bytes
        // (observed `pBytesReturned == 2`), so read it as a 16-bit value.
        let raw = unsafe { ptr::read_unaligned(allocation.0.cast::<u16>()) };
        Ok(Protocol::from_raw(u32::from(raw)))
    }

    /// Returns whether Windows child sessions are currently enabled.
    pub fn child_sessions_enabled() -> Result<bool, WtsError> {
        let mut enabled = BOOL(0);
        // SAFETY: `enabled` is a valid out-pointer for the duration of the call.
        let ok = unsafe { WTSIsChildSessionsEnabled(&mut enabled) };
        if ok.as_bool() {
            Ok(enabled.as_bool())
        } else {
            Err(WtsError::last_error("WTSIsChildSessionsEnabled"))
        }
    }

    /// Enables or disables Windows child sessions.
    pub fn set_child_sessions_enabled(enabled: bool) -> Result<(), WtsError> {
        // SAFETY: no pointer arguments; the call only changes a system setting.
        let ok = unsafe { WTSEnableChildSessions(enabled) };
        if ok.as_bool() {
            Ok(())
        } else {
            Err(WtsError::last_error("WTSEnableChildSessions"))
        }
    }

    /// Returns the WTS session id that hosts the current process.
    pub fn current_session_id() -> Result<u32, WtsError> {
        // SAFETY: `GetCurrentProcessId` takes no arguments and has no preconditions.
        let process_id = unsafe { GetCurrentProcessId() };
        let mut session_id = 0u32;
        // SAFETY: `session_id` is a valid out-pointer for ProcessIdToSessionId.
        unsafe { ProcessIdToSessionId(process_id, &mut session_id) }
            .map_err(|error| WtsError::from_windows("ProcessIdToSessionId", &error))?;
        Ok(session_id)
    }

    /// Enumerates local WTS sessions and enriches them with user and protocol data.
    pub fn list_sessions() -> Result<Vec<SessionInfo>, WtsError> {
        let mut raw_sessions: *mut WTS_SESSION_INFOW = ptr::null_mut();
        let mut count = 0u32;

        // SAFETY: WTS allocates the array and reports its element count.
        unsafe {
            WTSEnumerateSessionsW(
                Some(WTS_CURRENT_SERVER_HANDLE),
                0,
                1,
                &mut raw_sessions,
                &mut count,
            )
        }
        .map_err(|error| WtsError::from_windows("WTSEnumerateSessionsW", &error))?;

        let allocation = WtsAllocation(raw_sessions);
        if allocation.0.is_null() || count == 0 {
            return Ok(Vec::new());
        }

        // SAFETY: the WTS allocation holds `count` initialized WTS_SESSION_INFOW entries.
        let entries = unsafe { slice::from_raw_parts(allocation.0, count as usize) };
        let mut sessions = Vec::with_capacity(entries.len());

        for entry in entries {
            let mut station_name = wide_ptr_to_string(entry.pWinStationName);
            if station_name.is_empty() {
                // SAFETY: querying read-only session metadata for an enumerated id.
                station_name = unsafe { query_wide_string(entry.SessionId, WTSWinStationName) }
                    .unwrap_or_default();
            }

            // SAFETY: these queries are optional; a missing user simply becomes blank.
            let username =
                unsafe { query_wide_string(entry.SessionId, WTSUserName) }.unwrap_or_default();
            let protocol = unsafe { query_protocol(entry.SessionId) }.ok();

            sessions.push(SessionInfo {
                id: entry.SessionId,
                station_name,
                username,
                state: SessionState::from_raw(entry.State.0),
                protocol,
            });
        }

        sessions.sort_by_key(|session| session.id);
        Ok(sessions)
    }

    /// Requests a logoff for the given WTS session.
    pub fn logoff_session(session_id: u32, wait: bool) -> Result<(), WtsError> {
        // SAFETY: no pointers; `session_id` is validated by the Windows API.
        unsafe { WTSLogoffSession(Some(WTS_CURRENT_SERVER_HANDLE), session_id, wait) }
            .map_err(|error| WtsError::from_windows("WTSLogoffSession", &error))
    }
}

#[cfg(not(windows))]
mod platform {
    use super::{SessionInfo, WtsError};

    pub fn child_sessions_enabled() -> Result<bool, WtsError> {
        Err(WtsError::unsupported("WTSIsChildSessionsEnabled"))
    }

    pub fn set_child_sessions_enabled(_enabled: bool) -> Result<(), WtsError> {
        Err(WtsError::unsupported("WTSEnableChildSessions"))
    }

    pub fn current_session_id() -> Result<u32, WtsError> {
        Err(WtsError::unsupported("ProcessIdToSessionId"))
    }

    pub fn list_sessions() -> Result<Vec<SessionInfo>, WtsError> {
        Err(WtsError::unsupported("WTSEnumerateSessionsW"))
    }

    pub fn logoff_session(_session_id: u32, _wait: bool) -> Result<(), WtsError> {
        Err(WtsError::unsupported("WTSLogoffSession"))
    }
}

pub use platform::{
    child_sessions_enabled, current_session_id, list_sessions, logoff_session,
    set_child_sessions_enabled,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn session(
        id: u32,
        station: &str,
        username: &str,
        state: SessionState,
        protocol: Option<Protocol>,
    ) -> SessionInfo {
        SessionInfo {
            id,
            station_name: station.to_string(),
            username: username.to_string(),
            state,
            protocol,
        }
    }

    #[cfg(windows)]
    #[test]
    fn distinguishes_win32_from_native_hresult_codes() {
        use windows::core::{Error, HRESULT};
        let denied = Error::from_hresult(HRESULT(0x80070005u32 as i32));
        let other = Error::from_hresult(HRESULT(0x80004005u32 as i32));
        assert!(
            WtsError::from_windows("test", &denied)
                .to_string()
                .contains("Windows error 5)")
        );
        assert!(
            WtsError::from_windows("test", &other)
                .to_string()
                .contains("HRESULT 0x80004005")
        );
    }

    #[test]
    fn maps_known_and_unknown_session_states() {
        let expected = [
            (0, "Active"),
            (1, "Connected"),
            (2, "ConnectQuery"),
            (3, "Shadow"),
            (4, "Disconnected"),
            (5, "Idle"),
            (6, "Listen"),
            (7, "Reset"),
            (8, "Down"),
            (9, "Init"),
            (42, "Unknown"),
        ];

        for (raw, label) in expected {
            assert_eq!(SessionState::from_raw(raw).label(), label);
        }
        assert_eq!(SessionState::from_raw(42), SessionState::Unknown(42));
    }

    #[test]
    fn maps_known_and_unknown_protocols() {
        assert_eq!(Protocol::from_raw(0), Protocol::Console);
        assert_eq!(Protocol::from_raw(1), Protocol::Ica);
        assert_eq!(Protocol::from_raw(2), Protocol::Rdp);
        assert_eq!(Protocol::from_raw(99), Protocol::Other);

        assert_eq!(Protocol::Console.label(), "console");
        assert_eq!(Protocol::Ica.label(), "ica");
        assert_eq!(Protocol::Rdp.label(), "rdp");
        assert_eq!(Protocol::Other.label(), "unknown");
    }

    #[test]
    fn formats_sessions_as_an_aligned_table() {
        let sessions = vec![
            session(
                0,
                "Console",
                "alice",
                SessionState::Active,
                Some(Protocol::Console),
            ),
            session(2, "RDP-Tcp#12", "", SessionState::Listen, None),
        ];

        let expected = "\
ID  STATION     USERNAME  STATE   PROTOCOL
0   Console     alice     Active  console
2   RDP-Tcp#12  -         Listen  -";

        assert_eq!(format_sessions_table(&sessions), expected);
    }

    #[test]
    fn table_uses_terminal_columns_for_wide_and_combining_text() {
        let sessions = [
            session(1, "開発環境", "Ирина", SessionState::Active, None),
            session(2, "Desk", "Cafe\u{301}", SessionState::Active, None),
            session(3, "Office", "東京利用者", SessionState::Active, None),
        ];
        assert_eq!(
            format_sessions_table(&sessions),
            "ID  STATION   USERNAME    STATE   PROTOCOL\n\
             1   開発環境  Ирина       Active  -\n\
             2   Desk      Cafe\u{301}        Active  -\n\
             3   Office    東京利用者  Active  -"
        );
    }

    #[test]
    fn empty_session_list_has_a_clear_message() {
        assert_eq!(format_sessions_table(&[]), "No WTS sessions found.");
    }

    #[test]
    fn table_handles_unknown_values_and_non_ascii_names() {
        let sessions = vec![session(
            7,
            "Station",
            "Ирина",
            SessionState::Unknown(77),
            Some(Protocol::Other),
        )];

        let table = format_sessions_table(&sessions);
        let lines: Vec<&str> = table.lines().collect();
        assert_eq!(lines.len(), 2);
        assert_eq!(
            lines[0].split_whitespace().collect::<Vec<_>>(),
            ["ID", "STATION", "USERNAME", "STATE", "PROTOCOL"]
        );
        assert_eq!(
            lines[1].split_whitespace().collect::<Vec<_>>(),
            ["7", "Station", "Ирина", "Unknown", "unknown"]
        );
    }
}
