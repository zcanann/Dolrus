use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_gba_firmware::GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS;

use super::super::GbaMachine;

const GBA_SOUND_DRIVER_JUMP_LIST_ENTRY_COUNT: u32 = 36;

impl GbaMachine {
    pub(super) fn apply_sound_bias(
        &mut self,
        _bias_level: u32,
    ) -> Result<(), DolrusError> {
        Ok(())
    }

    pub(super) fn apply_stubbed_sound_driver_call(&mut self) -> Result<(), DolrusError> {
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
