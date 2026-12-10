// SPDX-License-Identifier: MIT
//! HTTP/1.1 over TCP or TLS, driven by poll so the window stays live while
//! a page loads: a `Fetch` is advanced with `step()` whenever its socket is
//! readable. Only the name lookup and the TCP connect block (with a timeout).
//!
//! - TLS 1.2 and 1.3 with rustls and the RustCrypto algorithms (pure Rust),
//!   checked against the Mozilla root certificates built into the program.
//! - Keep-alive: an idle connection per server is kept for a minute, so a
//!   page's images don't each pay for a TLS handshake. rustls also resumes
//!   sessions, which skips the certificate checks on a new connection.
//! - gzip and deflate bodies, chunked transfer, redirects (in the caller),
//!   cookies (kept in memory only), and a size limit on every body.
//! - The board has no real-time clock. When the system time is earlier than
//!   the time the program was built, certificates are checked against the
//!   time a web server reports (the Date header of a plain HTTP reply).

use crate::url::Url;
use std::io::{self, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::os::fd::{AsRawFd, RawFd};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::WebPkiServerVerifier;
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::{DigitallySignedStruct, SignatureScheme};

const CONNECT_TIMEOUT: Duration = Duration::from_secs(10);
const IDLE_TIMEOUT: Duration = Duration::from_secs(30);
const KEEP_IDLE: Duration = Duration::from_secs(60);
const MAX_IDLE_CONNS: usize = 4;

pub struct Request {
    pub url: Url,
    /// (content type, body) for a POST
    pub post: Option<(String, Vec<u8>)>,
    /// The largest body accepted, after decompression
    pub max_bytes: usize,
    /// At the limit: keep what arrived (a page), or fail (an image)
    pub truncate: bool,
    pub accept: &'static str,
    pub referer: Option<String>,
    /// A download: a successful (2xx) body goes into this file as it
    /// comes, not into memory, with no size limit, and is asked for
    /// uncompressed
    pub save: Option<std::fs::File>,
}

pub struct Response {
    pub url: Url,
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The body was cut at the size limit
    pub truncated: bool,
}

impl Response {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }
}

pub enum Poll {
    Pending,
    Done(Response),
    Failed(String),
}

enum Stream {
    Plain(TcpStream),
    Tls(Box<rustls::ClientConnection>, TcpStream),
}

struct Conn {
    key: String,
    stream: Stream,
}

impl Conn {
    fn sock(&self) -> &TcpStream {
        match &self.stream {
            Stream::Plain(s) | Stream::Tls(_, s) => s,
        }
    }
}

enum Framing {
    Length(usize),
    Chunked,
    Close,
    Empty,
}

#[derive(PartialEq)]
enum Chunk {
    Size,
    Data(usize),
    DataEnd,
    Trailer,
}

#[derive(PartialEq)]
enum Phase {
    Head,
    Body,
    Done,
}

pub struct Fetch {
    req: Request,
    conn: Option<Conn>,
    reused: bool,
    out: Vec<u8>,
    out_pos: usize,
    pending: Vec<u8>,
    phase: Phase,
    status: u16,
    headers: Vec<(String, String)>,
    framing: Framing,
    chunk: Chunk,
    body: Vec<u8>,
    truncated: bool,
    keep_alive: bool,
    got_any: bool,
    last_activity: Instant,
    /// Bytes received so far, for progress
    pub received: usize,
    /// The body's size, when the server said
    pub expected: Option<usize>,
}

pub struct Net {
    tls: Arc<rustls::ClientConfig>,
    idle: Vec<(Conn, Instant)>,
    cookies: Vec<Cookie>,
    pub user_agent: String,
    probed_time: bool,
}

struct Cookie {
    domain: String,
    host_only: bool,
    secure: bool,
    path: String,
    name: String,
    value: String,
}

/// No private keys: xweb shows no client certificate, and the provider's
/// own loader brings in RSA, ECDSA and Ed25519 signing (about 50 KB of
/// code, held in the memory all the board's programs share).
#[derive(Debug)]
struct NoKeys;

impl rustls::crypto::KeyProvider for NoKeys {
    fn load_private_key(
        &self,
        _: rustls::pki_types::PrivateKeyDer<'static>,
    ) -> Result<Arc<dyn rustls::sign::SigningKey>, rustls::Error> {
        Err(rustls::Error::General("no client keys".into()))
    }
}

