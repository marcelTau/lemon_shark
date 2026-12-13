/// Simple fixed-capacity stack-allocated string for formatting log lines
/// without heap allocation.
#[derive(Clone)]
pub(super) struct StackString<const N: usize = 512> {
    buf: [u8; N],
    len: usize,
    truncated: bool,
}

impl<const N: usize> StackString<N> {
    pub(super) const fn new() -> Self {
        Self {
            buf: [0u8; N],
            len: 0,
            truncated: false,
        }
    }

    pub(super) fn as_bytes(&self) -> &[u8] {
        &self.buf[..self.len]
    }

    pub(super) fn append(&mut self, s: &str) {
        self.buf[self.len..self.len + s.len()].copy_from_slice(s.as_bytes());
        self.len += s.len();
    }
}

impl<const N: usize> Default for StackString<N> {
    fn default() -> Self {
        Self::new()
    }
}

impl<const N: usize> core::fmt::Write for StackString<N> {
    fn write_str(&mut self, s: &str) -> core::fmt::Result {
        if self.truncated {
            return Ok(());
        }
        if s.len() <= N - self.len {
            self.append(s);
            return Ok(());
        }

        // A later formatting fragment can overflow an exact fit. Reclaim
        // space from earlier fragments for the marker and line ending.
        let marker = if self.as_bytes().starts_with(b"\x1b[") {
            "... [truncated]\x1b[0m\n"
        } else {
            "... [truncated]\n"
        };
        let marker = if N >= marker.len() {
            marker
        } else {
            &"...\n"[..N.min(4)]
        };
        let limit = N - marker.len();
        if self.len > limit {
            self.len = str::from_utf8(self.as_bytes())
                .unwrap()
                .floor_char_boundary(limit);
        } else {
            self.append(&s[..s.floor_char_boundary(limit - self.len)]);
        }
        self.append(marker);
        self.truncated = true;
        Ok(())
    }
}
