#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaSerialJoybusCommand {
    Poll,
    Reset,
    Receive { received_data: u32 },
    Transfer,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaSerialJoybusCommandOutcome {
    interrupt_requested: bool,
    response_bytes: [u8; 5],
    response_len: usize,
}

impl GbaSerialJoybusCommandOutcome {
    pub(crate) const fn new(
        interrupt_requested: bool,
        response_bytes: [u8; 5],
        response_len: usize,
    ) -> Self {
        Self {
            interrupt_requested,
            response_bytes,
            response_len,
        }
    }

    pub const fn interrupt_requested(&self) -> bool {
        self.interrupt_requested
    }

    pub fn response_bytes(&self) -> &[u8] {
        &self.response_bytes[..self.response_len]
    }

    pub const fn response_len(&self) -> usize {
        self.response_len
    }
}