impl Net {
    pub fn new(user_agent: &str) -> Net {
        let provider = Arc::new(rustls::crypto::CryptoProvider {
            key_provider: &NoKeys,
            ..rustls_rustcrypto::provider()
        });
        let roots = rustls::RootCertStore {
            roots: webpki_roots::TLS_SERVER_ROOTS.to_vec(),
        };
        let inner = WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider.clone())
            .build()
            .expect("root certificates");
        let tls = rustls::ClientConfig::builder_with_provider(provider)
            .with_safe_default_protocol_versions()
            .expect("TLS versions")
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(ClockVerifier(inner)))
            .with_no_client_auth();
        Net {
            tls: Arc::new(tls),
            idle: Vec::new(),
            cookies: Vec::new(),
            user_agent: user_agent.to_string(),
            probed_time: false,
        }
    }

    /// Start a request. Blocks for the name lookup and the connect.
    pub fn start(&mut self, req: Request) -> Result<Fetch, String> {
        if req.url.scheme == "data" {
            return Err("data: URLs are read with data_url()".into());
        }
        if !req.url.is_http() {
            return Err(format!("can't open {} URLs", req.url.scheme));
        }
        let mut f = Fetch {
            out: Vec::new(),
            out_pos: 0,
            conn: None,
            reused: false,
            pending: Vec::new(),
            phase: Phase::Head,
            status: 0,
            headers: Vec::new(),
            framing: Framing::Close,
            chunk: Chunk::Size,
            body: Vec::new(),
            truncated: false,
            keep_alive: true,
            got_any: false,
            last_activity: Instant::now(),
            received: 0,
            expected: None,
            req,
        };
        f.out = self.request_bytes(&f.req);
        self.attach(&mut f, true)?;
        Ok(f)
    }

    fn key(u: &Url) -> String {
        format!("{}://{}:{}", u.scheme, u.host, u.port)
    }

    /// Give the fetch a connection: an idle one to the same server if
    /// allowed, else a new one.
    fn attach(&mut self, f: &mut Fetch, may_reuse: bool) -> Result<(), String> {
        let key = Net::key(&f.req.url);
        self.idle.retain(|(_, t)| t.elapsed() < KEEP_IDLE);
        if may_reuse {
            if let Some(i) = self.idle.iter().position(|(c, _)| c.key == key) {
                let (c, _) = self.idle.swap_remove(i);
                f.conn = Some(c);
                f.reused = true;
                return f.send_request();
            }
        }
        let u = &f.req.url;
        if u.scheme == "https" && !clock_is_set() && !self.probed_time {
            self.probed_time = true;
            probe_date(&u.host);
        }
        let addrs: Vec<_> = (u.host.as_str(), u.port)
            .to_socket_addrs()
            .map_err(|e| format!("can't find {}: {}", u.host, short_err(&e)))?
            .collect();
        let mut last = format!("can't find {}", u.host);
        let mut sock = None;
        for a in addrs
            .iter()
            .filter(|a| a.is_ipv4())
            .chain(addrs.iter().filter(|a| a.is_ipv6()))
        {
            match TcpStream::connect_timeout(a, CONNECT_TIMEOUT) {
                Ok(s) => {
                    sock = Some(s);
                    break;
                }
                Err(e) => last = format!("can't connect to {}: {}", u.host, short_err(&e)),
            }
        }
        let sock = sock.ok_or(last)?;
        let _ = sock.set_nodelay(true);
        sock.set_nonblocking(true).map_err(|e| e.to_string())?;
        let stream = if u.scheme == "https" {
            let name = ServerName::try_from(u.host.clone())
                .map_err(|_| format!("bad host name {}", u.host))?;
            let c =
                rustls::ClientConnection::new(self.tls.clone(), name).map_err(|e| e.to_string())?;
            Stream::Tls(Box::new(c), sock)
        } else {
            Stream::Plain(sock)
        };
        f.conn = Some(Conn { key, stream });
        f.reused = false;
        f.send_request()
    }

    fn request_bytes(&self, r: &Request) -> Vec<u8> {
        let u = &r.url;
        let method = if r.post.is_some() { "POST" } else { "GET" };
        let mut s = format!(
            "{method} {} HTTP/1.1\r\nHost: {}\r\nUser-Agent: {}\r\nAccept: {}\r\n\
             Accept-Encoding: {}\r\nAccept-Language: en\r\nConnection: keep-alive\r\n",
            u.request_path(),
            u.host_header(),
            self.user_agent,
            r.accept,
            if r.save.is_some() {
                "identity"
            } else {
                "gzip, deflate"
            }
        );
        if let Some(c) = self.cookie_header(u) {
            s.push_str(&format!("Cookie: {c}\r\n"));
        }
        if let Some(rf) = &r.referer {
            s.push_str(&format!("Referer: {rf}\r\n"));
        }
        let mut b;
        if let Some((ctype, body)) = &r.post {
            s.push_str(&format!(
                "Content-Type: {ctype}\r\nContent-Length: {}\r\n\r\n",
                body.len()
            ));
            b = s.into_bytes();
            b.extend_from_slice(body);
        } else {
            s.push_str("\r\n");
            b = s.into_bytes();
        }
        b
    }

    /// Advance a fetch: call it when its socket is readable (or writable,
    /// see `wants_write`), or now and then.
    pub fn step(&mut self, f: &mut Fetch) -> Poll {
        match f.pump() {
            Ok(true) => {}
            Ok(false) => {
                if f.last_activity.elapsed() > IDLE_TIMEOUT {
                    return Poll::Failed(format!("{} timed out", f.req.url.host));
                }
                return Poll::Pending;
            }
            Err(e) => {
                // A kept-alive connection the server closed: try a new one.
                if f.reused && !f.got_any {
                    f.reset();
                    return match self.attach(f, false) {
                        Ok(()) => Poll::Pending,
                        Err(e) => Poll::Failed(e),
                    };
                }
                return Poll::Failed(e);
            }
        }
        if f.phase != Phase::Done {
            return Poll::Pending;
        }
        // finished
        for (k, v) in &f.headers {
            if k.eq_ignore_ascii_case("set-cookie") {
                self.set_cookie(&f.req.url, v);
            }
            if k.eq_ignore_ascii_case("date") && !clock_is_set() {
                if let Some(t) = parse_http_date(v) {
                    learn_time(t);
                }
            }
        }
        let conn = f.conn.take();
        if f.keep_alive && !f.truncated {
            if let Some(c) = conn {
                if self.idle.len() >= MAX_IDLE_CONNS {
                    self.idle.remove(0);
                }
                self.idle.push((c, Instant::now()));
            }
        }
        let mut resp = Response {
            url: f.req.url.clone(),
            status: f.status,
            headers: std::mem::take(&mut f.headers),
            body: std::mem::take(&mut f.body),
            truncated: f.truncated,
        };
        if let Some(enc) = resp
            .header("content-encoding")
            .map(|s| s.trim().to_ascii_lowercase())
        {
            if f.saving() && enc != "identity" {
                return Poll::Failed(format!("the server sent it {enc}-compressed"));
            }
            let limit = f.req.max_bytes;
            let r = match enc.as_str() {
                "gzip" | "x-gzip" => gunzip(&resp.body, limit),
                "deflate" => {
                    inflate(&resp.body, true, limit).or_else(|_| inflate(&resp.body, false, limit))
                }
                _ => Ok((std::mem::take(&mut resp.body), false)),
            };
            match r {
                Ok((b, cut)) => {
                    if cut && !f.req.truncate {
                        return Poll::Failed(format!("bigger than {} KB", limit / 1024));
                    }
                    resp.body = b;
                    resp.truncated |= cut;
                }
                Err(e) => return Poll::Failed(e),
            }
        }
        Poll::Done(resp)
    }

    fn cookie_header(&self, u: &Url) -> Option<String> {
        let path = u.path.split('?').next().unwrap_or("/");
        let v: Vec<String> = self
            .cookies
            .iter()
            .filter(|c| {
                if c.secure && u.scheme != "https" {
                    return false;
                }
                let host_ok = if c.host_only {
                    u.host == c.domain
                } else {
                    u.host == c.domain || u.host.ends_with(&format!(".{}", c.domain))
                };
                let path_ok = path == c.path
                    || (path.starts_with(&c.path)
                        && (c.path.ends_with('/')
                            || path.as_bytes().get(c.path.len()) == Some(&b'/')));
                host_ok && path_ok
            })
            .map(|c| format!("{}={}", c.name, c.value))
            .collect();
        (!v.is_empty()).then(|| v.join("; "))
    }

    fn set_cookie(&mut self, u: &Url, header: &str) {
        let mut parts = header.split(';');
        let Some((name, value)) = parts.next().and_then(|nv| nv.split_once('=')) else {
            return;
        };
        let (name, value) = (name.trim().to_string(), value.trim().to_string());
        if name.is_empty() || value.len() > 4096 {
            return;
        }
        let mut domain = u.host.clone();
        let mut host_only = true;
        let mut secure = false;
        let mut path = "/".to_string();
        let mut delete = false;
        for p in parts {
            let (k, v) = p.split_once('=').unwrap_or((p, ""));
            let (k, v) = (k.trim().to_ascii_lowercase(), v.trim());
            match k.as_str() {
                "domain" => {
                    let d = v.trim_start_matches('.').to_ascii_lowercase();
                    // only the host itself or a parent of it
                    if d.contains('.') && (u.host == d || u.host.ends_with(&format!(".{d}"))) {
                        domain = d;
                        host_only = false;
                    }
                }
                "path" if v.starts_with('/') => path = v.to_string(),
                "secure" => secure = true,
                "max-age" => delete = v.parse::<i64>().is_ok_and(|n| n <= 0),
                _ => {}
            }
        }
        self.cookies
            .retain(|c| !(c.name == name && c.domain == domain && c.path == path));
        if !delete {
            if self.cookies.len() >= 300 {
                self.cookies.remove(0);
            }
            self.cookies.push(Cookie {
                domain,
                host_only,
                secure,
                path,
                name,
                value,
            });
        }
    }
}

