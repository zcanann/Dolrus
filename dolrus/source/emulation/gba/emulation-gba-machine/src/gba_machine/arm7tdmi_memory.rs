use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_input::GbaInputController;
use emulation_gba_io::{
    GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_BLDCNT_OFFSET, GBA_IO_REGISTER_BLDY_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
    GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_FIFO_A_HI_OFFSET, GBA_IO_REGISTER_FIFO_A_LO_OFFSET, GBA_IO_REGISTER_FIFO_B_HI_OFFSET,
    GBA_IO_REGISTER_FIFO_B_LO_OFFSET, GBA_IO_REGISTER_JOY_RECV_HI_OFFSET, GBA_IO_REGISTER_JOY_RECV_LO_OFFSET, GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET,
    GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET, GBA_IO_REGISTER_JOYCNT_OFFSET, GBA_IO_REGISTER_JOYSTAT_OFFSET, GBA_IO_REGISTER_KEYCNT_OFFSET,
    GBA_IO_REGISTER_MOSAIC_OFFSET, GBA_IO_REGISTER_RCNT_OFFSET, GBA_IO_REGISTER_SIOCNT_OFFSET, GBA_IO_REGISTER_SIODATA8_OFFSET,
    GBA_IO_REGISTER_SIODATA32_HI_OFFSET, GBA_IO_REGISTER_SIODATA32_LO_OFFSET, GBA_IO_REGISTER_SOUNDBIAS_OFFSET, GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET,
    GBA_IO_REGISTER_SOUNDCNT_X_OFFSET, GBA_IO_REGISTER_TM0CNT_HI_OFFSET, GBA_IO_REGISTER_TM0CNT_LO_OFFSET, GBA_IO_REGISTER_TM1CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM1CNT_LO_OFFSET, GBA_IO_REGISTER_TM2CNT_HI_OFFSET, GBA_IO_REGISTER_TM2CNT_LO_OFFSET, GBA_IO_REGISTER_TM3CNT_HI_OFFSET,
    GBA_IO_REGISTER_TM3CNT_LO_OFFSET, GBA_IO_REGISTER_WININ_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET, GbaAffineBackgroundId, GbaBackgroundId, GbaWindowId,
};
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use super::{GbaMachine, dma_audio_binding::refresh_audio_dma_binding_for_channel};

const GBA_IO_START_ADDRESS: u32 = 0x0400_0000;

struct GbaMachineArm7tdmiMemoryView<'machine> {
    audio_controller: &'machine mut GbaAudioController,
    audio_dma_bindings: &'machine mut [Option<GbaDmaChannelId>; 2],
    dma_controller: &'machine mut GbaDmaController,
    input_controller: &'machine mut GbaInputController,
    memory_map: &'machine mut GbaMemoryMap,
    ppu_controller: &'machine mut GbaPpuController,
    serial_controller: &'machine mut GbaSerialController,
    timer_controller: &'machine mut GbaTimerController,
}

impl GbaMachine {
    pub fn with_arm7tdmi_memory<ResultValue>(
        &mut self,
        callback: impl FnOnce(&mut dyn Arm7tdmiMemory) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let mut memory_view = GbaMachineArm7tdmiMemoryView {
            audio_controller: &mut self.audio_controller,
            audio_dma_bindings: &mut self.audio_dma_bindings,
            dma_controller: &mut self.dma_controller,
            input_controller: &mut self.input_controller,
            memory_map: &mut self.memory_map,
            ppu_controller: &mut self.ppu_controller,
            serial_controller: &mut self.serial_controller,
            timer_controller: &mut self.timer_controller,
        };

        callback(&mut memory_view)
    }
}

impl Arm7tdmiMemory for GbaMachineArm7tdmiMemoryView<'_> {
    fn load(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
    ) -> Result<u32, DolrusError> {
        self.memory_map.load(address, access_width)
    }

    fn store(
        &mut self,
        address: u32,
        access_width: Arm7tdmiMemoryAccessWidth,
        value: u32,
    ) -> Result<(), DolrusError> {
        match access_width {
            Arm7tdmiMemoryAccessWidth::Byte => self.store_byte(address, value as u8),
            Arm7tdmiMemoryAccessWidth::Halfword => {
                let aligned_address = access_width.aligned_address(address);
                self.store_halfword(aligned_address, value as u16)
            }
            Arm7tdmiMemoryAccessWidth::Word => {
                let aligned_address = access_width.aligned_address(address);
                if matches!(
                    local_io_register_offset(aligned_address),
                    Ok(register_offset) if audio_mmio_word_register_offset(register_offset)
                ) {
                    return self.route_audio_mmio_word_store(aligned_address, value);
                }
                let [byte_0, byte_1, byte_2, byte_3] = value.to_le_bytes();
                self.store_halfword(aligned_address, u16::from_le_bytes([byte_0, byte_1]))?;
                self.store_halfword(next_halfword_address(aligned_address)?, u16::from_le_bytes([byte_2, byte_3]))
            }
        }
    }
}

