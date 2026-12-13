use crate::Res;
use std::collections::BTreeMap;

#[derive(Debug)]
pub enum Json {
    Null,
    Str(String),
    Num(String),
    Bool(bool),
    List(Vec<Json>),
    Map(BTreeMap<String, Json>),
}

impl Json {
    pub fn field(&self, key: &str) -> &Self {
        if let Self::Map(m) = self {
            if let Some(v) = m.get(key) {
                return v;
            }
        }
        &Self::Null
    }
    pub fn string(&self) -> Res<&str> {
        match self {
            Self::Null => Ok(""),
            Self::Str(s) => Ok(s),
            _ => Err("expected string".into()),
        }
    }
    pub fn number<T: std::str::FromStr>(&self, default: T) -> Res<T> {
        match self {
            Self::Null => Ok(default),
            Self::Num(s) => s.parse().map_err(|_| "invalid number".into()),
            _ => Err("expected number".into()),
        }
    }
}

struct Reader<'a> {
    rest: &'a str,
    budget: usize,
}
pub fn parse(s: &str) -> Res<Json> {
    let mut r = Reader {
        rest: s,
        budget: 250000,
    };
    let v = r.value(0)?;
    r.space();
    if r.rest.is_empty() {
        Ok(v)
    } else {
        Err("trailing JSON".into())
    }
}
impl Reader<'_> {
    fn space(&mut self) {
        self.rest = self.rest.trim_start_matches([' ', '\t', '\r', '\n']);
    }
    fn eat(&mut self, s: &str) -> bool {
        if let Some(rest) = self.rest.strip_prefix(s) {
            self.rest = rest;
            return true;
        }
        false
    }
    fn need(&mut self, s: &str) -> Res<()> {
        if self.eat(s) {
            Ok(())
        } else {
            Err(format!("expected {s}"))
        }
    }
    fn next(&mut self) -> Res<char> {
        let mut it = self.rest.chars();
        let c = it.next().ok_or("unexpected end of JSON input")?;
        self.rest = it.as_str();
        Ok(c)
    }
    fn hex(&mut self) -> Res<u16> {
        let mut n = 0;
        for _ in 0..4 {
            n = n * 16 + self.next()?.to_digit(16).ok_or("bad hex")? as u16;
        }
        Ok(n)
    }
    fn unicode(&mut self) -> Res<char> {
        let a = self.hex()?;
        let mut pair = vec![a];
        if (0xd800..=0xdbff).contains(&a) {
            self.need("\\u")?;
            pair.push(self.hex()?);
        }
        String::from_utf16(&pair)
            .map_err(|_| "invalid surrogate")?
            .chars()
            .next()
            .ok_or_else(|| "empty escape".into())
    }
    fn string(&mut self) -> Res<String> {
        self.need("\"")?;
        let mut s = String::new();
        loop {
            let c = match self.next()? {
                '"' => return Ok(s),
                '\\' => match self.next()? {
                    c @ ('"' | '\\' | '/') => c,
                    'n' => '\n',
                    'r' => '\r',
                    't' => '\t',
                    'b' => '\x08',
                    'f' => '\x0c',
                    'u' => self.unicode()?,
                    _ => return Err("invalid escape".into()),
                },
                c if c < ' ' => return Err("control in string".into()),
                c => c,
            };
            s.push(c);
        }
    }
    fn digits(&mut self) -> Res<()> {
        let old = self.rest.len();
        self.rest = self.rest.trim_start_matches(|c: char| c.is_ascii_digit());
        if old == self.rest.len() {
            return Err("expected digit".into());
        }
        Ok(())
    }
    fn number(&mut self) -> Res<Json> {
        let s = self.rest;
        self.eat("-");
        if !self.eat("0") {
            self.digits()?
        }
        if self.eat(".") {
            self.digits()?
        }
        if self.eat("e") || self.eat("E") {
            if !self.eat("+") {
                self.eat("-");
            }
            self.digits()?;
        }
        Ok(Json::Num(s[..s.len() - self.rest.len()].into()))
    }
    fn value(&mut self, d: usize) -> Res<Json> {
        if d > 48 || self.budget == 0 {
            return Err("JSON limit exceeded".into());
        }
        self.budget -= 1;
        self.space();
        if self.eat("{") {
            return self.object(d);
        }
        if self.eat("[") {
            let mut v = vec![];
            self.space();
            if !self.eat("]") {
                loop {
                    v.push(self.value(d + 1)?);
                    self.space();
                    if self.eat("]") {
                        break;
                    }
                    self.need(",")?;
                }
            }
            return Ok(Json::List(v));
        }
        if self.rest.starts_with('"') {
            return self.string().map(Json::Str);
        }
        if self.eat("null") {
            return Ok(Json::Null);
        }
        if self.eat("true") {
            return Ok(Json::Bool(true));
        }
        if self.eat("false") {
            return Ok(Json::Bool(false));
        }
        self.number()
    }
    fn object(&mut self, d: usize) -> Res<Json> {
        let mut m = BTreeMap::new();
        self.space();
        if !self.eat("}") {
            loop {
                self.space();
                if !self.rest.starts_with('"') {
                    let c = self.next()?;
                    return Err(format!(
                        "invalid character '{c}' looking for beginning of object key string"
                    ));
                }
                let k = self.string()?;
                self.space();
                self.need(":")?;
                m.insert(k, self.value(d + 1)?);
                self.space();
                if self.eat("}") {
                    break;
                }
                self.need(",")?;
            }
        }
        Ok(Json::Map(m))
    }
}
