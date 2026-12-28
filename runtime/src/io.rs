//! Files, standard streams, TCP sockets and a minimal HTTP client.

use crate::value::*;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::{Read, Seek, SeekFrom, Write};
use std::net::{TcpListener, TcpStream, ToSocketAddrs};
use std::rc::Rc;
use std::time::Duration;

/// Value used for Seed7's `EOF` character constant.
pub const EOF_CHAR: char = '\u{10FFFF}';

pub enum FileKind {
    Null,
    Stdin,
    Stdout,
    Stderr,
    Disk(File),
    Tcp(TcpStream),
    Listener(TcpListener),
    Pipe,
    /// In-memory string file (openStriFile); content is preloaded into rbuf.
    Mem,
    Closed,
}

pub struct FileVal {
    pub kind: FileKind,
    pub path: String,
    pub utf8: bool,
    rbuf: Vec<u8>,
    rpos: usize,
    src_eof: bool,
    wbuf: Vec<u8>,
    pub can_read: bool,
    pub can_write: bool,
    /// Last terminator/last char read, reported as bufferChar (the stream
    /// is positioned after it). None means bufferChar peeks the stream.
    pub buf_char: Option<char>,
}

impl std::fmt::Debug for FileVal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let k = match &self.kind {
            FileKind::Null => "null",
            FileKind::Stdin => "stdin",
            FileKind::Stdout => "stdout",
            FileKind::Stderr => "stderr",
            FileKind::Disk(_) => "disk",
            FileKind::Tcp(_) => "tcp",
            FileKind::Listener(_) => "listener",
            FileKind::Pipe => "pipe",
            FileKind::Mem => "mem",
            FileKind::Closed => "closed",
        };
        write!(f, "File({}, {})", k, self.path)
    }
}

pub fn file_eq(a: &FileVal, b: &FileVal, same: bool) -> bool {
    if same {
        return true;
    }
    matches!(
        (&a.kind, &b.kind),
        (FileKind::Null, FileKind::Null)
            | (FileKind::Stdin, FileKind::Stdin)
            | (FileKind::Stdout, FileKind::Stdout)
            | (FileKind::Stderr, FileKind::Stderr)
    )
}

impl Drop for FileVal {
    fn drop(&mut self) {
        let _ = self.flush();
    }
}

impl FileVal {
    pub fn new(kind: FileKind, path: &str) -> FileVal {
        FileVal {
            kind,
            path: path.to_string(),
            utf8: false,
            rbuf: Vec::new(),
            rpos: 0,
            src_eof: false,
            wbuf: Vec::new(),
            can_read: true,
            can_write: true,
            buf_char: None,
        }
    }

    pub fn is_null(&self) -> bool {
        matches!(self.kind, FileKind::Null)
    }
    pub fn is_closed(&self) -> bool {
        matches!(self.kind, FileKind::Closed)
    }

    pub fn write_str(&mut self, s: &str) -> RtResult<()> {
        if !self.can_write {
            return Err(Signal::exn("FILE_ERROR"));
        }
        match &mut self.kind {
            FileKind::Null => Ok(()),
            FileKind::Stdout => {
                let out = std::io::stdout();
                let mut l = out.lock();
                let _ = l.write_all(s.as_bytes());
                Ok(())
            }
            FileKind::Stderr => {
                let _ = std::io::stderr().write_all(s.as_bytes());
                Ok(())
            }
            FileKind::Disk(_) | FileKind::Tcp(_) => {
                if self.utf8 || s.chars().any(|c| (c as u32) > 255) {
                    self.wbuf.extend_from_slice(s.as_bytes());
                } else if s.is_ascii() {
                    self.wbuf.extend_from_slice(s.as_bytes());
                } else {
                    self.wbuf.extend(s.chars().map(|c| c as u32 as u8));
                }
                if matches!(self.kind, FileKind::Tcp(_)) || self.wbuf.len() > 1 << 16 {
                    self.flush_w()?;
                }
                Ok(())
            }
            FileKind::Stdin => Ok(()),
            FileKind::Listener(_) | FileKind::Pipe | FileKind::Mem | FileKind::Closed => {
                Err(Signal::exn("FILE_ERROR"))
            }
        }
    }

