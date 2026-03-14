use crate::GbaTimerId;

const GBA_TIMER_CONTROL_MASK: u16 = 0x00C7;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaTimerControl {
    raw_value: u16,
}

impl GbaTimerControl {
    pub const fn new(raw_value: u16) -> Self {
        Self {
            raw_value: raw_value & GBA_TIMER_CONTROL_MASK,
        }
    }

    pub const fn raw_value(self) -> u16 {
        self.raw_value
    }

    pub const fn prescaler_select(self) -> u8 {
        (self.raw_value & 0x0003) as u8
    }

    pub const fn prescaler_divider(self) -> u32 {
        match self.prescaler_select() {
            0 => 1,
            1 => 64,
            2 => 256,
            3 => 1024,
            _ => 1,
        }
    }

    pub const fn count_up(self) -> bool {
        (self.raw_value & 0x0004) != 0
    }

    pub const fn effective_count_up(
        self,
        timer_id: GbaTimerId,
    ) -> bool {
        timer_id.supports_count_up() && self.count_up()
    }

    pub const fn irq_enabled(self) -> bool {
        (self.raw_value & 0x0040) != 0
    }

    pub const fn enabled(self) -> bool {
        (self.raw_value & 0x0080) != 0
    }
}

impl From<u16> for GbaTimerControl {
    fn from(raw_value: u16) -> Self {
        Self::new(raw_value)
    }
}

#[cfg(test)]
mod tests {
    use super::GbaTimerControl;
    use crate::GbaTimerId;

    #[test]
    fn parses_gba_timer_control_bits() {
        let control = GbaTimerControl::new(0xFFFF);

        assert_eq!(control.raw_value(), 0x00C7);
        assert_eq!(control.prescaler_select(), 3);
        assert_eq!(control.prescaler_divider(), 1024);
        assert!(control.count_up());
        assert!(control.irq_enabled());
        assert!(control.enabled());
        assert!(!control.effective_count_up(GbaTimerId::Timer0));
        assert!(control.effective_count_up(GbaTimerId::Timer1));
    }
}
