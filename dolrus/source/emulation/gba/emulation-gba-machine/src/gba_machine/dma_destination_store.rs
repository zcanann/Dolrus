use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_input::GbaInputController;
use emulation_gba_io::{
    GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET, GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET, GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET,
    GBA_IO_REGISTER_POSTFLG_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET, GbaIoRegisterBank,
};
use emulation_gba_memory::GbaDetachedMemory;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use super::dma_audio_binding::refresh_audio_dma_binding_for_channel;
use super::mmio_addressing::{local_io_register_offset, next_halfword_address};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, dma_channel_id_for_register_offset, machine_owned_mmio_halfword_kind_for_register_offset};
use super::mmio_store::{store_machine_mmio_halfword, store_machine_mmio_word};
use super::runtime_deadline_cache::GbaMachineRuntimeDeadlineCache;
const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_FFFF;
const GBA_IO_SYSTEM_CONTROL_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_POSTFLG_OFFSET as u32;
const GBA_MACHINE_STAGED_DMA_MMIO_WRITE_CAPACITY: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineStagedDmaMmioHalfwordWrite {
    channel_id: GbaDmaChannelId,
    register_offset: u16,
    value: u16,
}

impl Default for GbaMachineStagedDmaMmioHalfwordWrite {
    fn default() -> Self {
        Self {
            channel_id: GbaDmaChannelId::Dma0,
            register_offset: 0,
            value: 0,
        }
    }
}

#[derive(Debug, Default)]
pub(super) struct GbaMachineStagedDmaMmioWrites {
    write_count: u8,
    writes: [GbaMachineStagedDmaMmioHalfwordWrite; GBA_MACHINE_STAGED_DMA_MMIO_WRITE_CAPACITY],
}

impl GbaMachineStagedDmaMmioWrites {
    fn stage_halfword(
        &mut self,
        register_offset: u16,
        value: u16,
    ) -> Result<(), DolrusError> {
        let channel_id = dma_channel_id_for_register_offset(register_offset).ok_or_else(|| {
            DolrusError::new(format!(
                "gba machine DMA staged DMA MMIO halfword register offset 0x{register_offset:04X} does not map to a DMA channel"
            ))
        })?;
        let write_index = usize::from(self.write_count);
        if write_index >= self.writes.len() {
            return Err(DolrusError::new(format!(
                "gba machine staged more than {} DMA MMIO halfword writes for one destination store",
                self.writes.len()
            )));
        }

        self.writes[write_index] = GbaMachineStagedDmaMmioHalfwordWrite {
            channel_id,
            register_offset,
            value,
        };
        self.write_count += 1;
        Ok(())
    }
}

#[derive(Debug)]
pub(super) struct GbaMachineDmaDestinationStoreOutcome {
    audio_mmio_timed_replay_safe: bool,
    staged_dma_mmio_writes: GbaMachineStagedDmaMmioWrites,
}

impl GbaMachineDmaDestinationStoreOutcome {
    fn new(
        audio_mmio_timed_replay_safe: bool,
        staged_dma_mmio_writes: GbaMachineStagedDmaMmioWrites,
    ) -> Self {
        Self {
            audio_mmio_timed_replay_safe,
            staged_dma_mmio_writes,
        }
    }

    pub(super) const fn audio_mmio_timed_replay_safe(&self) -> bool {
        self.audio_mmio_timed_replay_safe
    }

    pub(super) fn into_staged_dma_mmio_writes(self) -> GbaMachineStagedDmaMmioWrites {
        self.staged_dma_mmio_writes
    }
}

