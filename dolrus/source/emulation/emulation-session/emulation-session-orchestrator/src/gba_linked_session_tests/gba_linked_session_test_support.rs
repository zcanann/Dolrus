mod arm_opcode_test_support;
mod bios_test_support;
mod cartridge_test_support;
mod joybus_test_support;
mod session_builder_test_support;

pub(crate) use bios_test_support::*;
pub(crate) use cartridge_test_support::*;
pub(crate) use common_errors::DolrusError;
pub(crate) use common_types::FrameIndex;
pub(crate) use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
pub(crate) use emulation_gba_loader::GbaProgramLoadRequest;
pub(crate) use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};
pub(crate) use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
pub(crate) use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};
pub(crate) use joybus_test_support::*;
pub(crate) use session_builder_test_support::*;

pub(crate) use crate::{
    GbaLinkedSession, GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    GbaLinkedSessionStepOutcome,
};

pub(crate) const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
pub(crate) const TEST_OFFICIAL_GBA_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
pub(crate) const TEST_GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;

pub(crate) trait GbaLinkedSessionStepTestSupport {
    fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionStepOutcome, DolrusError>;
}

impl GbaLinkedSessionStepTestSupport for GbaLinkedSession {
    fn step(
        &mut self,
        elapsed_cycles: u32,
    ) -> Result<GbaLinkedSessionStepOutcome, DolrusError> {
        let mut step_outcome = GbaLinkedSessionStepOutcome::default();
        self.step_into(elapsed_cycles, &mut step_outcome)?;
        Ok(step_outcome)
    }
}
