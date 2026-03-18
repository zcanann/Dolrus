use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioController;
use emulation_gba_io::GbaIoRegisterBank;

use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind_for_register_offset};

const GBA_IO_REGISTER_WINDOW_BYTE_COUNT: u16 = 0x0400;

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineInstructionAudioMmioWriteKind {
    Byte { register_offset: u16, value: u8 },
    Halfword { register_offset: u16, value: u16 },
    Word { register_offset: u16, value: u32 },
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineInstructionAudioMmioWriteEvent {
    cycle_offset: u32,
    write_kind: GbaMachineInstructionAudioMmioWriteKind,
}

impl GbaMachineInstructionAudioMmioWriteEvent {
    const fn new(
        cycle_offset: u32,
        write_kind: GbaMachineInstructionAudioMmioWriteKind,
    ) -> Self {
        Self { cycle_offset, write_kind }
    }

    pub(crate) const fn cycle_offset(&self) -> u32 {
        self.cycle_offset
    }

    pub(crate) const fn write_kind(&self) -> &GbaMachineInstructionAudioMmioWriteKind {
        &self.write_kind
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineInstructionAudioMmioReplayPlan {
    audio_controller_snapshot: GbaAudioController,
    io_register_bank_snapshot: GbaIoRegisterBank,
    replay_blocked: bool,
    write_events: Vec<GbaMachineInstructionAudioMmioWriteEvent>,
}

impl GbaMachineInstructionAudioMmioReplayPlan {
    pub(crate) fn replay_is_safe(&self) -> bool {
        !self.replay_blocked && !self.write_events.is_empty()
    }

    pub(crate) const fn audio_controller_snapshot(&self) -> &GbaAudioController {
        &self.audio_controller_snapshot
    }

    pub(crate) const fn io_register_bank_snapshot(&self) -> &GbaIoRegisterBank {
        &self.io_register_bank_snapshot
    }

    pub(crate) fn write_events(&self) -> &[GbaMachineInstructionAudioMmioWriteEvent] {
        &self.write_events
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineInstructionAudioMmioReplayTracker {
    audio_controller_snapshot: GbaAudioController,
    io_register_bank_snapshot: GbaIoRegisterBank,
    pending_writes: Vec<GbaMachineInstructionAudioMmioWriteKind>,
    replay_blocked: bool,
    write_events: Vec<GbaMachineInstructionAudioMmioWriteEvent>,
}

impl GbaMachineInstructionAudioMmioReplayTracker {
    pub(crate) fn new(
        audio_controller_snapshot: GbaAudioController,
        io_register_bank_snapshot: GbaIoRegisterBank,
    ) -> Self {
        Self {
            audio_controller_snapshot,
            io_register_bank_snapshot,
            pending_writes: Vec::new(),
            replay_blocked: false,
            write_events: Vec::new(),
        }
    }

    pub(crate) fn block_replay(&mut self) {
        self.replay_blocked = true;
    }

    pub(crate) fn finish(self) -> GbaMachineInstructionAudioMmioReplayPlan {
        GbaMachineInstructionAudioMmioReplayPlan {
            audio_controller_snapshot: self.audio_controller_snapshot,
            io_register_bank_snapshot: self.io_register_bank_snapshot,
            replay_blocked: self.replay_blocked,
            write_events: self.write_events,
        }
    }

    pub(crate) fn flush_pending_writes(
        &mut self,
        cycle_offset: u32,
    ) {
        for pending_write in self.pending_writes.drain(..) {
            self.write_events
                .push(GbaMachineInstructionAudioMmioWriteEvent::new(cycle_offset, pending_write));
        }
    }

    pub(crate) fn has_pending_writes(&self) -> bool {
        !self.pending_writes.is_empty()
    }

    pub(crate) fn record_pending_write(
        &mut self,
        write_kind: GbaMachineInstructionAudioMmioWriteKind,
    ) {
        self.pending_writes.push(write_kind);
    }
}

pub(crate) fn restore_audio_mmio_snapshot(
    register_bank: &mut GbaIoRegisterBank,
    register_bank_snapshot: &GbaIoRegisterBank,
) -> Result<(), DolrusError> {
    for register_offset in (0..GBA_IO_REGISTER_WINDOW_BYTE_COUNT).step_by(2) {
        if machine_owned_mmio_halfword_kind_for_register_offset(register_offset) != Some(GbaMachineOwnedMmioHalfwordKind::Audio) {
            continue;
        }

        let register_value = register_bank_snapshot.read_halfword(u32::from(register_offset))?;
        register_bank.write_halfword(u32::from(register_offset), register_value)?;
    }

    Ok(())
}