impl Fetch {
    pub fn fd(&self) -> Option<RawFd> {
        self.conn.as_ref().map(|c| c.sock().as_raw_fd())
    }

    /// Whether the fetch has output waiting for the socket to drain: poll
    /// again soon rather than waiting for input.
    pub fn wants_write(&self) -> bool {
        match self.conn.as_ref().map(|c| &c.stream) {
            Some(Stream::Tls(c, _)) => c.wants_write(),
            Some(Stream::Plain(_)) => self.out_pos < self.out.len(),
            None => false,
        }
    }

    fn reset(&mut self) {
        self.conn = None;
        self.out_pos = 0;
        self.pending.clear();
        self.phase = Phase::Head;
        self.headers.clear();
        self.body.clear();
        self.chunk = Chunk::Size;
        self.received = 0;
    }

    fn send_request(&mut self) -> Result<(), String> {
        self.last_activity = Instant::now();
        if let Some(Conn {
            stream: Stream::Tls(c, _),
            ..
        }) = &mut self.conn
        {
            // rustls holds it until the handshake is done
            c.writer().write_all(&self.out).map_err(|e| e.to_string())?;
            self.out_pos = self.out.len();
        }
        Ok(())
    }

    /// Move bytes both ways. Ok(true) once something happened.
    fn pump(&mut self) -> Result<bool, String> {
        let mut any = false;
        loop {
            let (progressed, full) = self.pump_step()?;
            any |= progressed;
            // a step stops at STEP_MAX: more may be waiting, maybe in
            // rustls, where polling the socket wouldn't show it
            if !full || self.phase == Phase::Done {
                return Ok(any);
            }
        }
    }

