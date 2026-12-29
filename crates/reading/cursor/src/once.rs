// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

use std::fmt;
use std::sync::OnceLock;

use crate::Refused;

/// What a game may hold once, read when it is first asked for. That it holds none is kept too, and why it was refused.
pub struct Once<T>(OnceLock<Result<Option<T>, Refused>>);

impl<T> Default for Once<T> {
    fn default() -> Self {
        Once(OnceLock::new())
    }
}

impl<T> fmt::Debug for Once<T> {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("Once").field("read", &self.0.get().is_some()).finish_non_exhaustive()
    }
}

impl<T> Once<T> {
    /// Returns what `read` gave the first time. It is called again only after [`Refused::Io`], as the source may succeed then.
    pub fn get(&self, read: impl FnOnce() -> Result<Option<T>, Refused>) -> Result<Option<&T>, Refused> {
        let held = match self.0.get() {
            Some(held) => held,
            None => match read() {
                Err(Refused::Io(kind)) => return Err(Refused::Io(kind)),
                read => self.0.get_or_init(|| read),
            },
        };
        Ok(held.as_ref().map_err(Clone::clone)?.as_ref())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_is_read_once_is_kept_an_error_too_but_not_a_source_that_failed() {
        let (once, failed) = (Once::default(), Refused::Io(std::io::ErrorKind::ResourceBusy));
        assert_eq!(once.get(|| Err(failed.clone())), Err(failed));
        assert_eq!(once.get(|| Ok(Some(1))), Ok(Some(&1)));
        assert_eq!(once.get(|| panic!("read twice")), Ok(Some(&1)));
        let once = Once::<u8>::default();
        assert_eq!(once.get(|| Err(Refused::Magic)), Err(Refused::Magic));
        assert_eq!(once.get(|| panic!("read twice")), Err(Refused::Magic));
    }
}
