#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate {
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
    joybus_transmit_data: u32,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
        joybus_transmit_data: u32,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            joybus_control,
            joybus_status,
            joybus_transmit_data,
        }
    }

    pub const fn session_step_index(&self) -> usize {
        self.session_step_index
    }

    pub const fn console_index(&self) -> usize {
        self.console_index
    }

    pub const fn joybus_control(&self) -> u16 {
        self.joybus_control
    }

    pub const fn joybus_status(&self) -> u16 {
        self.joybus_status
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        self.joybus_transmit_data
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate> for HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    fn from(applied_joybus_host_transfer_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusHostTransferUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_host_transfer_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusHostTransferUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.console_index(),
        }
    }

    pub const fn joybus_control(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.joybus_control(),
        }
    }

    pub const fn joybus_status(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.joybus_status(),
        }
    }

    pub const fn joybus_transmit_data(&self) -> u32 {
        match self {
            Self::GameBoyPlayer(applied_joybus_host_transfer_update) => applied_joybus_host_transfer_update.joybus_transmit_data(),
        }
    }
}