    pub fn write_bytes(&mut self, b: &[u8]) -> RtResult<()> {
        if !self.can_write {
            return Err(Signal::exn("FILE_ERROR"));
        }
        match &mut self.kind {
            FileKind::Stdout => {
                let _ = std::io::stdout().write_all(b);
                Ok(())
            }
            FileKind::Stderr => {
                let _ = std::io::stderr().write_all(b);
                Ok(())
            }
            FileKind::Disk(_) | FileKind::Tcp(_) => {
                self.wbuf.extend_from_slice(b);
                self.flush_w()
            }
            FileKind::Null => Ok(()),
            _ => Err(Signal::exn("FILE_ERROR")),
        }
    }

    fn flush_w(&mut self) -> RtResult<()> {
        if self.wbuf.is_empty() {
            return Ok(());
        }
        let buf = std::mem::take(&mut self.wbuf);
        let r = match &mut self.kind {
            FileKind::Disk(f) => {
                // writing after reading: reposition to logical position
                if self.rpos < self.rbuf.len() {
                    let back = (self.rbuf.len() - self.rpos) as i64;
                    let _ = f.seek(SeekFrom::Current(-back));
                }
                self.rbuf.clear();
                self.rpos = 0;
                f.write_all(&buf)
            }
            FileKind::Tcp(s) => s.write_all(&buf),
            _ => Ok(()),
        };
        r.map_err(|_| Signal::exn("FILE_ERROR"))
    }

    pub fn flush(&mut self) -> RtResult<()> {
        self.flush_w()?;
        match &mut self.kind {
            FileKind::Stdout => {
                let _ = std::io::stdout().flush();
            }
            FileKind::Disk(f) => {
                let _ = f.flush();
            }
            FileKind::Tcp(s) => {
                let _ = s.flush();
            }
            _ => {}
        }
        Ok(())
    }

    pub fn close(&mut self) -> RtResult<()> {
        self.flush()?;
        match &self.kind {
            FileKind::Stdin | FileKind::Stdout | FileKind::Stderr | FileKind::Null => {}
            _ => {
                if let FileKind::Tcp(s) = &self.kind {
                    let _ = s.shutdown(std::net::Shutdown::Both);
                }
                self.kind = FileKind::Closed;
            }
        }
        Ok(())
    }

    /// Try to read more bytes from the source into the buffer. Returns false at EOF.
    fn fill(&mut self) -> bool {
        if self.src_eof {
            return false;
        }
        if self.rpos > 0 && self.rpos == self.rbuf.len() {
            self.rbuf.clear();
            self.rpos = 0;
        }
        if !self.wbuf.is_empty() {
            let _ = self.flush_w();
        }
        let mut tmp = [0u8; 16384];
        let n = match &mut self.kind {
            FileKind::Disk(f) => f.read(&mut tmp).unwrap_or(0),
            FileKind::Tcp(s) => s.read(&mut tmp).unwrap_or(0),
            FileKind::Stdin => {
                let _ = std::io::stdout().flush();
                std::io::stdin().read(&mut tmp).unwrap_or(0)
            }
            _ => 0,
        };
        if n == 0 {
            self.src_eof = true;
            return false;
        }
        self.rbuf.extend_from_slice(&tmp[..n]);
        true
    }

    fn avail(&self) -> usize {
        self.rbuf.len() - self.rpos
    }

    pub fn at_eof(&mut self) -> bool {
        // Seed7 eof(file) reports bufferChar == EOF.
        if let Some(c) = self.buf_char {
            return c == EOF_CHAR;
        }
        self.peek().is_none()
    }

