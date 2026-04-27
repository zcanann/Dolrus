mod register_write_dispatch;

use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_interrupts::request_interrupt;
use emulation_gba_io::GbaIoRegisterBank;

use crate::{
    GBA_DMA_CHANNEL_COUNT, GbaDmaActivationOptions, GbaDmaAddressControl, GbaDmaChannelId, GbaDmaControl, GbaDmaPreparedTransfer, GbaDmaTransferStepOutcome,
    GbaDmaTransferTiming, GbaDmaTransferWidth,
};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GbaDmaController {
    active_channel_mask: u8,
    channels: [GbaDmaChannelState; GBA_DMA_CHANNEL_COUNT],
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaDmaChannelState {
    active_destination_address: u32,
    active_destination_address_control: GbaDmaAddressControl,
    active_remaining_transfer_unit_count: u32,
    active_source_address: u32,
    active_transfer_width: GbaDmaTransferWidth,
    destination_address: u32,
    source_address: u32,
    transfer_unit_count: u32,
}

impl GbaDmaChannelState {
    const fn new(default_transfer_unit_count: u32) -> Self {
        Self {
            active_destination_address: 0,
            active_destination_address_control: GbaDmaAddressControl::Increment,
            active_remaining_transfer_unit_count: 0,
            active_source_address: 0,
            active_transfer_width: GbaDmaTransferWidth::Halfword,
            destination_address: 0,
            source_address: 0,
            transfer_unit_count: default_transfer_unit_count,
        }
    }
}

impl Default for GbaDmaController {
    fn default() -> Self {
        Self {
            active_channel_mask: 0,
            channels: [
                GbaDmaChannelState::new(GbaDmaChannelId::Dma0.default_transfer_unit_count()),
                GbaDmaChannelState::new(GbaDmaChannelId::Dma1.default_transfer_unit_count()),
                GbaDmaChannelState::new(GbaDmaChannelId::Dma2.default_transfer_unit_count()),
                GbaDmaChannelState::new(GbaDmaChannelId::Dma3.default_transfer_unit_count()),
            ],
        }
    }
}

impl GbaDmaController {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn pending_channel(&self) -> Option<GbaDmaChannelId> {
        if self.active_channel_mask & GbaDmaChannelId::Dma0.bit_mask() != 0 {
            return Some(GbaDmaChannelId::Dma0);
        }

        if self.active_channel_mask & GbaDmaChannelId::Dma1.bit_mask() != 0 {
            return Some(GbaDmaChannelId::Dma1);
        }

        if self.active_channel_mask & GbaDmaChannelId::Dma2.bit_mask() != 0 {
            return Some(GbaDmaChannelId::Dma2);
        }

        if self.active_channel_mask & GbaDmaChannelId::Dma3.bit_mask() != 0 {
            return Some(GbaDmaChannelId::Dma3);
        }

        None
    }

    pub fn request_special(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
    ) -> Result<bool, DolrusError> {
        self.activate_channel_for_timing(register_bank, channel_id, GbaDmaTransferTiming::Special, GbaDmaActivationOptions::default())
    }

    pub fn request_special_with_transfer_unit_count(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        transfer_unit_count: u32,
    ) -> Result<bool, DolrusError> {
        self.request_special_with_options(
            register_bank,
            channel_id,
            GbaDmaActivationOptions::new().with_transfer_unit_count_override(transfer_unit_count),
        )
    }

    pub fn request_special_with_options(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        activation_options: GbaDmaActivationOptions,
    ) -> Result<bool, DolrusError> {
        self.activate_channel_for_timing(register_bank, channel_id, GbaDmaTransferTiming::Special, activation_options)
    }

    pub fn request_timing(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        timing: GbaDmaTransferTiming,
    ) -> Result<bool, DolrusError> {
        let mut activated_any_channel = false;

        for channel_id in GbaDmaChannelId::ALL {
            activated_any_channel |= self.activate_channel_for_timing(register_bank, channel_id, timing, GbaDmaActivationOptions::default())?;
        }

        Ok(activated_any_channel)
    }

    pub fn service_next_active_transfer<Memory>(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        memory: &mut Memory,
    ) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError>
    where
        Memory: Arm7tdmiMemory + ?Sized,
    {
        self.service_next_active_transfer_with_destination_store(
            register_bank,
            memory,
            |_, memory, destination_address, access_width, transferred_value, _remaining_transfer_unit_count| {
                memory.store(destination_address, access_width, transferred_value)
            },
        )
    }

    pub fn service_next_active_transfer_with_destination_store<Memory, DestinationStore>(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        memory: &mut Memory,
        mut destination_store: DestinationStore,
    ) -> Result<Option<GbaDmaTransferStepOutcome>, DolrusError>
    where
        Memory: Arm7tdmiMemory + ?Sized,
        DestinationStore: FnMut(&mut GbaIoRegisterBank, &mut Memory, u32, Arm7tdmiMemoryAccessWidth, u32, u32) -> Result<(), DolrusError>,
    {
        let prepared_transfer = match self.prepare_next_active_transfer(register_bank, memory)? {
            Some(prepared_transfer) => prepared_transfer,
            None => return Ok(None),
        };
        destination_store(
            register_bank,
            memory,
            prepared_transfer.destination_address(),
            prepared_transfer.transfer_width().access_width(),
            prepared_transfer.transferred_value(),
            prepared_transfer.remaining_transfer_unit_count(),
        )?;
        self.commit_prepared_transfer(register_bank, prepared_transfer)
            .map(Some)
    }

    pub fn prepare_next_active_transfer<Memory>(
        &self,
        register_bank: &GbaIoRegisterBank,
        memory: &mut Memory,
    ) -> Result<Option<GbaDmaPreparedTransfer>, DolrusError>
    where
        Memory: Arm7tdmiMemory + ?Sized,
    {
        let channel_id = match self.pending_channel() {
            Some(channel_id) => channel_id,
            None => return Ok(None),
        };
        let control = self.read_control(register_bank, channel_id)?;
        let channel_state = &self.channels[channel_id.index()];
        let source_address = channel_state.active_source_address;
        let destination_address = channel_state.active_destination_address;
        let destination_address_control = channel_state.active_destination_address_control;
        let transfer_width = channel_state.active_transfer_width;
        let transferred_value = memory.load(source_address, transfer_width.access_width())?;
        let remaining_transfer_unit_count = channel_state.active_remaining_transfer_unit_count;

        Ok(Some(GbaDmaPreparedTransfer::new(
            channel_id,
            control,
            source_address,
            destination_address,
            destination_address_control,
            transfer_width,
            transferred_value,
            remaining_transfer_unit_count,
        )))
    }

    pub fn commit_prepared_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        prepared_transfer: GbaDmaPreparedTransfer,
    ) -> Result<GbaDmaTransferStepOutcome, DolrusError> {
        self.validate_prepared_transfer(&prepared_transfer)?;
        let channel_id = prepared_transfer.channel_id();
        let remaining_transfer_unit_count = {
            let channel_state = &mut self.channels[channel_id.index()];
            let remaining_transfer_unit_count = channel_state.active_remaining_transfer_unit_count - 1;

            channel_state.active_source_address = advance_source_address(
                channel_id,
                prepared_transfer.source_address(),
                prepared_transfer.control(),
                prepared_transfer.transfer_width(),
            )?;
            channel_state.active_destination_address = advance_destination_address(
                channel_id,
                prepared_transfer.destination_address(),
                prepared_transfer.destination_address_control(),
                prepared_transfer.transfer_width(),
            )?;

            remaining_transfer_unit_count
        };

        self.set_active_transfer_unit_count(channel_id, remaining_transfer_unit_count);
        let completed_channel_transfer = remaining_transfer_unit_count == 0;

        if completed_channel_transfer {
            self.complete_channel_transfer(register_bank, channel_id, prepared_transfer.control(), prepared_transfer.transfer_width())?;
        }

        Ok(GbaDmaTransferStepOutcome::new(
            channel_id,
            prepared_transfer.source_address(),
            prepared_transfer.destination_address(),
            prepared_transfer.transferred_value(),
            prepared_transfer.control().timing(),
            prepared_transfer.transfer_width(),
            remaining_transfer_unit_count,
            completed_channel_transfer,
        ))
    }

    pub fn write_control(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        control_value: u16,
    ) -> Result<(), DolrusError> {
        let previous_control = self.read_control(register_bank, channel_id)?;

        write_register_halfword(register_bank, channel_id.control_register_offset(), control_value)?;

        let next_control = self.read_control(register_bank, channel_id)?;
        if previous_control.enabled() && !next_control.enabled() {
            self.set_active_transfer_unit_count(channel_id, 0);
            return Ok(());
        }

        if !previous_control.enabled() && next_control.enabled() {
            self.latch_channel_on_enable(channel_id, next_control);
            if next_control.timing() == GbaDmaTransferTiming::Immediate {
                let transfer_unit_count = self.channels[channel_id.index()].transfer_unit_count;
                self.set_active_transfer_unit_count(channel_id, transfer_unit_count);
            }
        }

        Ok(())
    }

    pub fn write_destination_address(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        destination_address: u32,
    ) -> Result<u32, DolrusError> {
        let masked_destination_address = destination_address & channel_id.destination_address_mask();
        let (lower_register_offset, upper_register_offset) = channel_id.destination_register_offsets();

        write_register_word(register_bank, lower_register_offset, upper_register_offset, masked_destination_address)?;

        let channel_enabled = self.read_control(register_bank, channel_id)?.enabled();
        let channel_state = &mut self.channels[channel_id.index()];
        channel_state.destination_address = masked_destination_address;
        if !channel_enabled {
            channel_state.active_destination_address = masked_destination_address;
        }

        Ok(masked_destination_address)
    }

    pub fn write_source_address(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        source_address: u32,
    ) -> Result<u32, DolrusError> {
        let masked_source_address = source_address & channel_id.source_address_mask();
        let (lower_register_offset, upper_register_offset) = channel_id.source_register_offsets();

        write_register_word(register_bank, lower_register_offset, upper_register_offset, masked_source_address)?;

        let channel_enabled = self.read_control(register_bank, channel_id)?.enabled();
        let channel_state = &mut self.channels[channel_id.index()];
        channel_state.source_address = masked_source_address;
        if !channel_enabled {
            channel_state.active_source_address = masked_source_address;
        }

        Ok(masked_source_address)
    }

    pub fn write_transfer_unit_count(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        transfer_unit_count: u16,
    ) -> Result<u32, DolrusError> {
        write_register_halfword(register_bank, channel_id.transfer_unit_count_register_offset(), transfer_unit_count)?;

        let effective_transfer_unit_count = if transfer_unit_count == 0 {
            channel_id.default_transfer_unit_count()
        } else {
            u32::from(transfer_unit_count)
        };
        self.channels[channel_id.index()].transfer_unit_count = effective_transfer_unit_count;
        Ok(effective_transfer_unit_count)
    }

    fn activate_channel_for_timing(
        &mut self,
        register_bank: &GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        timing: GbaDmaTransferTiming,
        activation_options: GbaDmaActivationOptions,
    ) -> Result<bool, DolrusError> {
        if !channel_id.supports_timing(timing) {
            return Ok(false);
        }

        let control = self.read_control(register_bank, channel_id)?;
        if !control.enabled() || control.timing() != timing || self.channels[channel_id.index()].active_remaining_transfer_unit_count != 0 {
            return Ok(false);
        }

        let transfer_unit_count = activation_options
            .transfer_unit_count_override()
            .unwrap_or(self.channels[channel_id.index()].transfer_unit_count);
        let channel_state = &mut self.channels[channel_id.index()];
        channel_state.active_destination_address_control = activation_options
            .destination_address_control_override()
            .unwrap_or(control.destination_address_control());
        channel_state.active_transfer_width = activation_options
            .transfer_width_override()
            .unwrap_or(control.transfer_width());
        self.set_active_transfer_unit_count(channel_id, transfer_unit_count);
        Ok(true)
    }

    fn complete_channel_transfer(
        &mut self,
        register_bank: &mut GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
        control: GbaDmaControl,
        transfer_width: GbaDmaTransferWidth,
    ) -> Result<(), DolrusError> {
        if control.destination_address_control() == GbaDmaAddressControl::IncrementReload {
            let base_destination_address = self.channels[channel_id.index()].destination_address;
            self.channels[channel_id.index()].active_destination_address = transfer_width.align_address(base_destination_address);
        }

        if control.irq_enabled() {
            request_interrupt(register_bank, channel_id.interrupt_kind());
        }

        if !control.repeat_enabled() || control.timing() == GbaDmaTransferTiming::Immediate {
            let disabled_control_value = control.with_enable_cleared().raw_value();
            write_register_halfword(register_bank, channel_id.control_register_offset(), disabled_control_value)?;
        }

        Ok(())
    }

    fn latch_channel_on_enable(
        &mut self,
        channel_id: GbaDmaChannelId,
        control: GbaDmaControl,
    ) {
        let channel_state = &mut self.channels[channel_id.index()];
        let transfer_width = control.transfer_width();
        channel_state.active_source_address = transfer_width.align_address(channel_state.source_address);
        channel_state.active_destination_address = transfer_width.align_address(channel_state.destination_address);
        channel_state.active_destination_address_control = control.destination_address_control();
        channel_state.active_transfer_width = transfer_width;
        self.set_active_transfer_unit_count(channel_id, 0);
    }

    fn set_active_transfer_unit_count(
        &mut self,
        channel_id: GbaDmaChannelId,
        transfer_unit_count: u32,
    ) {
        self.channels[channel_id.index()].active_remaining_transfer_unit_count = transfer_unit_count;

        if transfer_unit_count == 0 {
            self.active_channel_mask &= !channel_id.bit_mask();
            return;
        }

        self.active_channel_mask |= channel_id.bit_mask();
    }

    fn read_control(
        &self,
        register_bank: &GbaIoRegisterBank,
        channel_id: GbaDmaChannelId,
    ) -> Result<GbaDmaControl, DolrusError> {
        let control_value = register_bank.read_halfword(u32::from(channel_id.control_register_offset()))?;
        Ok(GbaDmaControl::new(control_value).masked_for_channel(channel_id))
    }

    fn validate_prepared_transfer(
        &self,
        prepared_transfer: &GbaDmaPreparedTransfer,
    ) -> Result<(), DolrusError> {
        let channel_state = &self.channels[prepared_transfer.channel_id().index()];
        if channel_state.active_source_address == prepared_transfer.source_address()
            && channel_state.active_destination_address == prepared_transfer.destination_address()
            && channel_state.active_destination_address_control == prepared_transfer.destination_address_control()
            && channel_state.active_remaining_transfer_unit_count == prepared_transfer.remaining_transfer_unit_count()
            && channel_state.active_transfer_width == prepared_transfer.transfer_width()
        {
            return Ok(());
        }

        Err(DolrusError::new(format!(
            "gba dma {:?} prepared transfer became stale before commit; active transfer state changed during destination handling",
            prepared_transfer.channel_id()
        )))
    }
}

