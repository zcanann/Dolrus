#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum ArmRegisterBank {
    None,
    Fiq,
    Irq,
    Supervisor,
    Abort,
    Undefined,
}

impl ArmRegisterBank {
    pub const fn index(self) -> usize {
        match self {
            Self::None => 0,
            Self::Fiq => 1,
            Self::Irq => 2,
            Self::Supervisor => 3,
            Self::Abort => 4,
            Self::Undefined => 5,
        }
    }
}