impl GbaMachineArm7tdmiMemoryView<'_> {
    fn store_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let aligned_halfword_address = address & !1;
        if machine_owned_mmio_halfword_kind(aligned_halfword_address).is_none() {
            return self
                .memory_map
                .store(address, Arm7tdmiMemoryAccessWidth::Byte, u32::from(value));
        }

        let current_halfword = self.read_io_halfword(aligned_halfword_address)?;
        let next_halfword = if address & 0x1 == 0 {
            (current_halfword & 0xFF00) | u16::from(value)
        } else {
            (current_halfword & 0x00FF) | (u16::from(value) << 8)
        };
        self.route_machine_owned_mmio_halfword_store(aligned_halfword_address, next_halfword)
    }

    fn store_halfword(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        if machine_owned_mmio_halfword_kind(aligned_address).is_some() {
            return self.route_machine_owned_mmio_halfword_store(aligned_address, value);
        }

        self.memory_map
            .store(aligned_address, Arm7tdmiMemoryAccessWidth::Halfword, u32::from(value))
    }

    fn route_machine_owned_mmio_halfword_store(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map
            .with_io_register_bank_mut(|register_bank| match machine_owned_mmio_halfword_kind_for_register_offset(register_offset) {
                Some(MachineOwnedMmioHalfwordKind::Dma) => {
                    self.dma_controller
                        .write_mmio_halfword(register_bank, register_offset, value)?;
                    let dma_channel_id = dma_channel_id_for_register_offset(register_offset).ok_or_else(|| {
                        DolrusError::new(format!(
                            "GBA machine ARM7TDMI DMA MMIO register offset 0x{register_offset:04X} does not map to a DMA channel"
                        ))
                    })?;
                    refresh_audio_dma_binding_for_channel(register_bank, self.audio_dma_bindings, dma_channel_id)
                }
                Some(MachineOwnedMmioHalfwordKind::Audio) => self
                    .audio_controller
                    .write_mmio_halfword(register_bank, register_offset, value),
                Some(MachineOwnedMmioHalfwordKind::Input) => self
                    .input_controller
                    .write_mmio_halfword(register_bank, register_offset, value)
                    .map(|_| ()),
                Some(MachineOwnedMmioHalfwordKind::Ppu) => self
                    .ppu_controller
                    .write_mmio_halfword(register_bank, register_offset, value)
                    .map(|_| ()),
                Some(MachineOwnedMmioHalfwordKind::Serial) => self
                    .serial_controller
                    .write_mmio_halfword(register_bank, register_offset, value)
                    .map(|_| ()),
                Some(MachineOwnedMmioHalfwordKind::Timer) => self
                    .timer_controller
                    .write_mmio_halfword(register_bank, register_offset, value),
                None => Err(DolrusError::new(format!(
                    "GBA machine ARM7TDMI MMIO address 0x{aligned_address:08X} is not routed through a controller-owned halfword dispatch"
                ))),
            })
    }

    fn route_audio_mmio_word_store(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<(), DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            if !audio_mmio_word_register_offset(register_offset) {
                return Err(DolrusError::new(format!(
                    "GBA machine ARM7TDMI MMIO word address 0x{aligned_address:08X} is not routed through the audio controller"
                )));
            }

            self.audio_controller
                .write_mmio_word(register_bank, register_offset, value)
        })
    }

    fn read_io_halfword(
        &self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError> {
        let register_offset = local_io_register_offset(aligned_address)?;
        self.memory_map
            .with_io_register_bank(|register_bank| register_bank.read_halfword(u32::from(register_offset)))
    }
}

fn local_io_register_offset(address: u32) -> Result<u16, DolrusError> {
    address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())
        .ok_or_else(|| DolrusError::new(format!("GBA IO address 0x{address:08X} is outside the 16-bit register window")))
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum MachineOwnedMmioHalfwordKind {
    Audio,
    Dma,
    Input,
    Ppu,
    Serial,
    Timer,
}

fn machine_owned_mmio_halfword_kind(address: u32) -> Option<MachineOwnedMmioHalfwordKind> {
    let register_offset = address
        .checked_sub(GBA_IO_START_ADDRESS)
        .and_then(|local_address| u16::try_from(local_address).ok())?;

    machine_owned_mmio_halfword_kind_for_register_offset(register_offset)
}

fn machine_owned_mmio_halfword_kind_for_register_offset(register_offset: u16) -> Option<MachineOwnedMmioHalfwordKind> {
    if is_audio_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Audio)
    } else if is_dma_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Dma)
    } else if is_input_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Input)
    } else if is_ppu_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Ppu)
    } else if is_serial_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Serial)
    } else if is_timer_mmio_register_offset(register_offset) {
        Some(MachineOwnedMmioHalfwordKind::Timer)
    } else {
        None
    }
}

fn audio_mmio_word_register_offset(register_offset: u16) -> bool {
    matches!(register_offset, GBA_IO_REGISTER_FIFO_A_LO_OFFSET | GBA_IO_REGISTER_FIFO_B_LO_OFFSET)
}

