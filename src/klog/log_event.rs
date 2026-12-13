use crate::klog::stack_string::StackString;

/// Clone here is used to explicitly copy the event out of the ring buffer. One issue is that this
/// always copies the 512 bytes of the `StackString` which is unnecessary in most cases. Might be
/// worth thinking about this at some point.
#[derive(Default, Clone)]
pub(super) struct LogEvent {
    msg: StackString,
}

impl LogEvent {
    pub(super) const EMPTY: Self = Self {
        msg: StackString::new(),
    };

    pub(super) fn new(msg: StackString) -> Self {
        Self { msg }
    }

    pub(super) fn as_bytes(&self) -> &[u8] {
        self.msg.as_bytes()
    }
}
