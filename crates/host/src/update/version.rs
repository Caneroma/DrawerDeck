//! Release version numbers: `vMAJOR.MINOR.PATCH` tags compared numerically.

use std::fmt;

/// A plain `MAJOR.MINOR.PATCH` version. Pre-release and build suffixes are not
/// versions, so they parse to `None`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Version {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
}

impl Version {
    pub const fn new(major: u64, minor: u64, patch: u64) -> Self {
        Self {
            major,
            minor,
            patch,
        }
    }

    /// Parses `1.2.3` or `v1.2.3`. Anything else (including `v1.2.3-rc1` and
    /// `v1.2.3+build`) returns `None`.
    pub fn parse(text: &str) -> Option<Self> {
        let body = text.strip_prefix('v').unwrap_or(text);
        let mut parts = body.split('.');
        let major = number(parts.next()?)?;
        let minor = number(parts.next()?)?;
        let patch = number(parts.next()?)?;
        if parts.next().is_some() {
            return None;
        }
        Some(Self::new(major, minor, patch))
    }

    /// The version this binary was built as.
    pub fn current() -> Self {
        Self::parse(env!("CARGO_PKG_VERSION")).unwrap_or(Self::new(0, 0, 0))
    }

    /// The version as a person reads it: "0.2.0 alpha" while the major number is 0,
    /// else the plain number ("1.0.0"). The number itself stays plain in files, in
    /// the protocol and in the comparison of versions.
    pub fn label(&self) -> String {
        if self.major == 0 {
            format!("{self} alpha")
        } else {
            self.to_string()
        }
    }
}

/// Digits only, no leading zeros (except `0` itself).
fn number(part: &str) -> Option<u64> {
    if part.is_empty() || !part.bytes().all(|byte| byte.is_ascii_digit()) {
        return None;
    }
    if part.len() > 1 && part.starts_with('0') {
        return None;
    }
    part.parse().ok()
}

impl fmt::Display for Version {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}.{}.{}", self.major, self.minor, self.patch)
    }
}
