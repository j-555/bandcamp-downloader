pub type Date = (i32, u32, u32);
pub fn parse(s: &str) -> Option<Date> {
    let s = s.trim();
    if !s.is_ascii() || s.starts_with(['+', '-']) {
        return None;
    }
    let (y, m, d, tail) = if s.get(4..5) == Some("-") && s.get(7..8) == Some("-") {
        (
            s.get(..4)?.parse().ok()?,
            s.get(5..7)?.parse().ok()?,
            s.get(8..10)?.parse().ok()?,
            s.get(10..)?,
        )
    } else {
        if s.get(2..3) != Some(" ") || s.get(6..7) != Some(" ") {
            return None;
        }
        let months = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec";
        let mon = s.get(3..6)?;
        let i = months
            .split(' ')
            .position(|x| x.eq_ignore_ascii_case(mon))?;
        (
            s.get(7..11)?.parse().ok()?,
            i as u32 + 1,
            s.get(..2)?.parse().ok()?,
            s.get(11..)?,
        )
    };
    if !tail.is_empty() {
        let t = tail.strip_prefix(['T', ' '])?;
        if t.get(2..3) != Some(":") || t.get(5..6) != Some(":") {
            return None;
        }
        for (i, max) in [(0, 23), (3, 59), (6, 59)] {
            if t.get(i..i + 2)?.parse::<u32>().ok()? > max {
                return None;
            }
        }
    }
    let max = match m {
        2 => 28 + u32::from(y % 4 == 0 && (y % 100 != 0 || y % 400 == 0)),
        4 | 6 | 9 | 11 => 30,
        1..=12 => 31,
        _ => return None,
    };
    (d > 0 && d <= max).then_some((y, m, d))
}
