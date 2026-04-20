use common_errors::DolrusError;
use common_types::{ScratchSpan, ScratchVec};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_io::GbaIoRegisterBank;

use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind_for_register_offset};

const GBA_IO_REGISTER_WINDOW_BYTE_COUNT: u16 = 0x0400;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineInstructionAudioMmioWriteKind {
    Byte { register_offset: u16, value: u8 },
    Halfword { register_offset: u16, value: u16 },
    Word { register_offset: u16, value: u32 },
}

impl Default for GbaMachineInstructionAudioMmioWriteKind {
    fn default() -> Self {
        Self::Byte {
            register_offset: 0,
            value: 0,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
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

    fn set_cycle_offset(
        &mut self,
        cycle_offset: u32,
    ) {
        self.cycle_offset = cycle_offset;
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineInstructionAudioMmioReplayPlan {
    audio_controller_snapshot: GbaAudioController,
    audio_mmio_snapshot: GbaMachineAudioMmioSnapshot,
    replay_blocked: bool,
    write_event_span: ScratchSpan,
}

impl GbaMachineInstructionAudioMmioReplayPlan {
    pub(crate) fn replay_is_safe(&self) -> bool {
        !self.replay_blocked && self.write_event_span.len != 0
    }

    pub(crate) const fn audio_controller_snapshot(&self) -> &GbaAudioController {
        &self.audio_controller_snapshot
    }

    pub(crate) const fn audio_mmio_snapshot(&self) -> &GbaMachineAudioMmioSnapshot {
        &self.audio_mmio_snapshot
    }

    pub(crate) fn write_events<'scratch>(
        &self,
        write_event_scratch: &'scratch [GbaMachineInstructionAudioMmioWriteEvent],
    ) -> &'scratch [GbaMachineInstructionAudioMmioWriteEvent] {
        scratch_slice(write_event_scratch, self.write_event_span)
    }

    pub(crate) const fn write_event_count(&self) -> usize {
        self.write_event_span.len
    }

    pub(crate) fn write_event(
        &self,
        write_event_scratch: &[GbaMachineInstructionAudioMmioWriteEvent],
        index: usize,
    ) -> Option<GbaMachineInstructionAudioMmioWriteEvent> {
        self.write_events(write_event_scratch).get(index).copied()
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
    pending_write_event_count: usize,
    replay_blocked: bool,
    write_event_span: ScratchSpan,
}

impl GbaMachineInstructionAudioMmioReplayTracker {
    pub(crate) fn new(
        audio_controller_snapshot: GbaAudioController,
        audio_mmio_snapshot: GbaMachineAudioMmioSnapshot,
    ) -> Self {
        Self {
            audio_controller_snapshot,
            audio_mmio_snapshot,
            pending_write_event_count: 0,
            replay_blocked: false,
            write_event_span: ScratchSpan::empty(),
        }
    }

    pub(crate) fn block_replay(&mut self) {
        self.replay_blocked = true;
    }

    pub(crate) fn finish(self) -> GbaMachineInstructionAudioMmioReplayPlan {
        GbaMachineInstructionAudioMmioReplayPlan {
            audio_controller_snapshot: self.audio_controller_snapshot,
            audio_mmio_snapshot: self.audio_mmio_snapshot,
            replay_blocked: self.replay_blocked || self.pending_write_event_count != 0,
            write_event_span: self.write_event_span,
        }
    }

    pub(crate) fn flush_pending_writes(
        &mut self,
        cycle_offset: u32,
        write_event_scratch: &mut ScratchVec<GbaMachineInstructionAudioMmioWriteEvent>,
    ) {
        if self.pending_write_event_count == 0 {
            return;
        }

        let pending_start = self
            .write_event_span
            .len
            .checked_sub(self.pending_write_event_count)
            .expect("pending audio MMIO writes exceeded the captured write event span length");
        let pending_end = self.write_event_span.len;
        let write_events: &mut [GbaMachineInstructionAudioMmioWriteEvent] =
            scratch_slice_mut(write_event_scratch.as_mut_slice(), self.write_event_span);
        for write_event in &mut write_events[pending_start..pending_end] {
            write_event.set_cycle_offset(cycle_offset);
        }

        self.pending_write_event_count = 0;
    }

    pub(crate) fn has_pending_writes(&self) -> bool {
        self.pending_write_event_count != 0
    }

    pub(crate) fn record_pending_write(
        &mut self,
        write_kind: GbaMachineInstructionAudioMmioWriteKind,
        write_event_scratch: &mut ScratchVec<GbaMachineInstructionAudioMmioWriteEvent>,
    ) {
        if self.write_event_span.len == 0 {
            self.write_event_span.start = write_event_scratch.len();
        }

        write_event_scratch.push(GbaMachineInstructionAudioMmioWriteEvent::new(0, write_kind));
        self.write_event_span.len += 1;
        self.pending_write_event_count += 1;
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineAudioMmioHalfwordSnapshot {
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

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineAudioMmioSnapshot {
    halfword_span: ScratchSpan,
}

impl GbaMachineAudioMmioSnapshot {
    fn capture(
        register_bank: &GbaIoRegisterBank,
        halfword_scratch: &mut ScratchVec<GbaMachineAudioMmioHalfwordSnapshot>,
    ) -> Result<Self, DolrusError> {
        let halfword_start = halfword_scratch.len();
        for register_offset in (0..GBA_IO_REGISTER_WINDOW_BYTE_COUNT).step_by(2) {
            if machine_owned_mmio_halfword_kind_for_register_offset(register_offset) != Some(GbaMachineOwnedMmioHalfwordKind::Audio) {
                continue;
            }

            let value = register_bank.read_halfword(u32::from(register_offset))?;
            halfword_scratch.push(GbaMachineAudioMmioHalfwordSnapshot::new(register_offset, value));
        }

        Ok(Self {
            halfword_span: ScratchSpan {
                start: halfword_start,
                len: halfword_scratch.len() - halfword_start,
            },
        })
    }

    fn halfwords<'scratch>(
        &self,
        halfword_scratch: &'scratch [GbaMachineAudioMmioHalfwordSnapshot],
    ) -> &'scratch [GbaMachineAudioMmioHalfwordSnapshot] {
        scratch_slice(halfword_scratch, self.halfword_span)
    }
}

pub(crate) fn capture_audio_mmio_snapshot(
    register_bank: &GbaIoRegisterBank,
    halfword_scratch: &mut ScratchVec<GbaMachineAudioMmioHalfwordSnapshot>,
) -> Result<GbaMachineAudioMmioSnapshot, DolrusError> {
    GbaMachineAudioMmioSnapshot::capture(register_bank, halfword_scratch)
}

pub(crate) fn restore_audio_mmio_snapshot(
    register_bank: &mut GbaIoRegisterBank,
    audio_mmio_snapshot: &GbaMachineAudioMmioSnapshot,
    halfword_scratch: &[GbaMachineAudioMmioHalfwordSnapshot],
) -> Result<(), DolrusError> {
    for halfword_snapshot in audio_mmio_snapshot.halfwords(halfword_scratch) {
        register_bank.write_halfword(u32::from(halfword_snapshot.register_offset), halfword_snapshot.value)?;
    }

    Ok(())
}

fn scratch_slice<T>(
    values: &[T],
    span: ScratchSpan,
) -> &[T] {
    &values[span.start..span.start + span.len]
}

fn scratch_slice_mut<T>(
    values: &mut [T],
    span: ScratchSpan,
) -> &mut [T] {
    &mut values[span.start..span.start + span.len]
}

#[cfg(test)]
mod tests {
    use common_types::ScratchVec;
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

        let mut halfword_scratch = ScratchVec::new();
        let snapshot = capture_audio_mmio_snapshot(&register_bank, &mut halfword_scratch).unwrap();

        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_SOUNDCNT_LO_OFFSET), 0x0000)
            .unwrap();
        register_bank
            .write_halfword(u32::from(GBA_IO_REGISTER_DISPCNT_OFFSET), 0xABCD)
            .unwrap();

        restore_audio_mmio_snapshot(&mut register_bank, &snapshot, halfword_scratch.as_slice()).unwrap();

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
