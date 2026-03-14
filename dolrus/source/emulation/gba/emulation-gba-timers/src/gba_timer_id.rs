use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::{
    GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET, GBA_IO_REGISTER_TM1CNT_LO_OFFSET,
    GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM2CNT_LO_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET, GBA_IO_REGISTER_TM3CNT_LO_OFFSET,
};

pub const GBA_TIMER_COUNT: usize = 4;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GbaTimerId {
    Timer0,
    Timer1,
    Timer2,
    Timer3,
}

impl GbaTimerId {
    pub const ALL: [Self; GBA_TIMER_COUNT] = [Self::Timer0, Self::Timer1, Self::Timer2, Self::Timer3];

    pub const fn index(self) -> usize {
        match self {
            Self::Timer0 => 0,
            Self::Timer1 => 1,
            Self::Timer2 => 2,
            Self::Timer3 => 3,
        }
    }

    pub const fn counter_register_offset(self) -> u16 {
        match self {
            Self::Timer0 => GBA_IO_REGISTER_TM0CNT_LO_OFFSET,
            Self::Timer1 => GBA_IO_REGISTER_TM1CNT_LO_OFFSET,
            Self::Timer2 => GBA_IO_REGISTER_TM2CNT_LO_OFFSET,
            Self::Timer3 => GBA_IO_REGISTER_TM3CNT_LO_OFFSET,
        }
    }

    pub const fn control_register_offset(self) -> u16 {
        match self {
            Self::Timer0 => GBA_IO_REGISTER_TM0CNT_HI_OFFSET,
            Self::Timer1 => GBA_IO_REGISTER_TM1CNT_HI_OFFSET,
            Self::Timer2 => GBA_IO_REGISTER_TM2CNT_HI_OFFSET,
            Self::Timer3 => GBA_IO_REGISTER_TM3CNT_HI_OFFSET,
        }
    }

    pub const fn interrupt_kind(self) -> GbaInterruptKind {
        match self {
            Self::Timer0 => GbaInterruptKind::Timer0,
            Self::Timer1 => GbaInterruptKind::Timer1,
            Self::Timer2 => GbaInterruptKind::Timer2,
            Self::Timer3 => GbaInterruptKind::Timer3,
        }
    }

    pub const fn next_timer(self) -> Option<Self> {
        match self {
            Self::Timer0 => Some(Self::Timer1),
            Self::Timer1 => Some(Self::Timer2),
            Self::Timer2 => Some(Self::Timer3),
            Self::Timer3 => None,
        }
    }

    pub const fn supports_count_up(self) -> bool {
        !matches!(self, Self::Timer0)
    }
}