    fn decode_char(&mut self) -> Option<char> {
        if self.avail() == 0 && !self.fill() {
            return None;
        }
        let b = self.rbuf[self.rpos];
        if !self.utf8 || b < 0x80 {
            self.rpos += 1;
            return Some(b as char);
        }
        let need = if b >= 0xF0 {
            4
        } else if b >= 0xE0 {
            3
        } else if b >= 0xC0 {
            2
        } else {
            1
        };
        while self.avail() < need {
            if !self.fill() {
                break;
            }
        }
        let n = need.min(self.avail());
        let sl = &self.rbuf[self.rpos..self.rpos + n];
        match std::str::from_utf8(sl) {
            Ok(s) => {
                let c = s.chars().next().unwrap_or('\u{FFFD}');
                self.rpos += n;
                Some(c)
            }
            Err(_) => {
                self.rpos += 1;
                Some(b as char)
            }
        }
    }

    pub fn getc(&mut self) -> Option<char> {
        let c = self.decode_char();
        self.buf_char = Some(c.unwrap_or(EOF_CHAR));
        c
    }

    /// Current bufferChar for scanner functions (lookahead character).
    pub fn cur_char(&mut self) -> char {
        if let Some(c) = self.buf_char {
            return c;
        }
        self.peek().unwrap_or(EOF_CHAR)
    }

    /// Advance to the next character (loads it into bufferChar).
    /// If bufferChar was only peeked (not consumed from the stream),
    /// the peeked character is consumed first.
    pub fn advance_char(&mut self) -> char {
        if self.buf_char.is_none() {
            let _ = self.decode_char();
        }
        self.getc().unwrap_or(EOF_CHAR)
    }

    pub fn set_buf_char(&mut self, c: char) {
        self.buf_char = Some(c);
    }

    pub fn peek(&mut self) -> Option<char> {
        let save = self.rpos;
        let c = self.decode_char();
        if c.is_some() {
            self.rpos = save;
        }
        c
    }

    pub fn has_next(&mut self) -> bool {
        self.peek().is_some()
    }

    pub fn getln(&mut self) -> String {
        let mut out = String::new();
        loop {
            match self.decode_char() {
                None => {
                    self.buf_char = Some(EOF_CHAR);
                    break;
                }
                Some('\n') => {
                    self.buf_char = Some('\n');
                    break;
                }
                Some(c) => out.push(c),
            }
        }
        if self.buf_char == Some('\n') && out.ends_with('\r') {
            out.pop();
        }
        out
    }

    /// getln plus consumption of the terminating newline (for readln).
    pub fn getln_consuming(&mut self) -> String {
        self.getln()
    }

    pub fn gets(&mut self, n: usize) -> String {
        let mut out = String::new();
        let sock = matches!(self.kind, FileKind::Tcp(_) | FileKind::Stdin);
        if sock && self.avail() == 0 {
            self.fill();
        }
        let mut cnt = 0;
        while cnt < n {
            if sock && self.avail() == 0 {
                break;
            }
            match self.decode_char() {
                None => {
                    self.buf_char = Some(EOF_CHAR);
                    break;
                }
                Some(c) => {
                    self.buf_char = Some(c);
                    out.push(c);
                    cnt += 1;
                }
            }
        }
        out
    }

    pub fn getwd(&mut self) -> String {
        // Mirrors Seed7 filWordRead: skip spaces/tabs, read until
        // space/tab/newline/EOF; the terminator is consumed and stored
        // as bufferChar. A '\r' right before '\n' is dropped.
        let mut out = String::new();
        let mut term: Option<char> = None;
        loop {
            match self.decode_char() {
                None => {
                    term = Some(EOF_CHAR);
                    break;
                }
                Some(c) if c == ' ' || c == '\t' => {
                    if out.is_empty() {
                        continue;
                    }
                    term = Some(c);
                    break;
                }
                Some('\n') => {
                    term = Some('\n');
                    break;
                }
                Some(c) => out.push(c),
            }
        }
        if term == Some('\n') && out.ends_with('\r') {
            out.pop();
        }
        self.buf_char = term;
        out
    }

