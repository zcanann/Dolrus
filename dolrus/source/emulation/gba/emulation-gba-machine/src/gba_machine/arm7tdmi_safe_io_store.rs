use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaControl, GbaDmaTransferTiming};
use emulation_gba_io::{GBA_IO_REGISTER_IE_OFFSET, GBA_IO_REGISTER_IF_OFFSET, GBA_IO_REGISTER_IME_OFFSET, GBA_IO_REGISTER_WAITCNT_OFFSET};

use super::GbaMachine;
use super::arm7tdmi_dma_store_target::{GbaMachineArm7tdmiDmaRegisterStoreTarget, dma_halfword_store_target, dma_word_store_target};
use super::mmio_ownership::{GbaMachineOwnedMmioHalfwordKind, machine_owned_mmio_halfword_kind};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;
const GBA_IO_REGISTER_IE_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IE_OFFSET as u32;
const GBA_IO_REGISTER_IF_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IF_OFFSET as u32;
const GBA_IO_REGISTER_IME_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_IME_OFFSET as u32;
const GBA_IO_REGISTER_WAITCNT_ADDRESS: u32 = GBA_IO_START_ADDRESS + GBA_IO_REGISTER_WAITCNT_OFFSET as u32;
const GBA_IO_INTERRUPT_MASK: u16 = 0x3FFF;
const GBA_IO_IME_MASK: u16 = 0x0001;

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

impl GbaMachine {
    pub(in crate::gba_machine) fn interrupt_control_halfword_store_leaves_no_serviceable_pending_irq(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let mut interrupt_enable = register_bank.interrupt_enable();
        let mut interrupt_request = register_bank.interrupt_request();
        let mut master_interrupt_enable = register_bank.master_interrupt_enable();

        match store_address {
            GBA_IO_REGISTER_IE_ADDRESS => interrupt_enable = stored_value & GBA_IO_INTERRUPT_MASK,
            GBA_IO_REGISTER_IF_ADDRESS => interrupt_request &= !(stored_value & GBA_IO_INTERRUPT_MASK),
            GBA_IO_REGISTER_IME_ADDRESS => master_interrupt_enable = stored_value & GBA_IO_IME_MASK,
            _ => return Ok(false),
        }

        Ok(master_interrupt_enable == 0 || (interrupt_enable & interrupt_request) == 0)
    }

    pub(in crate::gba_machine) fn safe_io_thumb_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let stored_halfword = stored_value as u16;
                if interrupt_control_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if ppu_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }
                if waitcnt_halfword_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_halfword_store_can_execute_in_active_tail(store_address, stored_halfword)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                if ppu_word_store_can_execute_in_active_tail(store_address) {
                    return Ok(true);
                }

                self.dma_word_store_can_execute_in_active_tail(store_address, stored_value)
            }
            Arm7tdmiMemoryAccessWidth::Byte => Ok(false),
        }
    }

    fn dma_halfword_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u16,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_halfword_store_target(store_address) else {
            return Ok(false);
        };
        match target {
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new(stored_value).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    fn dma_word_store_can_execute_in_active_tail(
        &self,
        store_address: u32,
        stored_value: u32,
    ) -> Result<bool, DolrusError> {
        if self.dma_controller.pending_channel().is_some() {
            return Ok(false);
        }
        let Some((channel_id, target)) = dma_word_store_target(store_address) else {
            return Ok(false);
        };

        match target {
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Control => {
                let stored_control = GbaDmaControl::new((stored_value >> 16) as u16).masked_for_channel(channel_id);
                Ok(!stored_control.enabled()
                    || stored_control.timing() == GbaDmaTransferTiming::Immediate
                    || self.dma_delayed_control_store_can_execute_in_active_tail(channel_id)?)
            }
            GbaMachineArm7tdmiDmaRegisterStoreTarget::Setup => self.dma_setup_store_can_execute_in_active_tail(channel_id),
        }
    }

    fn dma_setup_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        let control = self.dma_channel_control(channel_id)?;
        Ok(!control.enabled() || control.timing() != GbaDmaTransferTiming::Immediate)
    }

    fn dma_delayed_control_store_can_execute_in_active_tail(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        self.dma_channel_is_disabled(channel_id)
    }

    fn dma_channel_is_disabled(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        Ok(!self.dma_channel_control(channel_id)?.enabled())
    }

    fn dma_channel_control(
        &self,
        channel_id: GbaDmaChannelId,
    ) -> Result<GbaDmaControl, DolrusError> {
        let register_bank = self.memory_map.io_register_bank()?;
        let control_value = register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?;
        Ok(GbaDmaControl::new(control_value).masked_for_channel(channel_id))
    }
}