    /// `pump`, up to STEP_MAX bytes in: whether something happened, and
    /// whether it stopped at STEP_MAX.
    fn pump_step(&mut self) -> Result<(bool, bool), String> {
        let mut progressed = false;
        let mut eof = false;
        let mut buf = [0u8; 4096];
        let mut data: Vec<u8> = Vec::new();
        {
            let Some(conn) = self.conn.as_mut() else {
                return Err("no connection".into());
            };
            match &mut conn.stream {
                Stream::Plain(s) => {
                    while self.out_pos < self.out.len() {
                        match s.write(&self.out[self.out_pos..]) {
                            Ok(n) => {
                                self.out_pos += n;
                                progressed = true;
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(e) => return Err(short_err(&e)),
                        }
                    }
                    loop {
                        match s.read(&mut buf) {
                            Ok(0) => {
                                eof = true;
                                break;
                            }
                            Ok(n) => {
                                data.extend_from_slice(&buf[..n]);
                                if data.len() > STEP_MAX {
                                    break;
                                }
                            }
                            Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                            Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                            Err(e) => return Err(short_err(&e)),
                        }
                    }
                }
                Stream::Tls(c, s) => {
                    loop {
                        let mut moved = false;
                        while c.wants_write() {
                            match c.write_tls(s) {
                                Ok(_) => moved = true,
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                Err(e) if e.kind() == io::ErrorKind::Interrupted => {}
                                Err(e) => return Err(short_err(&e)),
                            }
                        }
                        if c.wants_read() && !eof {
                            match c.read_tls(s) {
                                Ok(0) => eof = true,
                                Ok(_) => {
                                    moved = true;
                                    if let Err(e) = c.process_new_packets() {
                                        // send the alert, then give up
                                        let _ = c.write_tls(s);
                                        return Err(tls_err(&e));
                                    }
                                }
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => {}
                                Err(e) if e.kind() == io::ErrorKind::Interrupted => moved = true,
                                Err(e) => return Err(short_err(&e)),
                            }
                        }
                        loop {
                            match c.reader().read(&mut buf) {
                                Ok(0) => {
                                    eof = true;
                                    break;
                                }
                                Ok(n) => {
                                    data.extend_from_slice(&buf[..n]);
                                    moved = true;
                                }
                                Err(e) if e.kind() == io::ErrorKind::WouldBlock => break,
                                // closed without close_notify: many servers do
                                Err(e) if e.kind() == io::ErrorKind::UnexpectedEof => {
                                    eof = true;
                                    break;
                                }
                                Err(e) => return Err(short_err(&e)),
                            }
                        }
                        progressed |= moved;
                        if !moved || eof || data.len() > STEP_MAX {
                            break;
                        }
                    }
                }
            }
        }
        let full = data.len() > STEP_MAX;
        if !data.is_empty() {
            self.got_any = true;
            self.received += data.len();
            progressed = true;
            self.feed(&data)?;
        }
        if eof && self.phase != Phase::Done {
            self.keep_alive = false;
            match (&self.phase, &self.framing) {
                (Phase::Body, Framing::Close) => self.phase = Phase::Done,
                (Phase::Head, _) if !self.got_any => {
                    return Err("the server closed the connection".into())
                }
                _ if self.req.truncate && self.phase == Phase::Body => {
                    self.truncated = true;
                    self.phase = Phase::Done;
                }
                _ => return Err("the connection was cut".into()),
            }
            progressed = true;
        }
        if progressed {
            self.last_activity = Instant::now();
        }
        Ok((progressed, full))
    }

    fn feed(&mut self, data: &[u8]) -> Result<(), String> {
        {
            match self.phase {
                Phase::Done => Ok(()),
                Phase::Head => {
                    self.pending.extend_from_slice(data);
                    let Some(end) = find_head_end(&self.pending) else {
                        if self.pending.len() > 64 * 1024 {
                            return Err("the response headers are too long".into());
                        }
                        return Ok(());
                    };
                    let head = String::from_utf8_lossy(&self.pending[..end]).into_owned();
                    let rest = self.pending.split_off(end);
                    self.pending.clear();
                    self.parse_head(&head)?;
                    let skip = if rest.starts_with(b"\r\n\r\n") {
                        4
                    } else {
                        2.min(rest.len())
                    };
                    let body_start = rest[skip..].to_vec();
                    if self.status / 100 == 1 {
                        // 100 Continue and the like: the real one follows
                        self.headers.clear();
                        return self.feed(&body_start);
                    }
                    self.phase = Phase::Body;
                    if let Framing::Empty = self.framing {
                        self.phase = Phase::Done;
                        return Ok(());
                    }
                    if let Framing::Length(0) = self.framing {
                        self.phase = Phase::Done;
                        return Ok(());
                    }
                    self.feed(&body_start)
                }
                Phase::Body => match self.framing {
                    Framing::Length(ref mut rem) => {
                        let n = (*rem).min(data.len());
                        *rem -= n;
                        let done = *rem == 0;
                        self.push_body(&data[..n])?;
                        if done {
                            self.phase = Phase::Done;
                        }
                        Ok(())
                    }
                    Framing::Close => self.push_body(data),
                    Framing::Empty => {
                        self.phase = Phase::Done;
                        Ok(())
                    }
                    Framing::Chunked => {
                        self.pending.extend_from_slice(data);
                        self.chunks()
                    }
                },
            }
        }
    }

    fn chunks(&mut self) -> Result<(), String> {
        let mut pos = 0;
        let buf = std::mem::take(&mut self.pending);
        let res = loop {
            if self.phase == Phase::Done {
                break Ok(());
            }
            match self.chunk {
                Chunk::Size | Chunk::Trailer | Chunk::DataEnd => {
                    let Some(nl) = buf[pos..].iter().position(|&b| b == b'\n') else {
                        if buf.len() - pos > 8192 {
                            break Err("chunked header line too long".to_string());
                        }
                        break Ok(());
                    };
                    let line = String::from_utf8_lossy(&buf[pos..pos + nl])
                        .trim()
                        .to_string();
                    pos += nl + 1;
                    match self.chunk {
                        Chunk::DataEnd => self.chunk = Chunk::Size,
                        Chunk::Trailer => {
                            if line.is_empty() {
                                self.phase = Phase::Done;
                            }
                        }
                        _ => {
                            let hex = line.split(';').next().unwrap_or("").trim();
                            let Ok(n) = usize::from_str_radix(hex, 16) else {
                                break Err("bad chunked encoding".to_string());
                            };
                            self.chunk = if n == 0 {
                                Chunk::Trailer
                            } else {
                                Chunk::Data(n)
                            };
                        }
                    }
                }
                Chunk::Data(n) => {
                    let take = n.min(buf.len() - pos);
                    if take == 0 {
                        break Ok(());
                    }
                    if let Err(e) = self.push_body(&buf[pos..pos + take]) {
                        break Err(e);
                    }
                    pos += take;
                    self.chunk = if take == n {
                        Chunk::DataEnd
                    } else {
                        Chunk::Data(n - take)
                    };
                }
            }
        };
        self.pending = buf[pos..].to_vec();
        res
    }

    /// The body goes into a file (`Request::save`).
    fn saving(&self) -> bool {
        self.req.save.is_some() && (200..300).contains(&self.status)
    }

    fn push_body(&mut self, d: &[u8]) -> Result<(), String> {
        if self.saving() {
            if let Some(file) = self.req.save.as_mut() {
                return file.write_all(d).map_err(|e| e.to_string());
            }
        }
        let room = self.req.max_bytes.saturating_sub(self.body.len());
        // grow by doubling, but never past the limit: Vec's own doubling
        // could hold twice the limit for a body that is then cut or refused
        let take = d.len().min(room);
        let len = self.body.len();
        if self.body.capacity() - len < take {
            let want = (self.body.capacity() * 2)
                .min(self.req.max_bytes)
                .max(len + take);
            self.body
                .try_reserve_exact(want - len)
                .map_err(|_| "out of memory".to_string())?;
        }
        if d.len() > room {
            if !self.req.truncate {
                return Err(format!("bigger than {} KB", self.req.max_bytes / 1024));
            }
            self.body.extend_from_slice(&d[..room]);
            self.truncated = true;
            self.keep_alive = false;
            self.phase = Phase::Done;
            return Ok(());
        }
        self.body.extend_from_slice(d);
        Ok(())
    }

    fn parse_head(&mut self, head: &str) -> Result<(), String> {
        let mut lines = head.lines();
        let status = lines.next().unwrap_or("");
        let mut sp = status.split_whitespace();
        let ver = sp.next().unwrap_or("");
        if !ver.starts_with("HTTP/") {
            return Err("not an HTTP response".into());
        }
        self.status = sp
            .next()
            .and_then(|s| s.parse().ok())
            .ok_or("bad status line")?;
        self.keep_alive = ver != "HTTP/1.0";
        self.headers.clear();
        for l in lines {
            if let Some((k, v)) = l.split_once(':') {
                self.headers
                    .push((k.trim().to_string(), v.trim().to_string()));
            }
        }
        let h = |n: &str| {
            self.headers
                .iter()
                .find(|(k, _)| k.eq_ignore_ascii_case(n))
                .map(|(_, v)| v.to_ascii_lowercase())
        };
        if let Some(c) = h("connection") {
            if c.contains("close") {
                self.keep_alive = false;
            } else if c.contains("keep-alive") {
                self.keep_alive = true;
            }
        }
        self.framing = if self.status == 204 || self.status == 304 || self.status / 100 == 1 {
            Framing::Empty
        } else if h("transfer-encoding").is_some_and(|t| t.contains("chunked")) {
            Framing::Chunked
        } else if let Some(n) = h("content-length").and_then(|v| v.trim().parse::<usize>().ok()) {
            self.expected = Some(n);
            // (to a file: no room needed, and no limit)
            let saving = self.saving();
            // room for it all at once (growing by doubling needs half as
            // much again, twice over); if the heap has it
            if !saving {
                let _ = self.body.try_reserve_exact(n.min(self.req.max_bytes));
            }
            let compressed = h("content-encoding").is_some_and(|e| e != "identity");
            if n > self.req.max_bytes && !self.req.truncate && !compressed && !saving {
                return Err(format!(
                    "{} KB, over the {} KB limit",
                    n.div_ceil(1024),
                    self.req.max_bytes / 1024
                ));
            }
            Framing::Length(n)
        } else {
            self.keep_alive = false;
            Framing::Close
        };
        Ok(())
    }
}

/// The most read in one step before what came is looked at: a response
/// over its limit is turned away at its head, not after it has all been
/// read in (on the board, a few hundred KB more is enough to fail).
const STEP_MAX: usize = 32 * 1024;

fn find_head_end(b: &[u8]) -> Option<usize> {
    let crlf = b.windows(4).position(|w| w == b"\r\n\r\n");
    let lf = b.windows(2).position(|w| w == b"\n\n");
    match (crlf, lf) {
        (Some(a), Some(b)) => Some(a.min(b)),
        (a, b) => a.or(b),
    }
}

fn short_err(e: &io::Error) -> String {
    match e.kind() {
        io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock => "timed out".into(),
        io::ErrorKind::ConnectionRefused => "connection refused".into(),
        io::ErrorKind::ConnectionReset => "connection reset".into(),
        _ => {
            let s = e.to_string();
            s.split(" (os error").next().unwrap_or(&s).to_string()
        }
    }
}

fn tls_err(e: &rustls::Error) -> String {
    match e {
        rustls::Error::InvalidCertificate(c) => format!("bad certificate: {c:?}"),
        rustls::Error::AlertReceived(a) => format!("TLS alert from the server: {a:?}"),
        _ => format!("TLS: {e}"),
    }
}

/// A data: URL's bytes and type.
pub fn data_url(u: &Url) -> Option<(String, Vec<u8>)> {
    let (meta, data) = u.path.split_once(',')?;
    let b64 = meta.ends_with(";base64");
    let mime = meta
        .trim_end_matches(";base64")
        .split(';')
        .next()
        .unwrap_or("")
        .to_string();
    let bytes = crate::url::percent_decode(data);
    let body = if b64 { base64(&bytes)? } else { bytes };
    Some((mime, body))
}

fn base64(s: &[u8]) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(s.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0);
    for &c in s {
        let v = match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            b'=' | b' ' | b'\n' | b'\r' => continue,
            _ => return None,
        };
        acc = (acc << 6) | v as u32;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

fn gunzip(b: &[u8], limit: usize) -> Result<(Vec<u8>, bool), String> {
    if b.len() < 10 || b[0] != 0x1f || b[1] != 0x8b || b[2] != 8 {
        // some servers say gzip and send it plain
        return Ok((b.to_vec(), false));
    }
    let flags = b[3];
    let mut p = 10;
    if flags & 4 != 0 {
        let n = *b.get(p).ok_or("bad gzip")? as usize
            | (*b.get(p + 1).ok_or("bad gzip")? as usize) << 8;
        p += 2 + n;
    }
    for bit in [8, 16] {
        if flags & bit != 0 {
            while p < b.len() && b[p] != 0 {
                p += 1;
            }
            p += 1;
        }
    }
    if flags & 2 != 0 {
        p += 2;
    }
    if p > b.len() {
        return Err("bad gzip data".into());
    }
    // The trailer says how big the data is: decompressed straight into a
    // buffer that size, not one that doubles as it fills (which needs the
    // old and the new at once, and on the board a block of that size).
    if b.len() >= p + 8 {
        let n = u32::from_le_bytes([
            b[b.len() - 4],
            b[b.len() - 3],
            b[b.len() - 2],
            b[b.len() - 1],
        ]) as usize;
        if n > 0 {
            if let Some(r) = inflate_sized(&b[p..], n.min(limit), n > limit) {
                return Ok(r);
            }
        }
    }
    inflate(&b[p..], false, limit)
}

/// Raw deflate data into a buffer of `size` bytes, which `cut` says is
/// less than all of it; None if it doesn't come out that size.
fn inflate_sized(b: &[u8], size: usize, cut: bool) -> Option<(Vec<u8>, bool)> {
    use miniz_oxide::inflate::core::{
        decompress, inflate_flags::TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF, DecompressorOxide,
    };
    use miniz_oxide::inflate::TINFLStatus;
    let mut out = Vec::new();
    out.try_reserve_exact(size).ok()?;
    out.resize(size, 0);
    let mut d = Box::<DecompressorOxide>::default();
    let (st, _, n) = decompress(
        &mut d,
        b,
        &mut out,
        0,
        TINFL_FLAG_USING_NON_WRAPPING_OUTPUT_BUF,
    );
    match st {
        TINFLStatus::Done if n == size => Some((out, false)),
        TINFLStatus::HasMoreOutput if cut && n == size => Some((out, true)),
        _ => None,
    }
}

/// Decompress up to `limit` bytes; true when cut short (at the limit, or
/// because the data ended early).
fn inflate(b: &[u8], zlib: bool, limit: usize) -> Result<(Vec<u8>, bool), String> {
    use miniz_oxide::inflate::{
        decompress_to_vec_with_limit, decompress_to_vec_zlib_with_limit, TINFLStatus,
    };
    let r = if zlib {
        decompress_to_vec_zlib_with_limit(b, limit)
    } else {
        decompress_to_vec_with_limit(b, limit)
    };
    match r {
        Ok(v) => Ok((v, false)),
        Err(e) => match e.status {
            TINFLStatus::HasMoreOutput | TINFLStatus::FailedCannotMakeProgress
                if !e.output.is_empty() =>
            {
                Ok((e.output, true))
            }
            _ => Err("bad compressed data".into()),
        },
    }
}

// ---- the clock ----

/// When this program was built (seconds since 1970): no certificate can be
/// checked against an earlier time than this.
fn build_time() -> u64 {
    env!("XWEB_BUILD_TIME").parse().unwrap_or(0)
}

static LEARNED: Mutex<Option<(u64, Instant)>> = Mutex::new(None);

fn system_time() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether the system clock looks right (it is after the build).
pub fn clock_is_set() -> bool {
    system_time() + 86400 >= build_time()
}

fn learn_time(t: u64) {
    // Never wind the certificate-verification clock backward below build_time()
    // (or behind a previously learned time).
    let floor = build_time();
    if t < floor {
        return;
    }
    if let Ok(mut l) = LEARNED.lock() {
        let cur = l.map_or(floor, |(prev, at)| {
            prev.saturating_add(at.elapsed().as_secs())
        });
        if t > cur {
            *l = Some((t, Instant::now()));
        }
    }
}

/// The time to check certificates against.
pub fn now() -> u64 {
    if clock_is_set() {
        return system_time();
    }
    if let Some((t, at)) = LEARNED.lock().ok().and_then(|l| *l) {
        return t + at.elapsed().as_secs();
    }
    build_time()
}

/// Ask a web server for the time, over plain HTTP: certificates then get
/// checked against it rather than against the build time. Unauthenticated,
/// so it only matters when the clock isn't set.
fn probe_date(host: &str) {
    let Ok(mut addrs) = (host, 80).to_socket_addrs() else {
        return;
    };
    let Some(a) = addrs.next() else { return };
    let Ok(mut s) = TcpStream::connect_timeout(&a, Duration::from_secs(3)) else {
        return;
    };
    let _ = s.set_read_timeout(Some(Duration::from_secs(3)));
    if write!(s, "HEAD / HTTP/1.0\r\nHost: {host}\r\n\r\n").is_err() {
        return;
    }
    let mut buf = vec![0u8; 4096];
    let mut n = 0;
    while n < buf.len() {
        match s.read(&mut buf[n..]) {
            Ok(0) | Err(_) => break,
            Ok(k) => n += k,
        }
        if buf[..n].windows(4).any(|w| w == b"\r\n\r\n") {
            break;
        }
    }
    let head = String::from_utf8_lossy(&buf[..n]);
    for l in head.lines() {
        if let Some((k, v)) = l.split_once(':') {
            if k.trim().eq_ignore_ascii_case("date") {
                if let Some(t) = parse_http_date(v.trim()) {
                    learn_time(t);
                }
            }
        }
    }
}

/// "Sun, 06 Nov 1994 08:49:37 GMT" -> seconds since 1970
pub fn parse_http_date(s: &str) -> Option<u64> {
    let p: Vec<&str> = s.split([' ', ',', '-']).filter(|x| !x.is_empty()).collect();
    if p.len() < 5 {
        return None;
    }
    let day: u64 = p[1].parse().ok()?;
    let months = [
        "jan", "feb", "mar", "apr", "may", "jun", "jul", "aug", "sep", "oct", "nov", "dec",
    ];
    let m = months
        .iter()
        .position(|m| p[2].to_ascii_lowercase().starts_with(m))? as u64
        + 1;
    let mut y: u64 = p[3].parse().ok()?;
    if y < 100 {
        y += 2000;
    }
    if !(1970..=9999).contains(&y) {
        return None;
    }
    let t: Vec<u64> = p[4].split(':').filter_map(|x| x.parse().ok()).collect();
    if t.len() != 3 || !(1..=31).contains(&day) || t[0] > 23 || t[1] > 59 || t[2] > 60 {
        return None;
    }
    // days from civil (Howard Hinnant)
    let (yy, mm) = if m <= 2 { (y - 1, m + 9) } else { (y, m - 3) };
    let era = yy / 400;
    let yoe = yy - era * 400;
    let doy = (153 * mm + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146097 + doe - 719468;
    Some(days * 86400 + t[0] * 3600 + t[1] * 60 + t[2])
}

/// The usual certificate checks, at `now()` rather than the system time.
#[derive(Debug)]
struct ClockVerifier(Arc<WebPkiServerVerifier>);

impl ServerCertVerifier for ClockVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        ocsp: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let t = UnixTime::since_unix_epoch(Duration::from_secs(now()));
        self.0
            .verify_server_cert(end_entity, intermediates, server_name, ocsp, t)
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls12_signature(message, cert, dss)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        self.0.verify_tls13_signature(message, cert, dss)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.0.supported_verify_schemes()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn date() {
        assert_eq!(
            parse_http_date("Sun, 06 Nov 1994 08:49:37 GMT"),
            Some(784111777)
        );
        assert_eq!(
            parse_http_date("Sat, 05 Dec 2026 23:05:57 GMT"),
            Some(1796511957)
        );
        // Pre-1970 dates must not underflow u64
        assert_eq!(parse_http_date("Sun, 01 Jan 1900 00:00:00 GMT"), None);
    }

    #[test]
    fn cookies_secure_and_path() {
        let mut net = Net::new("xweb-test");
        let https_app = Url::parse("https://example.com/app/page").unwrap();
        let http_app = Url::parse("http://example.com/app/page").unwrap();
        let https_apple = Url::parse("https://example.com/apple").unwrap();
        net.set_cookie(&https_app, "sid=secret; Path=/app; Secure");
        assert_eq!(net.cookie_header(&https_app).as_deref(), Some("sid=secret"));
        assert_eq!(net.cookie_header(&http_app), None);
        assert_eq!(net.cookie_header(&https_apple), None);
    }

    #[test]
    fn b64() {
        assert_eq!(base64(b"aGVsbG8=").unwrap(), b"hello");
    }
}
