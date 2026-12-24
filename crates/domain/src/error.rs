//! One error type for the whole backend. Its text is safe to show; its source is only logged.
use crate::validate::Violation;
use std::borrow::Cow;
use std::fmt;

pub type Result<T, E = Error> = std::result::Result<T, E>;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    BadRequest,
    Unauthorized,
    Forbidden,
    NotFound,
    Conflict,
    Gone,
    Invalid,
    TooMany,
    Unavailable,
    Internal,
}

pub struct Error {
    pub kind: Kind,
    pub detail: Cow<'static, str>,
    /// Field problems, for `Kind::Invalid`.
    pub violations: Vec<Violation>,
    pub source: Option<Box<dyn std::error::Error + Send + Sync>>,
}

macro_rules! constructors {
    ($($name:ident => $kind:ident),* $(,)?) => {
        impl Error {
            $(pub fn $name(detail: impl Into<Cow<'static, str>>) -> Self {
                Self { kind: Kind::$kind, detail: detail.into(), violations: Vec::new(), source: None }
            })*
        }
    };
}
constructors! {
    bad_request => BadRequest, unauthorized => Unauthorized, forbidden => Forbidden, not_found => NotFound,
    conflict => Conflict, gone => Gone, invalid => Invalid, too_many => TooMany, unavailable => Unavailable,
    internal => Internal,
}

impl Error {
    pub fn violations(violations: Vec<Violation>) -> Self {
        Self { violations, ..Self::invalid("Invalid request") }
    }

    /// Attaches the technical cause, for the log.
    #[must_use]
    pub fn because(mut self, source: impl Into<Box<dyn std::error::Error + Send + Sync>>) -> Self {
        self.source = Some(source.into());
        self
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:?}: {}", self.kind, self.detail)?;
        let mut cause: Option<&dyn std::error::Error> = self.source.as_deref().map(|e| e as _);
        while let Some(error) = cause {
            write!(f, ": {error}")?;
            cause = error.source();
        }
        Ok(())
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.detail)
    }
}

/// Any unexpected technical error becomes an internal error. `Error` does not implement
/// `std::error::Error` itself, which is what makes this conversion possible.
impl<E: std::error::Error + Send + Sync + 'static> From<E> for Error {
    fn from(source: E) -> Self {
        Self::internal("Internal server error").because(source)
    }
}