    pub fn read_all(&mut self) -> String {
        let mut out = String::new();
        while let Some(c) = self.decode_char() {
            out.push(c);
        }
        out
    }

    pub fn seek(&mut self, pos: i64) -> RtResult<()> {
        self.flush_w()?;
        if matches!(self.kind, FileKind::Mem) {
            if pos < 1 {
                return Err(Signal::exn("RANGE_ERROR"));
            }
            self.rpos = (pos - 1) as usize;
            self.src_eof = true;
            self.buf_char = None;
            return Ok(());
        }
        self.rbuf.clear();
        self.rpos = 0;
        self.src_eof = false;
        self.buf_char = None;
        match &mut self.kind {
            FileKind::Disk(f) => {
                if pos < 1 {
                    return Err(Signal::exn("RANGE_ERROR"));
                }
                f.seek(SeekFrom::Start((pos - 1) as u64))
                    .map(|_| ())
                    .map_err(|_| Signal::exn("FILE_ERROR"))
            }
            _ => Err(Signal::exn("FILE_ERROR")),
        }
    }

    pub fn tell(&mut self) -> RtResult<i64> {
        self.flush_w()?;
        let pending = self.avail() as i64;
        match &mut self.kind {
            FileKind::Disk(f) => f
                .stream_position()
                .map(|p| p as i64 - pending + 1)
                .map_err(|_| Signal::exn("FILE_ERROR")),
            FileKind::Mem => Ok(self.rpos as i64 + 1),
            _ => Err(Signal::exn("FILE_ERROR")),
        }
    }

    pub fn length(&mut self) -> RtResult<i64> {
        self.flush_w()?;
        match &self.kind {
            FileKind::Disk(f) => f
                .metadata()
                .map(|m| m.len() as i64)
                .map_err(|_| Signal::exn("FILE_ERROR")),
            FileKind::Mem => Ok(self.rbuf.len() as i64),
            _ => Err(Signal::exn("FILE_ERROR")),
        }
    }
}

// ------------------------------------------------------------ shared std files

thread_local! {
    static STD_IN: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Stdin, "STD_IN")));
    static GRAPH_KEYBOARD: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Stdin, "GRAPH_KEYBOARD")));
    static KEYBOARD_FILE: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Stdin, "KEYBOARD")));
    static STD_OUT: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Stdout, "STD_OUT")));
    static STD_ERR: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Stderr, "STD_ERR")));
    static STD_NULL: Rc<RefCell<FileVal>> = Rc::new(RefCell::new(FileVal::new(FileKind::Null, "STD_NULL")));
}

pub fn std_in() -> Value {
    Value::File(STD_IN.with(|f| f.clone()))
}
pub fn graph_keyboard() -> Value {
    Value::File(GRAPH_KEYBOARD.with(|f| f.clone()))
}
pub fn keyboard() -> Value {
    Value::File(KEYBOARD_FILE.with(|f| f.clone()))
}

/// Simulated quit key for headless runs: when RS7_QUIT_KEY is set
/// (e.g. by the corpus runner), getc on the graph keyboard at EOF
/// returns this char instead of the EOF char, so event loops that
/// quit on 'q' terminate as they would when a user presses q.
/// When the configured char is 'q', calls alternate q/n/q/... so
/// that prompts waiting for a Y/N answer also terminate.
pub fn quit_key_char() -> Option<char> {
    static QUIT: std::sync::OnceLock<Option<char>> = std::sync::OnceLock::new();
    static CALLS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    let base = *QUIT.get_or_init(|| {
        std::env::var("RS7_QUIT_KEY")
            .ok()
            .and_then(|s| s.chars().next())
    });
    let base = base?;
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    if base == 'q' && n % 2 == 1 {
        Some('n')
    } else {
        Some(base)
    }
}
/// Simulated line input at EOF for STDIN readln when RS7_QUIT_KEY
/// is set: cycles q / n / quit / n so that line-oriented prompts
/// (single-char answers as well as word commands) terminate.
pub fn quit_line_text() -> Option<String> {
    static CALLS: std::sync::atomic::AtomicUsize =
        std::sync::atomic::AtomicUsize::new(0);
    std::env::var("RS7_QUIT_KEY").ok()?;
    let n = CALLS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
    Some(match n % 4 {
        0 => "q",
        2 => "quit",
        _ => "n",
    }
    .to_string())
}
pub fn std_out() -> Value {
    Value::File(STD_OUT.with(|f| f.clone()))
}
pub fn std_err() -> Value {
    Value::File(STD_ERR.with(|f| f.clone()))
}
pub fn std_null() -> Value {
    Value::File(STD_NULL.with(|f| f.clone()))
}

