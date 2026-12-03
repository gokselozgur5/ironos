//! Interactive serial shell command parser and line editor.

/// Parsed interactive shell commands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Command<'a> {
    /// Show help text with list of commands.
    Help,
    /// Display memory and allocator usage statistics.
    Mem,
    /// Display active task table from scheduler.
    Ps,
    /// List files in the in-memory RAM filesystem.
    Ls,
    /// Display contents of a named file.
    Cat(&'a str),
    /// Create or overwrite file with given text content.
    Write(&'a str, &'a str),
    /// Display current timer tick counter.
    Ticks,
    /// Halt and shutdown the kernel.
    Halt,
    /// Empty line (no command entered).
    Empty,
    /// Unknown command string.
    Unknown(&'a str),
}

/// Parses an input line into a structured [`Command`].
#[must_use]
pub fn parse_command(line: &str) -> Command<'_> {
    let trimmed = line.trim();
    if trimmed.is_empty() {
        return Command::Empty;
    }

    let mut parts = trimmed.split_ascii_whitespace();
    let cmd = parts.next().unwrap_or("");
    match cmd {
        "help" => Command::Help,
        "mem" => Command::Mem,
        "ps" => Command::Ps,
        "ls" => Command::Ls,
        "cat" => {
            let name = parts.next().unwrap_or("");
            Command::Cat(name)
        }
        "write" => {
            let name = parts.next().unwrap_or("");
            let rest = trimmed.strip_prefix("write").unwrap_or("").trim_start();
            let content = rest.strip_prefix(name).unwrap_or("").trim_start();
            Command::Write(name, content)
        }
        "ticks" => Command::Ticks,
        "halt" => Command::Halt,
        _ => Command::Unknown(trimmed),
    }
}

/// Fixed-capacity line accumulator for interactive serial terminals.
pub struct LineBuffer<const N: usize> {
    buf: [u8; N],
    len: usize,
}

impl<const N: usize> LineBuffer<N> {
    /// Creates an empty line editor buffer.
    #[must_use]
    pub const fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
        }
    }

    /// Resets the buffer to empty.
    pub fn clear(&mut self) {
        self.len = 0;
    }

    /// Returns the current number of buffered bytes.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns the maximum capacity of the line buffer.
    #[must_use]
    pub const fn capacity(&self) -> usize {
        N
    }

    /// Appends a byte or processes editing keys; returns `Some(&str)` when newline is submitted.
    pub fn push(&mut self, byte: u8) -> Option<&str> {
        match byte {
            b'\r' | b'\n' => {
                let s = core::str::from_utf8(&self.buf[..self.len]).unwrap_or("");
                Some(s)
            }
            0x08 | 0x7f => {
                if self.len > 0 {
                    self.len -= 1;
                }
                None
            }
            b if (0x20..0x7f).contains(&b) => {
                if self.len < N {
                    self.buf[self.len] = b;
                    self.len += 1;
                }
                None
            }
            _ => None,
        }
    }

    /// Returns the number of bytes currently buffered.
    #[must_use]
    pub const fn len(&self) -> usize {
        self.len
    }

    /// Returns `true` if the line buffer is empty.
    #[must_use]
    pub const fn is_empty(&self) -> bool {
        self.len == 0
    }
}

impl<const N: usize> Default for LineBuffer<N> {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_commands() {
        assert_eq!(parse_command("help"), Command::Help);
        assert_eq!(parse_command("  mem  "), Command::Mem);
        assert_eq!(parse_command("ps"), Command::Ps);
        assert_eq!(parse_command("ls"), Command::Ls);
        assert_eq!(parse_command("cat motd"), Command::Cat("motd"));
        assert_eq!(
            parse_command("write file hello world"),
            Command::Write("file", "hello world")
        );
        assert_eq!(parse_command("ticks"), Command::Ticks);
        assert_eq!(parse_command("halt"), Command::Halt);
        assert_eq!(parse_command("   "), Command::Empty);
        assert_eq!(parse_command("foo bar"), Command::Unknown("foo bar"));
    }