fn advance_destination_address(
    channel_id: GbaDmaChannelId,
    current_address: u32,
    destination_address_control: GbaDmaAddressControl,
    transfer_width: GbaDmaTransferWidth,
) -> Result<u32, DolrusError> {
    advance_address(
        current_address,
        destination_address_control.destination_step_multiplier() * transfer_width.byte_count() as i32,
        channel_id,
        "destination",
    )
}

fn advance_source_address(
    channel_id: GbaDmaChannelId,
    current_address: u32,
    control: GbaDmaControl,
    transfer_width: GbaDmaTransferWidth,
) -> Result<u32, DolrusError> {
    advance_address(
        current_address,
        control.source_address_control().source_step_multiplier() * transfer_width.byte_count() as i32,
        channel_id,
        "source",
    )
}

fn advance_address(
    current_address: u32,
    delta: i32,
    channel_id: GbaDmaChannelId,
    address_role: &str,
) -> Result<u32, DolrusError> {
    if delta >= 0 {
        return current_address.checked_add(delta as u32).ok_or_else(|| {
            DolrusError::new(format!(
                "gba dma {:?} {address_role} address 0x{current_address:08X} overflowed by 0x{:08X}",
                channel_id, delta as u32
            ))
        });
    }

    current_address
        .checked_sub(delta.unsigned_abs())
        .ok_or_else(|| {
            DolrusError::new(format!(
                "gba dma {:?} {address_role} address 0x{current_address:08X} underflowed by 0x{:08X}",
                channel_id,
                delta.unsigned_abs()
            ))
        })
}

fn write_register_halfword(
    register_bank: &mut GbaIoRegisterBank,
    register_offset: u16,
    value: u16,
) -> Result<(), DolrusError> {
    register_bank.write_halfword(u32::from(register_offset), value)
}

fn write_register_word(
    register_bank: &mut GbaIoRegisterBank,
    lower_register_offset: u16,
    upper_register_offset: u16,
    value: u32,
) -> Result<(), DolrusError> {
    write_register_halfword(register_bank, lower_register_offset, value as u16)?;
    write_register_halfword(register_bank, upper_register_offset, (value >> 16) as u16)
}
