use common_errors::DolrusError;
use emulation_gba_audio::GbaAudioController;
use emulation_gba_input::GbaInputController;
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GbaIoRegisterBank};
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::arm7tdmi_irq_delivery::synchronize_arm7tdmi_irq_entry_delay_from_register_bank;
use super::mmio_addressing::{local_io_register_offset, next_halfword_address};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, audio_mmio_word_register_offset, machine_owned_mmio_halfword_kind_for_register_offset};
use super::runtime_deadline_cache::{GbaMachineRuntimeDeadlineCache, invalidate_runtime_deadlines_for_mmio_store};

pub(super) fn store_machine_mmio_halfword(
    audio_controller: &mut GbaAudioController,
    input_controller: &mut GbaInputController,
    ppu_controller: &mut GbaPpuController,
    serial_controller: &mut GbaSerialController,
    timer_controller: &mut GbaTimerController,
    runtime_deadline_cache: &mut GbaMachineRuntimeDeadlineCache,
    irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    register_bank: &mut GbaIoRegisterBank,
    aligned_address: u32,
    value: u16,
) -> Result<(), DolrusError> {
    let register_offset = local_io_register_offset(aligned_address)?;
    let register_kind = machine_owned_mmio_halfword_kind_for_register_offset(register_offset);

    match register_kind {
        Some(GbaMachineOwnedMmioHalfwordKind::Audio) => audio_controller.write_mmio_halfword(register_bank, register_offset, value)?,
        Some(GbaMachineOwnedMmioHalfwordKind::Input) => input_controller
            .write_mmio_halfword(register_bank, register_offset, value)
            .map(|_| ())?,
        Some(GbaMachineOwnedMmioHalfwordKind::Ppu) => ppu_controller
            .write_mmio_halfword(register_bank, register_offset, value)
            .map(|_| ())?,
        Some(GbaMachineOwnedMmioHalfwordKind::Serial) => serial_controller
            .write_mmio_halfword(register_bank, register_offset, value)
            .map(|_| ())?,
        Some(GbaMachineOwnedMmioHalfwordKind::Timer) => timer_controller.write_mmio_halfword(register_bank, register_offset, value)?,
        Some(GbaMachineOwnedMmioHalfwordKind::Dma) => {
            return Err(DolrusError::new(format!(
                "gba machine MMIO halfword store cannot use the shared non-DMA path for DMA-owned register address 0x{aligned_address:08X}"
            )));
        }
        None => register_bank.write_halfword(u32::from(register_offset), value)?,
    }

    if register_kind.is_some() || touches_interrupt_control_halfword(register_offset) {
        synchronize_arm7tdmi_irq_entry_delay_from_register_bank(
            register_bank,
            irq_entry_delay_remaining_cycles,
            active_game_pak_irq_entry_delay_cycles,
            pending_game_pak_irq_entry_delay_cycles,
        );
    }
    invalidate_runtime_deadlines_for_mmio_store(runtime_deadline_cache, register_kind, touches_interrupt_control_halfword(register_offset));

    Ok(())
}

pub(super) fn store_machine_mmio_word(
    audio_controller: &mut GbaAudioController,
    input_controller: &mut GbaInputController,
    ppu_controller: &mut GbaPpuController,
    serial_controller: &mut GbaSerialController,
    timer_controller: &mut GbaTimerController,
    runtime_deadline_cache: &mut GbaMachineRuntimeDeadlineCache,
    irq_entry_delay_remaining_cycles: &mut Option<u32>,
    active_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: &mut Option<u32>,
    register_bank: &mut GbaIoRegisterBank,
    aligned_address: u32,
    value: u32,
) -> Result<(), DolrusError> {
    let register_offset = local_io_register_offset(aligned_address)?;
    if audio_mmio_word_register_offset(register_offset) {
        return audio_controller.write_mmio_word(register_bank, register_offset, value);
    }

    let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
    store_machine_mmio_halfword(
        audio_controller,
        input_controller,
        ppu_controller,
        serial_controller,
        timer_controller,
        runtime_deadline_cache,
        irq_entry_delay_remaining_cycles,
        active_game_pak_irq_entry_delay_cycles,
        pending_game_pak_irq_entry_delay_cycles,
        register_bank,
        aligned_address,
        u16::from_le_bytes([byte_0, byte_1]),
    )?;
    store_machine_mmio_halfword(
        audio_controller,
        input_controller,
        ppu_controller,
        serial_controller,
        timer_controller,
        runtime_deadline_cache,
        irq_entry_delay_remaining_cycles,
        active_game_pak_irq_entry_delay_cycles,
        pending_game_pak_irq_entry_delay_cycles,
        register_bank,
        next_halfword_address(aligned_address)?,
        u16::from_le_bytes([byte_2, byte_3]),
    )
}

fn touches_interrupt_control_halfword(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_IE_OFFSET | GBA_IO_REGISTER_IF_OFFSET | GBA_IO_REGISTER_IME_OFFSET
    )
}