pub(super) fn store_dma_destination<Memory>(
    audio_controller: &mut GbaAudioController,
    input_controller: &mut GbaInputController,
    ppu_controller: &mut GbaPpuController,
    serial_controller: &mut GbaSerialController,
    timer_controller: &mut GbaTimerController,
    runtime_deadline_cache: &mut GbaMachineRuntimeDeadlineCache,
    arm7tdmi_irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    arm7tdmi_low_power_state: &mut Option<GbaMachineArm7tdmiLowPowerState>,
    register_bank: &mut GbaIoRegisterBank,
    memory: &mut Memory,
    destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    transferred_value: u32,
    remaining_transfer_unit_count: u32,
) -> Result<GbaMachineDmaDestinationStoreOutcome, DolrusError>
where
    Memory: GbaDetachedMemory + ?Sized,
{
    let mut staged_dma_mmio_writes = GbaMachineStagedDmaMmioWrites::default();

    if !is_io_address(destination_address) {
        memory.store_dma(destination_address, access_width, transferred_value, remaining_transfer_unit_count)?;
        // Detached DMA memory writes only touch non-IO memory, so they do not invalidate
        // the audio controller/MMIO snapshot used by timed audio replay.
        return Ok(GbaMachineDmaDestinationStoreOutcome::new(true, staged_dma_mmio_writes));
    }

    let aligned_destination_address = access_width.aligned_address(destination_address);
    if aligned_destination_address == GBA_IO_SYSTEM_CONTROL_ADDRESS {
        store_system_control_dma_destination(
            register_bank,
            arm7tdmi_low_power_state,
            aligned_destination_address,
            access_width,
            transferred_value,
        )?;
        return Ok(GbaMachineDmaDestinationStoreOutcome::new(false, staged_dma_mmio_writes));
    }
    let register_offset = local_io_register_offset(aligned_destination_address)?;
    if machine_owned_mmio_halfword_kind_for_register_offset(register_offset) == Some(GbaMachineOwnedMmioHalfwordKind::Dma) {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => return Err(unsupported_byte_io_error(aligned_destination_address)),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                staged_dma_mmio_writes.stage_halfword(register_offset, transferred_value as u16)?;
                return Ok(GbaMachineDmaDestinationStoreOutcome::new(true, staged_dma_mmio_writes));
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let [byte_0, byte_1, byte_2, byte_3] = transferred_value.to_le_bytes();
                staged_dma_mmio_writes.stage_halfword(register_offset, u16::from_le_bytes([byte_0, byte_1]))?;
                staged_dma_mmio_writes.stage_halfword(
                    local_io_register_offset(next_halfword_address(aligned_destination_address)?)?,
                    u16::from_le_bytes([byte_2, byte_3]),
                )?;
                return Ok(GbaMachineDmaDestinationStoreOutcome::new(true, staged_dma_mmio_writes));
            }
        }
    }

    let audio_mmio_timed_replay_safe = io_destination_is_audio_mmio_timed_replay_safe(aligned_destination_address, access_width)?;
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => Err(unsupported_byte_io_error(aligned_destination_address)),
        Arm7tdmiMemoryAccessWidth::Halfword => store_machine_mmio_halfword(
            audio_controller,
            input_controller,
            ppu_controller,
            serial_controller,
            timer_controller,
            runtime_deadline_cache,
            arm7tdmi_irq_entry_delay_remaining_cycles,
            active_game_pak_irq_entry_delay_cycles,
            pending_game_pak_irq_entry_delay_cycles,
            register_bank,
            aligned_destination_address,
            transferred_value as u16,
        ),
        Arm7tdmiMemoryAccessWidth::Word => store_machine_mmio_word(
            audio_controller,
            input_controller,
            ppu_controller,
            serial_controller,
            timer_controller,
            runtime_deadline_cache,
            arm7tdmi_irq_entry_delay_remaining_cycles,
            active_game_pak_irq_entry_delay_cycles,
            pending_game_pak_irq_entry_delay_cycles,
            register_bank,
            aligned_destination_address,
            transferred_value,
        ),
    }?;

    Ok(GbaMachineDmaDestinationStoreOutcome::new(audio_mmio_timed_replay_safe, staged_dma_mmio_writes))
}

fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}

