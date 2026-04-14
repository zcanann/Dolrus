use common_errors::DolrusError;
use emulation_gba_io::GbaIoRegisterBank;

use crate::{GbaTimerController, GbaTimerId};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaTimerMmioRegisterKind {
    Reload,
    Control,
}

impl GbaTimerController {
    pub fn write_mmio_halfword(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        register_offset: u16,
        value: u16,
    ) -> Result<(), DolrusError> {
        let (timer_id, register_kind) = timer_register_kind(register_offset).ok_or_else(|| {
            DolrusError::new(format!(
                "GBA timer MMIO register offset 0x{register_offset:04X} is not owned by the timer controller"
            ))
        })?;

        match register_kind {
            GbaTimerMmioRegisterKind::Reload => {
                self.write_reload(timer_id, value);
                if !self.read_control(register_bank, timer_id)?.enabled() {
                    self.write_counter(register_bank, timer_id, value)?;
                }
                Ok(())
            }
            GbaTimerMmioRegisterKind::Control => self.write_control(register_bank, timer_id, value),
        }
    }
}

fn timer_register_kind(register_offset: u16) -> Option<(GbaTimerId, GbaTimerMmioRegisterKind)> {
    GbaTimerId::ALL.iter().copied().find_map(|timer_id| {
        if register_offset == timer_id.counter_register_offset() {
            Some((timer_id, GbaTimerMmioRegisterKind::Reload))
        } else if register_offset == timer_id.control_register_offset() {
            Some((timer_id, GbaTimerMmioRegisterKind::Control))
        } else {
            None
        }
    })
}
