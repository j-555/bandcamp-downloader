use super::root;
use crate::Res;
pub fn redirect(orig: &str, u: &str, loc: &str, hop: i32) -> Res<String> {
    let prefix = format!("get {orig}: Get {loc:?}:");
    if hop >= 5 {
        return Err(format!("{prefix} too many redirects"));
    }
    let base = root(u)?;
    if let Some((scheme, _)) = loc.split_once(':') {
        if !scheme.contains(['/', '?']) {
            if !matches!(scheme, "http" | "https") {
                return Err(format!("{prefix} blocked redirect to scheme {scheme:?}"));
            }
            return Ok(loc.into());
        }
    }
    if loc.starts_with("//") {
        let (scheme, _) = base.split_once(':').ok_or("missing scheme")?;
        return Ok(format!("{scheme}:{loc}"));
    }
    if loc.starts_with('?') {
        let path = u.split(['?', '#']).next().ok_or("missing path")?;
        return Ok(format!("{path}{loc}"));
    }
    if loc.starts_with('/') {
        return Ok(format!("{base}{loc}"));
    }
    let dir = u.rsplit_once('/').map_or(base, |p| p.0);
    Ok(format!(
        "{}/{loc}",
        if dir.len() < base.len() { base } else { dir }
    ))
}