pub const CLIB_NULL_PATH: &str = "\u{1}clib_null_file";

pub fn clib_null() -> Value {
    Value::File(Rc::new(RefCell::new(FileVal::new(FileKind::Null, CLIB_NULL_PATH))))
}

pub fn open_stri_file(content: &str) -> Value {
    let mut fv = FileVal::new(FileKind::Mem, "");
    if content.chars().all(|c| (c as u32) <= 255) {
        // Latin-1 byte storage: byte positions == char positions, which
        // tell/seek and the bitstream close() math rely on.
        fv.utf8 = false;
        fv.rbuf = content.chars().map(|c| c as u32 as u8).collect();
    } else {
        fv.utf8 = true;
        fv.rbuf = content.as_bytes().to_vec();
    }
    fv.rpos = 0;
    fv.src_eof = true;
    fv.can_write = false;
    Value::File(Rc::new(RefCell::new(fv)))
}

pub fn flush_std() {
    let _ = std::io::stdout().flush();
}

pub fn wrap_file(f: FileVal) -> Value {
    Value::File(Rc::new(RefCell::new(f)))
}

/// `open(name, mode)`; returns STD_NULL on failure.
pub fn open_file(path: &str, mode: &str) -> Value {
    let m: String = mode.chars().filter(|c| *c != 'b' && *c != 't').collect();
    let mut o = OpenOptions::new();
    match m.as_str() {
        "r" => {
            o.read(true);
        }
        "w" => {
            o.write(true).create(true).truncate(true);
        }
        "a" => {
            o.append(true).create(true);
        }
        "r+" => {
            o.read(true).write(true);
        }
        "w+" => {
            o.read(true).write(true).create(true).truncate(true);
        }
        "a+" => {
            o.read(true).append(true).create(true);
        }
        _ => return std_null(),
    }
    // opening a directory for reading must fail like Seed7
    if let Ok(md) = std::fs::metadata(path) {
        if md.is_dir() {
            return std_null();
        }
    }
    let (can_read, can_write) = match m.as_str() {
        "r" => (true, false),
        "w" | "a" => (false, true),
        "r+" | "w+" | "a+" => (true, true),
        _ => (true, true),
    };
    match o.open(path) {
        Ok(f) => {
            let mut fv = FileVal::new(FileKind::Disk(f), path);
            fv.can_read = can_read;
            fv.can_write = can_write;
            wrap_file(fv)
        }
        Err(_) => std_null(),
    }
}

/// `popen(command, mode)`: run a shell command and expose its stdout as a pipe file.
pub fn open_pipe(cmd: &str, mode: &str) -> Value {
    let m: String = mode.chars().filter(|c| *c != 'b' && *c != 't' && *c != '8').collect();
    if m != "r" {
        return std_null();
    }
    let output = match std::process::Command::new("sh").arg("-c").arg(cmd).output() {
        Ok(o) => o,
        Err(_) => return std_null(),
    };
    let mut fv = FileVal::new(FileKind::Pipe, cmd);
    fv.can_read = true;
    fv.can_write = false;
    fv.utf8 = mode.contains('8');
    fv.rbuf = output.stdout;
    fv.rpos = 0;
    fv.src_eof = true;
    wrap_file(fv)
}

