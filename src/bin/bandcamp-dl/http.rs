mod redirect;

use crate::{config::Config, Res};
use redirect::redirect;
use std::{ptr::null, ptr::null_mut, time::Instant};
type H = *mut std::ffi::c_void;
type W = *const u16;

#[link(name = "winhttp")]
extern "system" {
    fn WinHttpOpen(agent: W, mode: u32, proxy: W, bypass: W, flags: u32) -> H;
    fn WinHttpCloseHandle(h: H) -> i32;
    fn WinHttpSetTimeouts(h: H, a: i32, b: i32, c: i32, d: i32) -> i32;
    fn WinHttpConnect(h: H, host: W, port: u16, reserved: u32) -> H;
    fn WinHttpOpenRequest(h: H, verb: W, path: W, v: W, r: W, a: *const W, f: u32) -> H;
    fn WinHttpSetOption(h: H, k: u32, v: *const u32, n: u32) -> i32;
    fn WinHttpSendRequest(h: H, s: W, n: u32, p: H, len: u32, total: u32, ctx: usize) -> i32;
    fn WinHttpReceiveResponse(h: H, p: H) -> i32;
    fn WinHttpQueryHeaders(h: H, k: u32, key: W, b: *mut u16, n: *mut u32, i: *mut u32) -> i32;
    fn WinHttpReadData(h: H, b: *mut u8, n: u32, r: *mut u32) -> i32;
}
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain([0]).collect()
}
fn error() -> String {
    format!("winhttp: {}", std::io::Error::last_os_error())
}
fn check(ok: i32) -> Res<()> {
    if ok == 0 {
        return Err(error());
    }
    Ok(())
}
struct Handle(H);
impl Drop for Handle {
    fn drop(&mut self) {
        // safety: this owner closes a non-null handle exactly once.
        unsafe {
            WinHttpCloseHandle(self.0);
        }
    }
}
pub struct Client(Handle);
// safety: only the winhttp session is shared. each call owns its connection and request,
// and scoped threads finish before the session is dropped. no session options change.
unsafe impl Sync for Client {}
impl Client {
    pub fn new(c: &Config) -> Res<Self> {
        let p = c.get("proxy");
        let mode = match p {
            "system" | "" => 4,
            "none" => 1,
            _ => 3,
        };
        let proxy = wide(p);
        let name = if mode == 3 { proxy.as_ptr() } else { null() };
        // safety: synchronous calls borrow terminated strings and valid session handles.
        unsafe {
            let h = Handle::new(WinHttpOpen(
                wide("BandcampDownloader").as_ptr(),
                mode,
                name,
                null(),
                0,
            ))?;
            check(WinHttpSetTimeouts(h.0, 10000, 10000, 30000, 30000))?;
            Ok(Self(h))
        }
    }
    pub fn request(&self, url: &str, head: bool, offset: usize, limit: usize) -> Res<Response> {
        let start = Instant::now();
        let (_conn, req, code, len, range, delay) = self.open(url, head, offset)?;
        let mut r = Response {
            code,
            len,
            range,
            delay,
            body: vec![],
        };
        if !head && matches!(code, 200 | 206) {
            crate::events::response(code, &r.range, r.len);
            r.body = req.read(limit, start).map_err(|e| {
                if e.starts_with("response") {
                    format!("get {url}: {e}")
                } else {
                    e
                }
            })?;
            if r.len.is_some_and(|n| n != r.body.len()) {
                return Err("unexpected EOF".into());
            }
        }
        Ok(r)
    }
    // streams the body to the sink in fixed chunks instead of buffering it
    pub fn download(
        &self,
        url: &str,
        offset: usize,
        limit: usize,
        sink: &mut dyn FnMut(u32, &[u8]) -> Res<()>,
    ) -> Res<Streamed> {
        let start = Instant::now();
        let (_conn, req, code, len, range, delay) = self.open(url, false, offset)?;
        let mut written = 0usize;
        if matches!(code, 200 | 206) {
            crate::events::response(code, &range, len);
            let mut b = [0; 32768];
            while start.elapsed().as_secs() < 120 {
                let mut n = 0;
                // safety: the synchronous call cannot write beyond b.len() bytes.
                check(unsafe {
                    WinHttpReadData(req.0, b.as_mut_ptr(), b.len() as u32, &mut n)
                })?;
                if n == 0 {
                    if len.is_some_and(|n| n != written) {
                        return Err("unexpected EOF".into());
                    }
                    return Ok(Streamed {
                        code,
                        range,
                        delay,
                        written,
                    });
                }
                if written + n as usize > limit {
                    return Err(format!("get {url}: response exceeds {limit} bytes"));
                }
                sink(code, &b[..n as usize])?;
                written += n as usize;
                crate::events::bytes(n as usize);
                crate::progress::update(n as usize, false);
            }
            return Err("request timeout".into());
        }
        Ok(Streamed {
            code,
            range,
            delay,
            written,
        })
    }
    fn open(
        &self,
        url: &str,
        head: bool,
        offset: usize,
    ) -> Res<(Handle, Handle, u32, Option<usize>, String, f64)> {
        let mut u = url.trim().to_string();
        for hop in 1..=5 {
            let base = root(&u)?;
            let secure = base.starts_with("https:");
            let authority = base.split_once("://").ok_or("missing host")?.1;
            let (host, port) = match authority.rsplit_once(':') {
                Some((host, p)) if !p.contains(']') => {
                    (host, p.parse().map_err(|_| "bad port")?)
                }
                _ => (authority, if secure { 443 } else { 80 }),
            };
            let tail = u[base.len()..].split('#').next().unwrap_or_default();
            let path = if tail.starts_with('/') {
                tail.into()
            } else {
                format!("/{tail}")
            };
            // safety: the parent session and host string live through connect.
            let conn = Handle::new(unsafe {
                WinHttpConnect(self.0 .0, wide(host).as_ptr(), port, 0)
            })?;
            let req = conn.send(head, secure, &path, offset)?;
            let code = req.header(19).parse().map_err(|_| "no status")?;
            if matches!(code, 301 | 302 | 303 | 307 | 308) {
                u = redirect(url, &u, req.header(33).trim(), hop)?;
                continue;
            }
            let len = req.header(5).parse().ok();
            let range = req.header(53);
            let delay = crate::retry::delay(&req.header(36));
            return Ok((conn, req, code, len, range, delay));
        }
        Err("too many redirects".into())
    }
}
impl Handle {
    fn new(h: H) -> Res<Self> {
        if h.is_null() {
            Err(error())
        } else {
            Ok(Self(h))
        }
    }
    fn send(&self, head: bool, tls: bool, path: &str, offset: usize) -> Res<Self> {
        let verb = wide(if head { "HEAD" } else { "GET" });
        let path = wide(path);
        let flags = if tls { 0x800000 } else { 0 };
        let header = wide(&format!("Range: bytes={offset}-\r\n"));
        let (ptr, n) = if offset > 0 {
            (header.as_ptr(), u32::MAX)
        } else {
            (null(), 0)
        };
        // safety: winhttp copies synchronous request inputs before these buffers drop.
        unsafe {
            let h = WinHttpOpenRequest(
                self.0,
                verb.as_ptr(),
                path.as_ptr(),
                null(),
                null(),
                null(),
                flags,
            );
            let req = Self::new(h)?;
            check(WinHttpSetOption(h, 63, &2, 4))?;
            check(WinHttpSendRequest(h, ptr, n, null_mut(), 0, 0, 0))?;
            check(WinHttpReceiveResponse(h, null_mut()))?;
            Ok(req)
        }
    }
    fn header(&self, id: u32) -> String {
        let mut b = [0; 8192];
        let mut n = 16384;
        // safety: n is the buffer capacity in bytes, read only on success.
        let ok = unsafe {
            WinHttpQueryHeaders(self.0, id, null(), b.as_mut_ptr(), &mut n, null_mut())
        };
        if ok == 0 {
            return String::new();
        }
        String::from_utf16_lossy(&b[..n as usize / 2])
    }
    fn read(&self, max: usize, start: Instant) -> Res<Vec<u8>> {
        let mut b = [0; 32768];
        let mut out = vec![];
        while start.elapsed().as_secs() < 120 {
            let mut n = 0;
            // safety: the synchronous call cannot write beyond b.len() bytes.
            check(unsafe { WinHttpReadData(self.0, b.as_mut_ptr(), b.len() as u32, &mut n) })?;
            if n == 0 {
                return Ok(out);
            }
            if out.len() + n as usize > max {
                return Err(format!("response exceeds {max} bytes"));
            }
            crate::events::bytes(n as usize);
            crate::progress::update(n as usize, false);
            out.extend_from_slice(&b[..n as usize]);
        }
        Err("request timeout".into())
    }
}
pub struct Response {
    pub code: u32,
    pub len: Option<usize>,
    pub range: String,
    pub delay: f64,
    pub body: Vec<u8>,
}
pub struct Streamed {
    pub code: u32,
    pub range: String,
    pub delay: f64,
    pub written: usize,
}
pub fn root(s: &str) -> Res<&str> {
    let s = s.trim();
    let tail = s
        .strip_prefix("http://")
        .or_else(|| s.strip_prefix("https://"))
        .ok_or_else(|| format!("invalid url {s:?}: scheme must be http or https"))?;
    let host = tail.split(['/', '?', '#']).next().unwrap_or_default();
    if host.is_empty() || host.starts_with(':') {
        return Err(format!("invalid url {s:?}: missing host"));
    }
    if s.len() > 8192 || s.contains(['\\', '\0', '\r', '\n']) || host.contains(['@', ' ']) {
        return Err("invalid url".into());
    }
    Ok(&s[..s.len() - tail.len() + host.len()])
}