fn dma_channel_id_for_register_offset(register_offset: u16) -> Option<GbaDmaChannelId> {
    GbaDmaChannelId::ALL.iter().copied().find(|channel_id| {
        let (source_lower_register_offset, source_upper_register_offset) = channel_id.source_register_offsets();
        let (destination_lower_register_offset, destination_upper_register_offset) = channel_id.destination_register_offsets();

        matches!(
            register_offset,
            offset
                if offset == source_lower_register_offset
                    || offset == source_upper_register_offset
                    || offset == destination_lower_register_offset
                    || offset == destination_upper_register_offset
                    || offset == channel_id.transfer_unit_count_register_offset()
                    || offset == channel_id.control_register_offset()
        )
    })
}

fn is_dma_mmio_register_offset(register_offset: u16) -> bool {
    dma_channel_id_for_register_offset(register_offset).is_some()
}

fn is_audio_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_SOUNDCNT_HI_OFFSET
            | GBA_IO_REGISTER_SOUNDCNT_X_OFFSET
            | GBA_IO_REGISTER_SOUNDBIAS_OFFSET
            | GBA_IO_REGISTER_FIFO_A_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_A_HI_OFFSET
            | GBA_IO_REGISTER_FIFO_B_LO_OFFSET
            | GBA_IO_REGISTER_FIFO_B_HI_OFFSET
    )
}

fn is_input_mmio_register_offset(register_offset: u16) -> bool {
    register_offset == GBA_IO_REGISTER_KEYCNT_OFFSET
}

fn is_ppu_mmio_register_offset(register_offset: u16) -> bool {
    matches!(register_offset, GBA_IO_REGISTER_DISPCNT_OFFSET | GBA_IO_REGISTER_DISPSTAT_OFFSET)
        || GbaBackgroundId::from_control_register_offset(register_offset).is_some()
        || GbaBackgroundId::from_offset_register_offset(register_offset).is_some()
        || GbaAffineBackgroundId::from_parameter_register_offset(register_offset).is_some()
        || GbaAffineBackgroundId::from_reference_register_offset(register_offset).is_some()
        || GbaWindowId::from_bounds_register_offset(register_offset).is_some()
        || matches!(
            register_offset,
            GBA_IO_REGISTER_WININ_OFFSET
                | GBA_IO_REGISTER_WINOUT_OFFSET
                | GBA_IO_REGISTER_MOSAIC_OFFSET
                | GBA_IO_REGISTER_BLDCNT_OFFSET
                | GBA_IO_REGISTER_BLDALPHA_OFFSET
                | GBA_IO_REGISTER_BLDY_OFFSET
        )
}

#[cfg(test)]
mod tests {
    use emulation_gba_io::{
        GBA_IO_REGISTER_BG0CNT_OFFSET, GBA_IO_REGISTER_BG0HOFS_OFFSET, GBA_IO_REGISTER_BG2PB_OFFSET, GBA_IO_REGISTER_BG3CNT_OFFSET,
        GBA_IO_REGISTER_BG3VOFS_OFFSET, GBA_IO_REGISTER_BG3X_HI_OFFSET, GBA_IO_REGISTER_BLDALPHA_OFFSET, GBA_IO_REGISTER_DISPCNT_OFFSET,
        GBA_IO_REGISTER_DISPSTAT_OFFSET, GBA_IO_REGISTER_WIN1H_OFFSET, GBA_IO_REGISTER_WINOUT_OFFSET,
    };

    use super::is_ppu_mmio_register_offset;

    #[test]
    fn recognizes_all_ppu_owned_display_register_offsets() {
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_DISPCNT_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_DISPSTAT_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG0CNT_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG3CNT_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG0HOFS_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG3VOFS_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG2PB_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BG3X_HI_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_WIN1H_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_WINOUT_OFFSET));
        assert!(is_ppu_mmio_register_offset(GBA_IO_REGISTER_BLDALPHA_OFFSET));
    }
}

fn is_serial_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_RCNT_OFFSET
            | GBA_IO_REGISTER_SIOCNT_OFFSET
            | GBA_IO_REGISTER_SIODATA8_OFFSET
            | GBA_IO_REGISTER_SIODATA32_LO_OFFSET
            | GBA_IO_REGISTER_SIODATA32_HI_OFFSET
            | GBA_IO_REGISTER_JOYCNT_OFFSET
            | GBA_IO_REGISTER_JOYSTAT_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_LO_OFFSET
            | GBA_IO_REGISTER_JOY_RECV_HI_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_LO_OFFSET
            | GBA_IO_REGISTER_JOY_TRANS_HI_OFFSET
    )
}

fn is_timer_mmio_register_offset(register_offset: u16) -> bool {
    matches!(
        register_offset,
        GBA_IO_REGISTER_TM0CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM0CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM1CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM1CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM2CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM2CNT_HI_OFFSET
            | GBA_IO_REGISTER_TM3CNT_LO_OFFSET
            | GBA_IO_REGISTER_TM3CNT_HI_OFFSET
    )
}

fn next_halfword_address(aligned_address: u32) -> Result<u32, DolrusError> {
    aligned_address.checked_add(2).ok_or_else(|| {
        DolrusError::new(format!(
            "GBA halfword address 0x{aligned_address:08X} overflowed when advancing to the next halfword"
        ))
    })
}
