use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_audio::GbaAudioBiasControl;
use emulation_gba_firmware::GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS;
use emulation_gba_io::GBA_IO_REGISTER_SOUNDBIAS_OFFSET;

use super::super::GbaMachine;

const GBA_SOUND_DRIVER_JUMP_LIST_ENTRY_COUNT: u32 = 36;
const GBA_SOUNDBIAS_LEVEL_MASK: u16 = 0x03FF;
const GBA_SOUNDBIAS_ENABLED_LEVEL: u16 = 0x0200;

impl GbaMachine {
    pub(super) fn apply_sound_bias(
        &mut self,
        bias_level: u32,
    ) -> Result<(), DolrusError> {
        let current_bias_control = self.memory_map.with_io_register_bank(|register_bank| {
            Ok(GbaAudioBiasControl::new(
                register_bank.read_halfword(u32::from(GBA_IO_REGISTER_SOUNDBIAS_OFFSET))?,
            ))
        })?;
        let target_bias_level = if bias_level == 0 { 0 } else { GBA_SOUNDBIAS_ENABLED_LEVEL };
        let next_bias_control_value = (current_bias_control.raw_value() & !GBA_SOUNDBIAS_LEVEL_MASK) | target_bias_level;

        {
            let audio_controller = &mut self.audio_controller;
            self.memory_map
                .with_io_register_bank_mut(|register_bank| audio_controller.write_bias_control(register_bank, next_bias_control_value))?;
        }

        Ok(())
    }

    pub(super) fn apply_sound_driver_get_jump_list(
        &mut self,
        destination_address: u32,
    ) -> Result<(), DolrusError> {
        let mut current_destination_address = destination_address;
        for _entry_index in 0..GBA_SOUND_DRIVER_JUMP_LIST_ENTRY_COUNT {
            self.store_hle_value(
                current_destination_address,
                Arm7tdmiMemoryAccessWidth::Word,
                GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS,
            )?;
            current_destination_address = current_destination_address.wrapping_add(4);
        }

        self.arm7tdmi_register_file
            .write_register(0, current_destination_address)?;
        self.arm7tdmi_register_file.write_register(1, 0)?;
        self.arm7tdmi_register_file
            .write_register(3, GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS)?;
        Ok(())
    }
}