pub fn open_utf8(path: &str, mode: &str) -> Value {
    let v = open_file(path, mode);
    if let Value::File(f) = &v {
        f.borrow_mut().utf8 = true;
    }
    v
}

pub fn open_inet_socket(host: &str, port: i64) -> Value {
    if !(0..=65535).contains(&port) {
        return std_null();
    }
    let addr = format!("{}:{}", host, port);
    let mut it = match addr.to_socket_addrs() {
        Ok(it) => it,
        Err(_) => return std_null(),
    };
    for a in &mut it {
        if let Ok(s) = TcpStream::connect_timeout(&a, Duration::from_secs(20)) {
            let _ = s.set_nodelay(true);
            return wrap_file(FileVal::new(FileKind::Tcp(s), &addr));
        }
    }
    std_null()
}

pub fn open_inet_listener(port: i64) -> RtResult<Value> {
    if !(0..=65535).contains(&port) {
        return Err(Signal::exn("RANGE_ERROR"));
    }
    match TcpListener::bind(("0.0.0.0", port as u16)) {
        Ok(l) => Ok(wrap_file(FileVal::new(FileKind::Listener(l), "listener"))),
        Err(_) => Err(Signal::exn("FILE_ERROR")),
    }
}

pub fn accept_conn(l: &Rc<RefCell<FileVal>>) -> RtResult<Value> {
    let lst = {
        let b = l.borrow();
        match &b.kind {
            FileKind::Listener(l) => l.try_clone().map_err(|_| Signal::exn("FILE_ERROR"))?,
            _ => return Err(Signal::exn("FILE_ERROR")),
        }
    };
    match lst.accept() {
        Ok((s, a)) => {
            let _ = s.set_nodelay(true);
            Ok(wrap_file(FileVal::new(FileKind::Tcp(s), &a.to_string())))
        }
        Err(_) => Err(Signal::exn("FILE_ERROR")),
    }
}

// ------------------------------------------------------------------ helpers

pub fn bytes_to_latin1(b: &[u8]) -> String {
    b.iter().map(|&c| c as char).collect()
}

pub fn str_to_bytes(s: &str) -> Vec<u8> {
    s.chars()
        .map(|c| if (c as u32) < 256 { c as u32 as u8 } else { b'?' })
        .collect::<Vec<u8>>()
}

/// Open a file for reading without updating its atime (O_NOATIME when
/// permitted, falling back to a plain open). Clone/getf semantics in
/// Seed7 tests rely on stable atimes.
#[cfg(unix)]
pub fn open_read_noatime(path: &str) -> std::io::Result<std::fs::File> {
    use std::os::unix::fs::OpenOptionsExt;
    const O_NOATIME: i32 = 0x40000;
    match std::fs::OpenOptions::new().read(true).custom_flags(O_NOATIME).open(path) {
        Ok(f) => Ok(f),
        Err(_) => std::fs::OpenOptions::new().read(true).open(path),
    }
}
#[cfg(not(unix))]
pub fn open_read_noatime(path: &str) -> std::io::Result<std::fs::File> {
    std::fs::OpenOptions::new().read(true).open(path)
}

pub fn get_f(path: &str) -> String {
    use std::io::Read;
    let mut b = Vec::new();
    match open_read_noatime(path).and_then(|mut f| f.read_to_end(&mut b).map(|_| f)) {
        Ok(_) => bytes_to_latin1(&b),
        Err(_) => String::new(),
    }
}

pub fn put_f(path: &str, content: &str) -> RtResult<()> {
    std::fs::write(path, str_to_bytes(content)).map_err(|_| Signal::exn("FILE_ERROR"))
}

// ------------------------------------------------------------------- HTTP

fn find_sub(h: &[u8], n: &[u8]) -> Option<usize> {
    if n.is_empty() || h.len() < n.len() {
        return None;
    }
    h.windows(n.len()).position(|w| w == n)
}

