use common_errors::DolrusError;
use emulation_gba_cartridge::{GbaCartridgeHeader, GbaCartridgeRomLoadPlan, GbaCartridgeSaveType};
use emulation_gba_interrupts::GbaInterruptKind;
use emulation_gba_io::GBA_IO_REGISTER_IF_OFFSET;

use super::{
    GbaMachine, GbaMachineArm7tdmiStaticPreparedImageIdentity,
    arm7tdmi_irq_delivery::{request_game_pak_interrupt_from_register_bank, synchronize_arm7tdmi_irq_entry_delay_from_register_bank},
};

impl GbaMachine {
    pub fn load_cartridge_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_rom_bytes(rom_bytes)?;
        self.refresh_static_arm7tdmi_prepared_image_identity();
        self.reserve_arm7tdmi_rom_execution_capacity()?;
        self.clear_machine_owned_game_pak_runtime_state()?;
        Ok(())
    }

    pub fn load_cartridge_rom_plan(
        &mut self,
        rom_load_plan: &GbaCartridgeRomLoadPlan,
    ) -> Result<(), DolrusError> {
        self.load_cartridge_rom_plan_with_static_prepared_image_identity(
            rom_load_plan,
            GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes(rom_load_plan.visible_rom_bytes()),
        )
    }

    pub fn load_cartridge_rom_plan_with_static_prepared_image_identity(
        &mut self,
        rom_load_plan: &GbaCartridgeRomLoadPlan,
        static_prepared_image_identity: GbaMachineArm7tdmiStaticPreparedImageIdentity,
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_rom_plan(rom_load_plan)?;
        self.arm7tdmi_static_prepared_image_identity = Some(static_prepared_image_identity);
        self.reserve_arm7tdmi_rom_execution_capacity()?;
        self.clear_machine_owned_game_pak_runtime_state()?;
        Ok(())
    }

    #[cfg(test)]
    pub(crate) fn replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map
            .replace_cartridge_rom_bytes_preserving_hardware_state_for_testing(rom_bytes)?;
        self.refresh_static_arm7tdmi_prepared_image_identity();
        self.reserve_arm7tdmi_rom_execution_capacity()?;
        self.clear_machine_owned_game_pak_runtime_state()?;
        Ok(())
    }

    pub fn load_cartridge_save_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_save_bytes(save_bytes)?;
        self.clear_machine_owned_game_pak_runtime_state()
    }

    pub fn provision_cartridge_save_type(
        &mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_save_type(provisioned_save_type)?;
        self.clear_machine_owned_game_pak_runtime_state()
    }

    pub fn provision_cartridge_rtc_backed_gpio(
        &mut self,
        rtc_backed_gpio_enabled: bool,
    ) -> Result<(), DolrusError> {
        let rtc_backed_gpio_was_enabled = self.memory_map.cartridge_provisioned_rtc_gpio()?;
        self.memory_map
            .provision_cartridge_rtc_backed_gpio(rtc_backed_gpio_enabled)?;
        if rtc_backed_gpio_was_enabled != rtc_backed_gpio_enabled {
            self.clear_machine_owned_game_pak_fetch_state();
        }

        Ok(())
    }

    pub fn provision_cartridge_light_sensor(
        &mut self,
        light_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let light_sensor_was_enabled = self.memory_map.cartridge_provisioned_light_sensor()?;
        self.memory_map
            .provision_cartridge_light_sensor(light_sensor_enabled)?;
        if light_sensor_was_enabled != light_sensor_enabled {
            self.clear_machine_owned_game_pak_fetch_state();
        }

        Ok(())
    }

    pub fn provision_cartridge_gyro_sensor(
        &mut self,
        gyro_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let gyro_sensor_was_enabled = self.memory_map.cartridge_provisioned_gyro_sensor()?;
        self.memory_map
            .provision_cartridge_gyro_sensor(gyro_sensor_enabled)?;
        if gyro_sensor_was_enabled != gyro_sensor_enabled {
            self.clear_machine_owned_game_pak_fetch_state();
        }

        Ok(())
    }

    pub fn provision_cartridge_rumble(
        &mut self,
        rumble_enabled: bool,
    ) -> Result<(), DolrusError> {
        let rumble_was_enabled = self.memory_map.cartridge_provisioned_rumble()?;
        self.memory_map.provision_cartridge_rumble(rumble_enabled)?;
        if rumble_was_enabled != rumble_enabled {
            self.clear_machine_owned_game_pak_fetch_state();
        }

        Ok(())
    }

    pub fn provision_cartridge_e_reader(
        &mut self,
        e_reader_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map.provision_cartridge_e_reader(e_reader_enabled)?;
        self.clear_machine_owned_game_pak_runtime_state()
    }

    pub fn provision_cartridge_tilt_sensor(
        &mut self,
        tilt_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        let tilt_sensor_was_enabled = self.memory_map.cartridge_provisioned_tilt_sensor()?;
        self.memory_map
            .provision_cartridge_tilt_sensor(tilt_sensor_enabled)?;
        if tilt_sensor_was_enabled != tilt_sensor_enabled {
            self.clear_machine_owned_game_pak_fetch_state();
        }

        Ok(())
    }

    pub fn set_cartridge_light_sensor_luminance_level(
        &mut self,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .set_cartridge_light_sensor_luminance_level(luminance_level)?;
        self.clear_machine_owned_game_pak_fetch_state();
        Ok(())
    }

    pub fn set_cartridge_gyro_sensor_sample(
        &mut self,
        sample: u16,
    ) -> Result<(), DolrusError> {
        self.memory_map.set_cartridge_gyro_sensor_sample(sample)?;
        self.clear_machine_owned_game_pak_fetch_state();
        Ok(())
    }

    pub fn set_cartridge_tilt_sensor_sample_levels(
        &mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .set_cartridge_tilt_sensor_sample_levels(x_sample, y_sample)?;
        self.clear_machine_owned_game_pak_fetch_state();
        Ok(())
    }

    pub fn queue_cartridge_e_reader_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map
            .queue_cartridge_e_reader_scan_card_bytes(scan_card_bytes)?;
        self.clear_machine_owned_game_pak_interrupt_state()?;
        Ok(())
    }

    pub fn set_cartridge_e_reader_scan_enabled(
        &mut self,
        scan_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.clear_machine_owned_game_pak_fetch_state();
        let game_pak_interrupt_request = self
            .memory_map
            .set_cartridge_e_reader_scan_enabled(scan_enabled)?;
        if game_pak_interrupt_request.requested() {
            return self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(game_pak_interrupt_request.additional_irq_entry_delay_cycles());
        }
        if !scan_enabled {
            self.clear_machine_owned_game_pak_interrupt_state()?;
        }

        Ok(())
    }

    pub fn set_cartridge_e_reader_scan_height(
        &mut self,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.clear_machine_owned_game_pak_fetch_state();
        self.memory_map
            .set_cartridge_e_reader_scan_height(configured_scan_height)?;
        self.clear_machine_owned_game_pak_interrupt_state()?;
        Ok(())
    }

    pub fn advance_cartridge_e_reader_scanline(&mut self) -> Result<(), DolrusError> {
        self.clear_machine_owned_game_pak_fetch_state();
        let game_pak_interrupt_request = self.memory_map.advance_cartridge_e_reader_scanline()?;
        if game_pak_interrupt_request.requested() {
            return self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(game_pak_interrupt_request.additional_irq_entry_delay_cycles());
        }

        Ok(())
    }

    pub fn reset_cartridge_e_reader(&mut self) -> Result<(), DolrusError> {
        self.memory_map.reset_cartridge_e_reader()?;
        self.clear_machine_owned_game_pak_runtime_state()?;
        Ok(())
    }

    pub fn cartridge_header(&self) -> Result<Option<GbaCartridgeHeader>, DolrusError> {
        self.memory_map.cartridge_header()
    }

    pub fn cartridge_detected_save_type(&self) -> Result<Option<GbaCartridgeSaveType>, DolrusError> {
        self.memory_map.cartridge_detected_save_type()
    }

    pub fn cartridge_detected_rtc_gpio(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_detected_rtc_gpio()
    }

    pub fn cartridge_pristine_rom_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        self.memory_map.cartridge_pristine_rom_byte_count()
    }

    pub fn cartridge_visible_rom_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        self.memory_map.cartridge_visible_rom_byte_count()
    }

    pub fn cartridge_loaded_save_byte_count(&self) -> Result<Option<usize>, DolrusError> {
        self.memory_map.cartridge_loaded_save_byte_count()
    }

    pub fn cartridge_save_bytes(&self) -> Result<Option<Vec<u8>>, DolrusError> {
        self.memory_map.cartridge_save_bytes()
    }

    pub fn cartridge_provisioned_save_type(&self) -> Result<Option<GbaCartridgeSaveType>, DolrusError> {
        self.memory_map.cartridge_provisioned_save_type()
    }

    #[cfg(test)]
    pub(crate) fn request_game_pak_interrupt(&mut self) -> Result<(), DolrusError> {
        self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(0)
    }

    pub(crate) fn request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(
        &mut self,
        additional_irq_entry_delay_cycles: u32,
    ) -> Result<(), DolrusError> {
        let irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            request_game_pak_interrupt_from_register_bank(
                register_bank,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
                additional_irq_entry_delay_cycles,
            );
            Ok(())
        })?;
        self.invalidate_runtime_irq_deadline();

        Ok(())
    }

    fn clear_machine_owned_game_pak_runtime_state(&mut self) -> Result<(), DolrusError> {
        self.clear_machine_owned_game_pak_fetch_state();
        self.clear_machine_owned_game_pak_interrupt_state()
    }

    fn reserve_arm7tdmi_rom_execution_capacity(&mut self) -> Result<(), DolrusError> {
        let visible_rom_byte_count = self.memory_map.cartridge_visible_rom_byte_count()?.unwrap_or(0);
        let visible_rom_byte_count = visible_rom_byte_count.min(u32::MAX as usize) as u32;
        self.arm7tdmi_decode_cache
            .reserve_rom_lane_slot_capacity(visible_rom_byte_count);
        self.arm7tdmi_block_store
            .reserve_rom_capacity(visible_rom_byte_count);
        Ok(())
    }

    fn refresh_static_arm7tdmi_prepared_image_identity(&mut self) {
        self.arm7tdmi_static_prepared_image_identity = self
            .memory_map
            .cartridge_visible_rom_bytes()
            .ok()
            .flatten()
            .map(GbaMachineArm7tdmiStaticPreparedImageIdentity::from_visible_rom_bytes);
    }

    pub(super) fn clear_machine_owned_game_pak_fetch_state(&mut self) {
        self.reset_arm7tdmi_rom_decode_cache();
        self.reset_arm7tdmi_rom_block_store();
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
    }

    pub(super) fn clear_machine_owned_game_pak_runtime_fetch_state_preserving_static_imports(&mut self) {
        self.reset_arm7tdmi_rom_decode_runtime_state_preserving_shared_cache();
        self.reset_arm7tdmi_rom_block_runtime_state_preserving_static_imports();
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
    }

    #[cfg(test)]
    pub(crate) fn force_cartridge_eeprom_settle_remaining_cycles_for_testing(
        &mut self,
        settle_remaining_cycles: u32,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .force_cartridge_eeprom_settle_remaining_cycles_for_testing(settle_remaining_cycles)
    }

    fn clear_machine_owned_game_pak_interrupt_state(&mut self) -> Result<(), DolrusError> {
        const GBA_GAME_PAK_INTERRUPT_MASK: u16 = GbaInterruptKind::GamePak.bit_mask();

        let irq_entry_delay_remaining_cycles = &mut self.arm7tdmi_irq_entry_delay_remaining_cycles;
        let active_game_pak_irq_entry_delay_cycles = &mut self.active_game_pak_irq_entry_delay_cycles;
        let pending_game_pak_irq_entry_delay_cycles = &mut self.pending_game_pak_irq_entry_delay_cycles;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.write_halfword(u32::from(GBA_IO_REGISTER_IF_OFFSET), GBA_GAME_PAK_INTERRUPT_MASK)?;
            synchronize_arm7tdmi_irq_entry_delay_from_register_bank(
                register_bank,
                irq_entry_delay_remaining_cycles,
                active_game_pak_irq_entry_delay_cycles,
                pending_game_pak_irq_entry_delay_cycles,
            );
            Ok(())
        })?;

        Ok(())
    }
}
