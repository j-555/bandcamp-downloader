use crate::{
    config::Config,
    http::{Client, Response},
    Res,
};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

fn now() -> Duration {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
}
pub fn delay(v: &str) -> f64 {
    if let Ok(n) = v.parse::<u64>() {
        return n as f64;
    }
    let Some(s) = v.get(5..) else { return 0. };
    let Some((y, m, d)) = crate::dates::parse(s) else {
        return 0.;
    };
    if y < 1970 || !s.ends_with(" GMT") {
        return 0.;
    }
    let leap = |n| n / 4 - n / 100 + n / 400;
    let days = (y - 1970) * 365 + leap(y - 1) - leap(1969);
    let month = [0, 31, 59, 90, 120, 151, 181, 212, 243, 273, 304, 334][m as usize - 1];
    let days = days + month + d as i32 - 1 + if m > 2 { leap(y) - leap(y - 1) } else { 0 };
    let Some(t) = s.get(12..20) else { return 0. };
    let clock = t
        .split(':')
        .fold(0, |a, b| a * 60 + b.parse::<i32>().unwrap_or_default());
    days as f64 * 86400. + clock as f64 - now().as_secs_f64()
}
pub fn sleep(c: &Config, i: i32, hint: f64) {
    let mut base = c.num("cooldown");
    if base <= 0. {
        base = 0.2
    }
    let jitter = 1. + now().subsec_nanos() as f64 / 4e9;
    let t = (base * c.num("exponent").powi(i) * jitter).min(10.);
    std::thread::sleep(Duration::from_secs_f64(if hint < 10. {
        t.max(hint)
    } else {
        t
    }))
}
pub fn status(code: u32, u: &str) -> String {
    let suffix = match code {
        404 => ": not found",
        429 => ": rate limited",
        _ => "",
    };
    format!("http {code} for {u}{suffix}")
}
pub fn fetch(c: &Config, h: &Client, u: &str, label: Option<&str>) -> Res<Response> {
    let tries = c.num("max-tries") as i32;
    for i in 1..=tries {
        let (err, hint) = match h.request(u, label.is_some(), 0, 10 << 20) {
            Ok(r) if r.code == 200 => return Ok(r),
            Ok(r) if r.code == 429 || r.code >= 500 => (status(r.code, u), r.delay),
            Ok(r) => return Err(status(r.code, u)),
            Err(e) if e.contains("response exceeds") => return Err(e),
            Err(e) => (e, 0.),
        };
        if i == tries {
            return Err(err);
        }
        if let Some(l) = label {
            eprintln!("failed to retrieve size of {l:?} (try {i} of {tries})")
        }
        sleep(c, i, hint)
    }
    Err("no attempts".into())
}
pub fn size(c: &Config, h: &Client, u: &str, l: &str) -> usize {
    if c.yes("no-size") {
        return 0;
    }
    match fetch(c, h, u, Some(l)) {
        Ok(r) if r.len.is_some() => {
            let n = r.len.unwrap_or_default();
            if c.yes("verbose") {
                eprintln!("retrieved size of {l:?}: {n} bytes")
            }
            return n;
        }
        Err(e) if e.starts_with("http 404") => eprintln!("size lookup for {l:?} returned 404"),
        _ => eprintln!("failed to retrieve size of {l:?}; progress may be wrong"),
    }
    0
}