fn dechunk(mut body: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    loop {
        let Some(p) = find_sub(body, b"\r\n") else { break };
        let size_s = String::from_utf8_lossy(&body[..p]).to_string();
        let size_s = size_s.split(';').next().unwrap_or("").trim().to_string();
        let Ok(size) = usize::from_str_radix(&size_s, 16) else { break };
        body = &body[p + 2..];
        if size == 0 {
            break;
        }
        if body.len() < size {
            out.extend_from_slice(body);
            break;
        }
        out.extend_from_slice(&body[..size]);
        body = &body[size..];
        if body.starts_with(b"\r\n") {
            body = &body[2..];
        }
    }
    out
}

/// Fetch `location` (host[:port]/path, no scheme). Follows up to 5 redirects.
pub fn get_http(location: &str) -> RtResult<String> {
    let mut loc = location.to_string();
    for _ in 0..6 {
        let (hostport, path) = match loc.find('/') {
            Some(i) => (loc[..i].to_string(), loc[i..].to_string()),
            None => (loc.clone(), "/".to_string()),
        };
        let (host, port) = match hostport.rfind(':') {
            Some(i) => (hostport[..i].to_string(), hostport[i + 1..].parse::<u16>().unwrap_or(80)),
            None => (hostport.clone(), 80),
        };
        let addr = format!("{}:{}", host, port);
        let mut stream = match addr
            .to_socket_addrs()
            .ok()
            .and_then(|mut it| it.find_map(|a| TcpStream::connect_timeout(&a, Duration::from_secs(20)).ok()))
        {
            Some(s) => s,
            None => return Ok(String::new()),
        };
        let _ = stream.set_read_timeout(Some(Duration::from_secs(60)));
        let req = format!(
            "GET {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: rs7\r\nAccept: */*\r\nConnection: close\r\n\r\n",
            path, hostport
        );
        if stream.write_all(req.as_bytes()).is_err() {
            return Ok(String::new());
        }
        let mut data = Vec::new();
        let _ = stream.read_to_end(&mut data);
        let Some(hp) = find_sub(&data, b"\r\n\r\n") else {
            return Ok(String::new());
        };
        let head = String::from_utf8_lossy(&data[..hp]).to_string();
        let body = &data[hp + 4..];
        let mut lines = head.lines();
        let status_line = lines.next().unwrap_or("");
        let status: u32 = status_line
            .split_whitespace()
            .nth(1)
            .and_then(|s| s.parse().ok())
            .unwrap_or(0);
        let mut chunked = false;
        let mut location_hdr: Option<String> = None;
        for l in lines {
            let ll = l.to_ascii_lowercase();
            if ll.starts_with("transfer-encoding:") && ll.contains("chunked") {
                chunked = true;
            }
            if ll.starts_with("location:") {
                location_hdr = Some(l[9..].trim().to_string());
            }
        }
        if (301..=308).contains(&status) {
            if let Some(l) = location_hdr {
                if let Some(rest) = l.strip_prefix("http://") {
                    loc = rest.to_string();
                    continue;
                } else if l.starts_with('/') {
                    loc = format!("{}{}", hostport, l);
                    continue;
                } else if l.starts_with("https://") {
                    return get_https(&l["https://".len()..]);
                }
            }
        }
        let body = if chunked { dechunk(body) } else { body.to_vec() };
        return Ok(bytes_to_latin1(&body));
    }
    Ok(String::new())
}

/// HTTPS is delegated to `curl` when it is installed (no TLS stack in the runtime).
pub fn get_https(location: &str) -> RtResult<String> {
    let url = format!("https://{}", location);
    let out = std::process::Command::new("curl")
        .args(["-sSL", "--max-time", "60", &url])
        .output();
    match out {
        Ok(o) if o.status.success() => Ok(bytes_to_latin1(&o.stdout)),
        _ => Ok(String::new()),
    }
}