fn store_system_control_dma_destination(
    register_bank: &mut GbaIoRegisterBank,
    _arm7tdmi_low_power_state: &mut Option<GbaMachineArm7tdmiLowPowerState>,
    aligned_destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    transferred_value: u32,
) -> Result<(), DolrusError> {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => Err(unsupported_byte_io_error(aligned_destination_address)),
        Arm7tdmiMemoryAccessWidth::Halfword => Ok(()),
        Arm7tdmiMemoryAccessWidth::Word => {
            let [byte_0, byte_1, byte_2, byte_3] = transferred_value.to_le_bytes();
            let _ignored_system_control_halfword = u16::from_le_bytes([byte_0, byte_1]);
            register_bank.write_halfword(
                u32::from(local_io_register_offset(next_halfword_address(aligned_destination_address)?)?),
                u16::from_le_bytes([byte_2, byte_3]),
            )
        }
    }
}

fn io_destination_is_audio_mmio_timed_replay_safe(
    aligned_destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> Result<bool, DolrusError> {
    let lower_register_offset = local_io_register_offset(aligned_destination_address)?;

    Ok(match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => false,
        Arm7tdmiMemoryAccessWidth::Halfword => io_halfword_destination_is_audio_mmio_timed_replay_safe(lower_register_offset),
        Arm7tdmiMemoryAccessWidth::Word => {
            let upper_register_offset = local_io_register_offset(next_halfword_address(aligned_destination_address)?)?;
            io_halfword_destination_is_audio_mmio_timed_replay_safe(lower_register_offset)
                && io_halfword_destination_is_audio_mmio_timed_replay_safe(upper_register_offset)
        }
    })
}

fn io_halfword_destination_is_audio_mmio_timed_replay_safe(register_offset: u16) -> bool {
    machine_owned_mmio_kind_is_audio_mmio_timed_replay_safe(machine_owned_mmio_halfword_kind_for_register_offset(register_offset))
        || detached_io_halfword_destination_is_audio_mmio_timed_replay_safe(register_offset)
}

fn machine_owned_mmio_kind_is_audio_mmio_timed_replay_safe(machine_owned_mmio_kind: Option<GbaMachineOwnedMmioHalfwordKind>) -> bool {
    // Timed replay only restores audio controller state plus audio-owned MMIO. Input, serial,
    // and PPU writes can still affect IRQ-visible or future display state, but they stay outside
    // the audio snapshot and do not participate in timer/audio stepping itself.
    matches!(
        machine_owned_mmio_kind,
        Some(GbaMachineOwnedMmioHalfwordKind::Input) | Some(GbaMachineOwnedMmioHalfwordKind::Ppu) | Some(GbaMachineOwnedMmioHalfwordKind::Serial)
    )
}

fn detached_io_halfword_destination_is_audio_mmio_timed_replay_safe(register_offset: u16) -> bool {
    // Detached IRQ control plus visible/hidden waitstate control still affect future CPU-visible
    // behavior, but they do not change the timer/audio state that timed replay reconstructs for
    // the completed instruction.
    matches!(
        register_offset,
        GBA_IO_REGISTER_IE_OFFSET
            | GBA_IO_REGISTER_IF_OFFSET
            | GBA_IO_REGISTER_IME_OFFSET
            | GBA_IO_REGISTER_WAITCNT_OFFSET
            | GBA_IO_HIDDEN_EXWAITCNT_LO_OFFSET
            | GBA_IO_HIDDEN_EXWAITCNT_HI_OFFSET
    )
}

pub(super) fn apply_staged_dma_mmio_writes(
    dma_controller: &mut GbaDmaController,
    audio_dma_bindings: &mut [Option<GbaDmaChannelId>; 2],
    register_bank: &mut GbaIoRegisterBank,
    staged_dma_mmio_writes: GbaMachineStagedDmaMmioWrites,
) -> Result<(), DolrusError> {
    for staged_write in staged_dma_mmio_writes.writes[..usize::from(staged_dma_mmio_writes.write_count)]
        .iter()
        .copied()
    {
        dma_controller.write_mmio_halfword(register_bank, staged_write.register_offset, staged_write.value)?;
        refresh_audio_dma_binding_for_channel(register_bank, audio_dma_bindings, staged_write.channel_id)?;
    }

    Ok(())
}

fn unsupported_byte_io_error(destination_address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba machine DMA cannot write byte-wide IO address 0x{destination_address:08X}; the DMA controller only exposes halfword and word transfers"
    ))
}
