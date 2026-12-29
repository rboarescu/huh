//! Clipboard support via OSC 52 escape sequences (with tmux DCS passthrough) and best-effort
//! native clipboard fallback delegated to `crate::launch::copy_to_system_clipboard`.
//!
//! Only pure formatting logic runs in unit tests; terminal/clipboard side effects are skipped
//! under `#[cfg(test)]`.

#[cfg(not(test))]
use std::io::{IsTerminal, Write};

/// Result of attempting to copy text to the clipboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CopyOutcome {
    pub osc52_written: bool,
    pub system_clipboard: bool,
}

impl CopyOutcome {
    /// True if at least one clipboard mechanism succeeded.
    pub fn any(self) -> bool {
        self.osc52_written || self.system_clipboard
    }
}

/// Encodes `bytes` as standard RFC 4648 base64 with `=` padding.
pub fn encode_base64(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let b0 = chunk[0] as usize;
        let b1 = chunk.get(1).copied().unwrap_or(0) as usize;
        let b2 = chunk.get(2).copied().unwrap_or(0) as usize;
        let triple = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[(triple >> 18) & 0x3f] as char);
        out.push(TABLE[(triple >> 12) & 0x3f] as char);
        out.push(if chunk.len() > 1 { TABLE[(triple >> 6) & 0x3f] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[triple & 0x3f] as char } else { '=' });
    }
    out
}

/// Wraps an escape sequence in tmux DCS passthrough, doubling embedded ESC bytes.
pub fn wrap_tmux_dcs(seq: &str) -> String {
    let mut out = String::with_capacity(seq.len() + 16);
    out.push_str("\x1bPtmux;");
    for ch in seq.chars() {
        if ch == '\x1b' {
            out.push_str("\x1b\x1b");
        } else {
            out.push(ch);
        }
    }
    out.push_str("\x1b\\");
    out
}

/// Builds an OSC 52 clipboard-set sequence, wrapped in tmux DCS passthrough when `in_tmux` is true.
pub fn osc52(text: &str, in_tmux: bool) -> String {
    let b64 = encode_base64(text.as_bytes());
    let seq = format!("\x1b]52;c;{b64}\x07");
    if in_tmux { wrap_tmux_dcs(&seq) } else { seq }
}

/// True when running inside a tmux session (`$TMUX` is set and non-empty).
#[cfg_attr(test, allow(dead_code))]
pub fn in_tmux_env() -> bool {
    std::env::var_os("TMUX").is_some_and(|v| !v.is_empty())
}

#[cfg(not(test))]
fn write_osc52(text: &str) -> bool {
    let seq = osc52(text, in_tmux_env());
    if std::io::stdout().is_terminal() {
        let mut out = std::io::stdout().lock();
        return out.write_all(seq.as_bytes()).is_ok() && out.flush().is_ok();
    }
    if let Ok(mut tty) = std::fs::OpenOptions::new().write(true).open("/dev/tty") {
        return tty.write_all(seq.as_bytes()).is_ok() && tty.flush().is_ok();
    }
    false
}

/// Copies `text` to the clipboard using OSC 52 (to stdout or `/dev/tty`) and best-effort native
/// clipboard fallback via `crate::launch::copy_to_system_clipboard`.
///
/// Side effects are skipped under `#[cfg(test)]`.
pub fn copy(text: &str) -> CopyOutcome {
    if text.is_empty() {
        return CopyOutcome { osc52_written: false, system_clipboard: false };
    }
    #[cfg(test)]
    {
        CopyOutcome { osc52_written: true, system_clipboard: false }
    }
    #[cfg(not(test))]
    {
        let osc52_written = write_osc52(text);
        let system_clipboard = crate::launch::copy_to_system_clipboard(text);
        CopyOutcome { osc52_written, system_clipboard }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_matches_rfc4648_vectors() {
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foob"), "Zm9vYg==");
        assert_eq!(encode_base64(b"fooba"), "Zm9vYmE=");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
        assert_eq!(encode_base64("ls — hi".as_bytes()), "bHMg4oCUIGhp");
    }

    #[test]
    fn osc52_builds_plain_and_tmux_wrapped_sequences() {
        assert_eq!(osc52("foobar", false), "\x1b]52;c;Zm9vYmFy\x07");
        assert_eq!(osc52("foobar", true), "\x1bPtmux;\x1b\x1b]52;c;Zm9vYmFy\x07\x1b\\");
        assert_eq!(osc52("", false), "\x1b]52;c;\x07");
        assert_eq!(osc52("", true), "\x1bPtmux;\x1b\x1b]52;c;\x07\x1b\\");
    }

    #[test]
    fn wrap_tmux_dcs_doubles_every_esc() {
        assert_eq!(wrap_tmux_dcs("\x1bA\x1bB"), "\x1bPtmux;\x1b\x1bA\x1b\x1bB\x1b\\");
    }

    #[test]
    fn copy_skips_side_effects_in_tests_and_rejects_empty() {
        assert_eq!(copy(""), CopyOutcome { osc52_written: false, system_clipboard: false });
        assert!(!copy("").any());
        let ok = copy("echo hello");
        assert_eq!(ok, CopyOutcome { osc52_written: true, system_clipboard: false });
        assert!(ok.any());
    }
}
