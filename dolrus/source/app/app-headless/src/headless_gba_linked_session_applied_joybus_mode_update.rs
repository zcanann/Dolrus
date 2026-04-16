#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate {
    session_step_index: usize,
    console_index: usize,
    joybus_control: u16,
    joybus_status: u16,
}

impl HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate {
    pub const fn new(
        session_step_index: usize,
        console_index: usize,
        joybus_control: u16,
        joybus_status: u16,
    ) -> Self {
        Self {
            session_step_index,
            console_index,
            joybus_control,
            joybus_status,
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
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    GameBoyPlayer(HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate),
}

impl From<HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate> for HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    fn from(applied_joybus_mode_update: HeadlessGbaLinkedSessionGameBoyPlayerAppliedJoybusModeUpdate) -> Self {
        Self::GameBoyPlayer(applied_joybus_mode_update)
    }
}

impl HeadlessGbaLinkedSessionAppliedJoybusModeUpdate {
    pub const fn session_step_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.session_step_index(),
        }
    }

    pub const fn console_index(&self) -> usize {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.console_index(),
        }
    }

    pub const fn joybus_control(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.joybus_control(),
        }
    }

    pub const fn joybus_status(&self) -> u16 {
        match self {
            Self::GameBoyPlayer(applied_joybus_mode_update) => applied_joybus_mode_update.joybus_status(),
        }
    }
}
