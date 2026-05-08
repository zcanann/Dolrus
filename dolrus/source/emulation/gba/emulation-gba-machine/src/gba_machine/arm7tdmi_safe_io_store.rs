use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_dma::{GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::arm7tdmi_dma_store_target::{GbaMachineArm7tdmiDmaRegisterStoreTarget, dma_halfword_store_target, dma_word_store_target};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_REGISTER_IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
const GBA_IO_REGISTER_IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
const GBA_IO_REGISTER_IME_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IME_OFFSET as u32;
const GBA_IO_REGISTER_WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;

pub(super) const fn interrupt_control_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(
        store_address,
        GBA_IO_REGISTER_IE_ADDRESS | GBA_IO_REGISTER_IF_ADDRESS | GBA_IO_REGISTER_IME_ADDRESS
    )
}

pub(super) const fn waitcnt_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    store_address == GBA_IO_REGISTER_WAITCNT_ADDRESS
}

pub(super) fn ppu_halfword_store_can_execute_in_active_tail(store_address: u32) -> bool {
    matches!(machine_owned_mmio_halfword_kind(store_address), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
}

pub(super) fn ppu_word_store_can_execute_in_active_tail(store_address: u32) -> bool {
    let Some(upper_halfword_address) = store_address.checked_add(Arm7tdmiMemoryAccessWidth::Halfword.byte_count()) else {
        return false;
    };

    let lower_kind = machine_owned_mmio_halfword_kind(store_address);
    let upper_kind = machine_owned_mmio_halfword_kind(upper_halfword_address);
    matches!(
        (lower_kind, upper_kind),
        (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
            | (Some(GbaMachineOwnedMmioHalfwordKind::Ppu), None)
            | (None, Some(GbaMachineOwnedMmioHalfwordKind::Ppu))
    )
}

pub(super) fn safe_io_thumb_store_requires_runtime_flush_after_store(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => {
            waitcnt_halfword_store_can_execute_in_active_tail(store_address)
                || ppu_halfword_store_can_execute_in_active_tail(store_address)
                || dma_halfword_store_requires_runtime_flush_after_store(store_address, stored_value as u16)
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            ppu_word_store_can_execute_in_active_tail(store_address) || dma_word_store_requires_runtime_flush_after_store(store_address, stored_value)
        }
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

pub(super) fn safe_io_thumb_store_requires_post_instruction_dma_service(
    store_address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    stored_value: u32,
) -> bool {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Halfword => dma_halfword_store_requires_post_instruction_dma_service(store_address, stored_value as u16),
        Arm7tdmiMemoryAccessWidth::Word => dma_word_store_requires_post_instruction_dma_service(store_address, stored_value),
        Arm7tdmiMemoryAccessWidth::Byte => false,
    }
}

fn dma_halfword_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target != GbaMachineArm7tdmiDmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_post_instruction_dma_service(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target != GbaMachineArm7tdmiDmaRegisterStoreTarget::Control {
        return false;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() == GbaDmaTransferTiming::Immediate
}

fn dma_halfword_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u16,
) -> bool {
    let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
        return false;
    };
    if target == GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}

fn dma_word_store_requires_runtime_flush_after_store(
    store_address: u32,
    stored_value: u32,
) -> bool {
    let Some((channel_id, target)) = dma_word_store_target(store_address) else {
        return false;
    };
    if target == GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup {
        return true;
    }
    let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
    stored_control.enabled() && stored_control.timing() != GbaDmaTransferTiming::Immediate
}
