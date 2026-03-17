use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_audio::GbaAudioController;
use emulation_gba_input::GbaInputController;
use emulation_gba_io::{GBA_IO_REGISTER_POSTFLG_OFFSET, GbaIoRegisterBank};
use emulation_gba_memory::GbaDetachedMemory;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::mmio_addressing::local_io_register_offset;
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind_for_register_offset};
use super::mmio_store::{store_machine_mmio_halfword, store_machine_mmio_word};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_END_ADDRESS: u32 = 0x0400_03FF;
const GBA_IO_SYSTEM_CONTROL_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_POSTFLG_OFFSET as u32;

pub(super) fn store_dma_destination<Memory>(
    audio_controller: &mut GbaAudioController,
    input_controller: &mut GbaInputController,
    ppu_controller: &mut GbaPpuController,
    serial_controller: &mut GbaSerialController,
    timer_controller: &mut GbaTimerController,
    arm7tdmi_irq_entry_delay_remaining_cycles: &mut Option<u32>,
    register_bank: &mut GbaIoRegisterBank,
    memory: &mut Memory,
    destination_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    transferred_value: u32,
    remaining_transfer_unit_count: u32,
) -> Result<(), DolrusError>
where
    Memory: GbaDetachedMemory + ?Sized,
{
    if !is_io_address(destination_address) {
        return memory.store_dma(destination_address, access_width, transferred_value, remaining_transfer_unit_count);
    }

    let aligned_destination_address = access_width.aligned_address(destination_address);
    if aligned_destination_address == GBA_IO_SYSTEM_CONTROL_ADDRESS {
        return Err(unsupported_system_control_io_error(aligned_destination_address));
    }
    if machine_owned_mmio_halfword_kind_for_register_offset(local_io_register_offset(aligned_destination_address)?)
        == Some(GbaMachineOwnedMmioHalfwordKind::Dma)
    {
        return Err(unsupported_dma_owned_io_error(aligned_destination_address));
    }

    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => Err(unsupported_byte_io_error(aligned_destination_address)),
        Arm7tdmiMemoryAccessWidth::Halfword => store_machine_mmio_halfword(
            audio_controller,
            input_controller,
            ppu_controller,
            serial_controller,
            timer_controller,
            arm7tdmi_irq_entry_delay_remaining_cycles,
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
            arm7tdmi_irq_entry_delay_remaining_cycles,
            register_bank,
            aligned_destination_address,
            transferred_value,
        ),
    }
}

fn is_io_address(address: u32) -> bool {
    (GBA_IO_START_ADDRESS..=GBA_IO_END_ADDRESS).contains(&address)
}

fn unsupported_system_control_io_error(destination_address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba machine DMA cannot write system control IO address 0x{destination_address:08X}; halt/stop side effects still require a dedicated machine-owned path"
    ))
}

fn unsupported_dma_owned_io_error(destination_address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba machine DMA cannot yet route DMA-owned IO address 0x{destination_address:08X}; controller-cached DMA register writes still need a dedicated two-phase service path"
    ))
}

fn unsupported_byte_io_error(destination_address: u32) -> DolrusError {
    DolrusError::new(format!(
        "gba machine DMA cannot write byte-wide IO address 0x{destination_address:08X}; the DMA controller only exposes halfword and word transfers"
    ))
}
