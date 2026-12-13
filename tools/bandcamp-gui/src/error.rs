use std::{fmt, io};

#[derive(Debug)]
pub enum Error {
    Io(io::Error),
    Invalid(&'static str),
    Child(String),
    Cancelled,
}
impl From<io::Error> for Error {
    fn from(e: io::Error) -> Self {
        Self::Io(e)
    }
}
impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Io(e) => write!(f, "{e}"),
            Self::Invalid(s) => f.write_str(s),
            Self::Child(s) => f.write_str(s),
            Self::Cancelled => f.write_str("cancelled"),
        }
    }
}

pub type Result<T> = std::result::Result<T, Error>;
