//! Standard output for the whole binary. `print!` and `println!` are
//! redefined in `main.rs` to call [`print`], so every command shares one rule
//! for a closed stdout.
//!
//! When the reader goes away early (`repolens scan | head -1`), the write
//! fails with `BrokenPipe`. std's macros panic on that ("failed printing to
//! stdout: Broken pipe"). Here the first `BrokenPipe` marks stdout closed and
//! every later write is dropped, so the command finishes its work (a scan
//! still writes its pack) and exits with its usual code, 0 on success, with
//! nothing on stderr. Any other write error (a full disk, `> /dev/full`)
//! stops the command with one line on stderr and exit code 1 instead of
//! std's panic and exit code 101 (#59).

use std::fmt;
use std::io::{self, Write};
use std::sync::atomic::{AtomicBool, Ordering};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

static CLOSED: AtomicBool = AtomicBool::new(false);

/// Display width of a single line after expanding tabs. Reserve two columns
/// for every ellipsis, as on terminals that render it wide.
pub(crate) fn columns(s: &str) -> usize {
    s.width() + s.matches('…').count()
}

/// Keep a filename on one logical line, with control characters visible.
pub(crate) fn display_path(path: &str) -> String {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        if c.is_control() {
            out.extend(c.escape_debug());
        } else {
            out.push(c);
        }
    }
    out
}

/// Prefix that fits without splitting a displayed character.
pub(crate) fn fitting_prefix(s: &str, mut room: usize) -> &str {
    for (i, g) in s.grapheme_indices(true) {
        let Some(rest) = room.checked_sub(columns(g)) else {
            return &s[..i];
        };
        room = rest;
    }
    s
}

/// Shorten a preview to fit its remaining columns, including the ellipsis.
pub(crate) fn cut(s: &str, width: usize) -> String {
    if columns(s) <= width {
        return s.to_owned();
    }
    let Some(room) = width.checked_sub(columns("…")) else {
        return String::new();
    };
    format!("{}…", fitting_prefix(s, room))
}

/// Keep the first word beside its label and align wrapped lines below it.
pub(crate) fn fit_words<'a>(
    prefix: &str,
    words: impl Iterator<Item = &'a str>,
    width: usize,
) -> Vec<String> {
    let room = width.saturating_sub(columns(prefix)).max(1);
    let mut lines: Vec<String> = Vec::new();
    let mut cur = String::new();
    // Extra spaces seen since the last word (`split(' ')` yields one empty
    // piece per space beyond the first), kept only if the next word stays
    // on this line.
    let mut gap = 0usize;
    for word in words {
        if word.is_empty() {
            gap += 1;
            continue;
        }
        let sep = if cur.is_empty() { 0 } else { gap + 1 };
        gap = 0;
        if columns(&cur) + sep + columns(word) <= room {
            cur.push_str(&" ".repeat(sep));
            cur.push_str(word);
            continue;
        }
        if !cur.is_empty() && columns(word) <= room {
            lines.push(std::mem::take(&mut cur));
            cur.push_str(word);
            continue;
        }
        // Too wide for any line: fill the current line, then split.
        if !cur.is_empty() {
            if columns(&cur) + sep < room {
                cur.push_str(&" ".repeat(sep));
            } else {
                lines.push(std::mem::take(&mut cur));
            }
        }
        let mut used = columns(&cur);
        for g in word.graphemes(true) {
            let w = columns(g);
            if !cur.is_empty() && used + w > room {
                lines.push(std::mem::take(&mut cur));
                used = 0;
            }
            cur.push_str(g);
            used += w;
        }
    }
    if !cur.is_empty() || lines.is_empty() {
        lines.push(cur);
    }
    let indent = " ".repeat(columns(prefix));
    lines[0].insert_str(0, prefix);
    for line in &mut lines[1..] {
        line.insert_str(0, &indent);
    }
    lines
}

/// Write `args` to stdout; a closed stdout is not an error.
pub fn print(args: fmt::Arguments<'_>) {
    if CLOSED.load(Ordering::Relaxed) {
        return;
    }
    if let Err(err) = io::stdout().lock().write_fmt(args) {
        if err.kind() == io::ErrorKind::BrokenPipe {
            CLOSED.store(true, Ordering::Relaxed);
        } else {
            fail(&err);
        }
    }
}

/// Flush stdout at the end of a command, with the same rules as [`print`].
pub fn flush() {
    if CLOSED.load(Ordering::Relaxed) {
        return;
    }
    if let Err(err) = io::stdout().lock().flush() {
        if err.kind() != io::ErrorKind::BrokenPipe {
            fail(&err);
        }
    }
}

/// The one-line message for a failed stdout write.
pub fn write_error_message(err: &io::Error) -> String {
    format!("error: cannot write to standard output: {err}")
}

/// Report a failed stdout write once and exit 1. Stderr may be unusable
/// too, so its own write error is ignored.
pub fn fail(err: &io::Error) -> ! {
    let _ = writeln!(io::stderr(), "{}", write_error_message(err));
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cut_counts_the_full_width_of_emoji_presentation_sequences() {
        let preview = cut(&"♥️".repeat(25), 40);
        assert_eq!(preview, format!("{}…", "♥️".repeat(19)));
    }

    #[test]
    fn write_error_is_one_short_line() {
        let msg = write_error_message(&io::Error::from_raw_os_error(28));
        assert!(msg.starts_with("error: cannot write to standard output: "));
        assert!(!msg.contains('\n'));
        assert!(msg.chars().count() <= 80, "{msg}");
    }
}