    #[test]
    fn test_line_buffer_edit() {
        let mut buf = LineBuffer::<16>::new();
        assert_eq!(buf.push(b'h'), None);
        assert_eq!(buf.push(b'i'), None);
        assert_eq!(buf.push(0x7f), None); // backspace
        assert_eq!(buf.push(b'a'), None);
        assert_eq!(buf.push(b'\n'), Some("ha"));
        buf.clear();
        assert_eq!(buf.push(b'\r'), Some(""));
    }

    #[test]
    fn test_line_buffer_capacity_and_empty_backspace() {
        let mut buf = LineBuffer::<3>::default();
        assert!(buf.is_empty());
        assert_eq!(buf.push(0x08), None);
        assert!(buf.is_empty());

        for byte in b"abcd" {
            buf.push(*byte);
        }
        assert_eq!(buf.len(), 3);
        assert!(!buf.is_empty());
        assert_eq!(buf.push(b'\n'), Some("abc"));
    }

    #[test]
    fn test_parse_command_argument_edge_cases() {
        assert_eq!(parse_command(""), Command::Empty);
        assert_eq!(parse_command("cat"), Command::Cat(""));
        assert_eq!(parse_command("write only_name"), Command::Write("only_name", ""));
        assert_eq!(parse_command("  cat   motd  "), Command::Cat("motd"));
    }

    #[test]
    fn test_line_buffer_is_empty_and_whitespace() {
        let mut lb = LineBuffer::<8>::new();
        assert!(lb.is_empty());
        assert_eq!(lb.push(b'a'), None);
        assert!(!lb.is_empty());
        lb.clear();
        assert!(lb.is_empty());
        assert_eq!(parse_command("   \t  "), Command::Empty);
    }

    #[test]
    fn test_unknown_command_parsing() {
        assert_eq!(parse_command("foobar"), Command::Unknown("foobar"));
        assert_eq!(parse_command("  reboot now  "), Command::Unknown("reboot now"));
    }

    #[test]
    fn test_line_buffer_carriage_return_submits() {
        let mut lb = LineBuffer::<8>::new();
        assert_eq!(lb.push(b'l'), None);
        assert_eq!(lb.push(b's'), None);
        assert_eq!(lb.push(b'\r'), Some("ls"));
        lb.clear();
        assert!(lb.is_empty());
    }

    #[test]
    fn test_line_buffer_ignores_control_characters() {
        let mut lb = LineBuffer::<8>::new();
        assert_eq!(lb.push(0x01), None);
        assert_eq!(lb.push(0x1b), None);
        assert!(lb.is_empty());
    }

    #[test]
    fn test_parse_command_write_with_spaces() {
        assert_eq!(
            parse_command("write note hello world"),
            Command::Write("note", "hello world")
        );
    }

    #[test]
    fn test_line_buffer_len_and_capacity_tracking() {
        let mut lb = LineBuffer::<4>::new();
        assert_eq!(lb.capacity(), 4);
        assert_eq!(lb.len(), 0);
        lb.push(b'a');
        lb.push(b'b');
        assert_eq!(lb.len(), 2);
        lb.clear();
        assert_eq!(lb.len(), 0);
    }

    #[test]
    fn test_parse_command_handles_whitespace() {
        assert_eq!(parse_command("  help  "), Command::Help);
        assert_eq!(parse_command("  cat  readme  "), Command::Cat("readme"));
    }

    #[test]
    fn test_line_buffer_truncates_at_capacity() {
        let mut lb = LineBuffer::<3>::new();
        for &b in b"abcdef" {
            lb.push(b);
        }
        assert_eq!(lb.len(), 3);
        assert_eq!(lb.push(b'\n'), Some("abc"));
    }
}
