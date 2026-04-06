mod arm_opcode_test_support;
mod bios_test_support;
mod cartridge_test_support;
mod joybus_test_support;
mod session_builder_test_support;

pub(super) use bios_test_support::*;
pub(super) use cartridge_test_support::*;
pub(super) use common_types::FrameIndex;
pub(super) use emulation_gba_link::{GbaGameBoyPlayerJoybusCommand, GbaGameBoyPlayerJoybusResponse, GbaGameBoyPlayerPendingJoybusHostCommand};
pub(super) use emulation_gba_loader::GbaProgramLoadRequest;
pub(super) use emulation_gba_machine::{GbaMachine, GbaMachineBootPath};
pub(super) use emulation_gba_serial::{GbaSerialJoybusCommand, GbaSerialMode, GbaSerialTransferRequest, GbaSerialUnsupportedActivity};
pub(super) use emulation_session_types::{ConsoleHandle, ConsoleKind, SessionId};
pub(super) use joybus_test_support::*;
pub(super) use session_builder_test_support::*;

pub(super) use crate::{
    GbaLinkedSession, GbaLinkedSessionCompletedFrameEvent, GbaLinkedSessionGameBoyPlayerJoybusHostCommandRequest,
    GbaLinkedSessionGameBoyPlayerServicedJoybusHostCommand, GbaLinkedSessionJoybusHostCommandRequest, GbaLinkedSessionServicedJoybusHostCommand,
    GbaLinkedSessionStepOutcome,
};

pub(super) const GBA_PPU_SCANLINE_CYCLE_COUNT: u32 = 1232;
pub(super) const TEST_OFFICIAL_GBA_BIOS_CHECKSUM: u32 = 0xBAAE_187F;
pub(super) const TEST_GBA_BIOS_BYTE_COUNT: usize = 0x0000_4000;
