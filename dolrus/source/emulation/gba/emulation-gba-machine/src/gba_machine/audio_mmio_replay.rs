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
    audio_mmio_snapshot: GbaMachineAudioMmioSnapshot,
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

    pub(crate) const fn audio_mmio_snapshot(&self) -> &GbaMachineAudioMmioSnapshot {
        &self.audio_mmio_snapshot
    }

    pub(crate) fn write_events(&self) -> &[GbaMachineInstructionAudioMmioWriteEvent] {
        &self.write_events
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachinePendingInstructionAudioMmioReplay {
    elapsed_instruction_cycle_count: u32,
    instruction_cycle_count: u32,
    replay_plan: GbaMachineInstructionAudioMmioReplayPlan,
}

impl GbaMachinePendingInstructionAudioMmioReplay {
    pub(crate) fn new(
        replay_plan: GbaMachineInstructionAudioMmioReplayPlan,
        instruction_cycle_count: u32,
        elapsed_instruction_cycle_count: u32,
    ) -> Result<Self, DolrusError> {
        if elapsed_instruction_cycle_count >= instruction_cycle_count {
            return Err(DolrusError::new(format!(
                "GBA machine audio MMIO replay overrun requires elapsed cycle count {} to be below the instruction cycle count {}",
                elapsed_instruction_cycle_count, instruction_cycle_count
            )));
        }

        Ok(Self {
            elapsed_instruction_cycle_count,
            instruction_cycle_count,
            replay_plan,
        })
    }

    pub(crate) const fn elapsed_instruction_cycle_count(&self) -> u32 {
        self.elapsed_instruction_cycle_count
    }

    pub(crate) const fn replay_plan(&self) -> &GbaMachineInstructionAudioMmioReplayPlan {
        &self.replay_plan
    }

    pub(crate) fn consume_cycles(
        &mut self,
        consumed_cycle_count: u32,
    ) -> Result<bool, DolrusError> {
        self.elapsed_instruction_cycle_count = self
            .elapsed_instruction_cycle_count
            .checked_add(consumed_cycle_count)
            .ok_or_else(|| DolrusError::new("GBA machine audio MMIO replay overrun elapsed cycle count overflowed"))?;
        if self.elapsed_instruction_cycle_count > self.instruction_cycle_count {
            return Err(DolrusError::new(format!(
                "GBA machine audio MMIO replay overrun advanced to cycle {}, beyond the instruction cycle count {}",
                self.elapsed_instruction_cycle_count, self.instruction_cycle_count
            )));
        }

        Ok(self.elapsed_instruction_cycle_count == self.instruction_cycle_count)
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineInstructionAudioMmioReplayTracker {
    audio_controller_snapshot: GbaAudioController,
    audio_mmio_snapshot: GbaMachineAudioMmioSnapshot,
    pending_writes: Vec<GbaMachineInstructionAudioMmioWriteKind>,
    replay_blocked: bool,
    write_events: Vec<GbaMachineInstructionAudioMmioWriteEvent>,
}

impl GbaMachineInstructionAudioMmioReplayTracker {
    pub(crate) fn new(
        audio_controller_snapshot: GbaAudioController,
        audio_mmio_snapshot: GbaMachineAudioMmioSnapshot,
    ) -> Self {
        Self {
            audio_controller_snapshot,
            audio_mmio_snapshot,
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
            audio_mmio_snapshot: self.audio_mmio_snapshot,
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

#[derive(Clone, Debug, Eq, PartialEq)]
struct GbaMachineAudioMmioHalfwordSnapshot {
    register_offset: u16,
    value: u16,
}

impl GbaMachineAudioMmioHalfwordSnapshot {
    const fn new(
        register_offset: u16,
        value: u16,
    ) -> Self {
        Self { register_offset, value }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineAudioMmioSnapshot {
    halfwords: Vec<GbaMachineAudioMmioHalfwordSnapshot>,
}

impl GbaMachineAudioMmioSnapshot {
    fn capture(register_bank: &GbaIoRegisterBank) -> Result<Self, DolrusError> {
        let mut halfwords = Vec::new();
        for register_offset in (0..GBA_IO_REGISTER_WINDOW_BYTE_COUNT).step_by(2) {
            if machine_owned_mmio_halfword_kind_for_register_offset(register_offset) != Some(GbaMachineOwnedMmioHalfwordKind::Audio) {
                continue;
            }

            let value = register_bank.read_halfword(u32::from(register_offset))?;
            halfwords.push(GbaMachineAudioMmioHalfwordSnapshot::new(register_offset, value));
        }

        Ok(Self { halfwords })
    }
}

pub(crate) fn capture_audio_mmio_snapshot(register_bank: &GbaIoRegisterBank) -> Result<GbaMachineAudioMmioSnapshot, DolrusError> {
    GbaMachineAudioMmioSnapshot::capture(register_bank)
}

pub(crate) fn restore_audio_mmio_snapshot(
    register_bank: &mut GbaIoRegisterBank,
    audio_mmio_snapshot: &GbaMachineAudioMmioSnapshot,
) -> Result<(), DolrusError> {
    for halfword_snapshot in &audio_mmio_snapshot.halfwords {
        register_bank.write_halfword(u32::from(halfword_snapshot.register_offset), halfword_snapshot.value)?;
    }

    Ok(())
}

#[cfg(test)]
mod tests {
    use emulation_gba_io::{GBA_IO_REGISTER_DISPCNT_OFFSET, GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET};

    use super::{capture_audio_mmio_snapshot, restore_audio_mmio_snapshot};

    #[test]
    fn restoring_audio_mmio_snapshot_leaves_non_audio_registers_untouched() {
        let mut register_bank = emulation_gba_io::GbaIoRegisterBank::new();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x1170)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0x1234)
            .unwrap();

        let snapshot = capture_audio_mmio_snapshot(&register_bank).unwrap();

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0xABCD)
            .unwrap();

        restore_audio_mmio_snapshot(&mut register_bank, &snapshot).unwrap();

        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET))
                .unwrap(),
            0x1170,
        );
        assert_eq!(
            register_bank
                .read_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET))
                .unwrap(),
            0xABCD,
        );
    }
}
