mod arm7tdmi_execution;
mod arm7tdmi_execution_diagnostics;
mod arm7tdmi_irq_delivery;
mod arm7tdmi_low_power_state;
mod arm7tdmi_memory;
mod arm7tdmi_sequential_fetch_queue;
mod arm7tdmi_timing;
mod audio_dma_request;
pub(crate) mod audio_mmio_replay;
mod boot;
mod dma_audio_binding;
mod dma_destination_store;
mod dma_service;
mod game_pak;
mod hle_software_interrupt;
mod keypad;
mod mmio_addressing;
mod mmio_ownership;
mod mmio_store;
mod no_bios_interrupt_wait;
mod scanline_output;
mod serial;
mod step;
mod system_control;
mod visible_frame;

#[cfg(test)]
mod arm7tdmi_boot_tests;
#[cfg(test)]
mod arm7tdmi_execution_tests;
#[cfg(test)]
mod arm7tdmi_memory_tests;
#[cfg(test)]
mod machine_integration_tests;

use common_errors::DolrusError;
use common_types::FrameIndex;
use emulation_arm_core::{ArmExecutionMode, ArmRegisterFile};
use emulation_gba_audio::GbaAudioController;
use emulation_gba_cartridge::{GbaCartridgeEReaderScanStatus, GbaCartridgeHeader, GbaCartridgeSaveType};
use emulation_gba_dma::{GbaDmaChannelId, GbaDmaController};
use emulation_gba_firmware::GbaFirmwareImageKind;
use emulation_gba_input::GbaInputController;
use emulation_gba_memory::GbaMemoryMap;
use emulation_gba_ppu::GbaPpuController;
use emulation_gba_serial::GbaSerialController;
use emulation_gba_timers::GbaTimerController;

use self::arm7tdmi_execution_diagnostics::{
    GbaMachineArm7tdmiRecentControlTransferHistory, GbaMachineArm7tdmiRecentDataLoadHistory, GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory,
    GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory, GbaMachineArm7tdmiRecentProgramStatusRegisterHistory, GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
};
use self::arm7tdmi_low_power_state::GbaMachineArm7tdmiLowPowerState;
use self::arm7tdmi_sequential_fetch_queue::GbaMachineArm7tdmiSequentialFetchQueue;
use self::arm7tdmi_timing::GbaMachineArm7tdmiGamePakPrefetchState;
use self::audio_mmio_replay::GbaMachinePendingInstructionAudioMmioReplay;
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;
use crate::{GbaMachineCompletedFrame, GbaMachineVisibleFrame};

#[derive(Debug)]
pub struct GbaMachine {
    audio_controller: GbaAudioController,
    audio_dma_bindings: [Option<GbaDmaChannelId>; 2],
    arm7tdmi_audio_mmio_replay_overrun: Option<GbaMachinePendingInstructionAudioMmioReplay>,
    arm7tdmi_cycle_overrun: u32,
    arm7tdmi_execution_enabled: bool,
    arm7tdmi_irq_entry_delay_remaining_cycles: Option<u32>,
    arm7tdmi_low_power_state: Option<GbaMachineArm7tdmiLowPowerState>,
    arm7tdmi_sequential_fetch_queue: GbaMachineArm7tdmiSequentialFetchQueue,
    arm7tdmi_recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory,
    arm7tdmi_recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory,
    arm7tdmi_recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory,
    arm7tdmi_recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory,
    arm7tdmi_recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory,
    arm7tdmi_recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory,
    arm7tdmi_tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory,
    arm7tdmi_active_hle_software_interrupt: Option<(ArmExecutionMode, u32, GbaMachineHleSoftwareInterrupt)>,
    active_game_pak_irq_entry_delay_cycles: Option<u32>,
    pending_game_pak_irq_entry_delay_cycles: Option<u32>,
    arm7tdmi_game_pak_prefetch_state: Option<GbaMachineArm7tdmiGamePakPrefetchState>,
    arm7tdmi_next_instruction_fetch_is_sequential: bool,
    arm7tdmi_register_file: ArmRegisterFile,
    dma_controller: GbaDmaController,
    input_controller: GbaInputController,
    memory_map: GbaMemoryMap,
    staged_multiboot_payload_byte_count: usize,
    ppu_controller: GbaPpuController,
    serial_controller: GbaSerialController,
    timer_controller: GbaTimerController,
    completed_frame: Option<GbaMachineCompletedFrame>,
    next_completed_frame_index: FrameIndex,
    visible_frame: GbaMachineVisibleFrame,
}

impl GbaMachine {
    pub fn new() -> Result<Self, DolrusError> {
        Ok(Self {
            audio_controller: GbaAudioController::new(),
            audio_dma_bindings: [None, None],
            arm7tdmi_audio_mmio_replay_overrun: None,
            arm7tdmi_cycle_overrun: 0,
            arm7tdmi_execution_enabled: false,
            arm7tdmi_irq_entry_delay_remaining_cycles: None,
            arm7tdmi_low_power_state: None,
            arm7tdmi_sequential_fetch_queue: GbaMachineArm7tdmiSequentialFetchQueue::new(),
            arm7tdmi_recent_control_transfer_history: GbaMachineArm7tdmiRecentControlTransferHistory::new(),
            arm7tdmi_recent_data_load_history: GbaMachineArm7tdmiRecentDataLoadHistory::new(),
            arm7tdmi_recent_general_register_write_history: GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory::new(),
            arm7tdmi_recent_hle_software_interrupt_history: GbaMachineArm7tdmiRecentHleSoftwareInterruptHistory::new(),
            arm7tdmi_recent_program_status_register_history: GbaMachineArm7tdmiRecentProgramStatusRegisterHistory::new(),
            arm7tdmi_recent_work_ram_write_history: GbaMachineArm7tdmiRecentWorkRamWriteHistory::new(),
            arm7tdmi_tracked_work_ram_write_history: GbaMachineArm7tdmiTrackedWorkRamWriteHistory::new(),
            arm7tdmi_active_hle_software_interrupt: None,
            active_game_pak_irq_entry_delay_cycles: None,
            pending_game_pak_irq_entry_delay_cycles: None,
            arm7tdmi_game_pak_prefetch_state: None,
            arm7tdmi_next_instruction_fetch_is_sequential: false,
            arm7tdmi_register_file: ArmRegisterFile::default(),
            dma_controller: GbaDmaController::new(),
            input_controller: GbaInputController::new(),
            memory_map: GbaMemoryMap::new()?,
            staged_multiboot_payload_byte_count: 0,
            ppu_controller: GbaPpuController::new(),
            serial_controller: GbaSerialController::new(),
            timer_controller: GbaTimerController::new(),
            completed_frame: None,
            next_completed_frame_index: FrameIndex(0),
            visible_frame: GbaMachineVisibleFrame::new(),
        })
    }

    pub fn load_bios_bytes(
        &mut self,
        bios_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_bios_bytes(bios_bytes)
    }

    pub fn load_cartridge_rom_bytes(
        &mut self,
        rom_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_rom_bytes(rom_bytes)
    }

    pub fn load_cartridge_save_bytes(
        &mut self,
        save_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map.load_cartridge_save_bytes(save_bytes)
    }

    pub fn provision_cartridge_save_type(
        &mut self,
        provisioned_save_type: Option<GbaCartridgeSaveType>,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_save_type(provisioned_save_type)
    }

    pub fn provision_cartridge_rtc_backed_gpio(
        &mut self,
        rtc_backed_gpio_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_rtc_backed_gpio(rtc_backed_gpio_enabled)
    }

    pub fn provision_cartridge_light_sensor(
        &mut self,
        light_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_light_sensor(light_sensor_enabled)
    }

    pub fn provision_cartridge_gyro_sensor(
        &mut self,
        gyro_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_gyro_sensor(gyro_sensor_enabled)
    }

    pub fn provision_cartridge_rumble(
        &mut self,
        rumble_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map.provision_cartridge_rumble(rumble_enabled)
    }

    pub fn provision_cartridge_e_reader(
        &mut self,
        e_reader_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map.provision_cartridge_e_reader(e_reader_enabled)
    }

    pub fn provision_cartridge_tilt_sensor(
        &mut self,
        tilt_sensor_enabled: bool,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .provision_cartridge_tilt_sensor(tilt_sensor_enabled)
    }

    pub fn set_cartridge_light_sensor_luminance_level(
        &mut self,
        luminance_level: u8,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .set_cartridge_light_sensor_luminance_level(luminance_level)
    }

    pub fn set_cartridge_gyro_sensor_sample(
        &mut self,
        sample: u16,
    ) -> Result<(), DolrusError> {
        self.memory_map.set_cartridge_gyro_sensor_sample(sample)
    }

    pub fn set_cartridge_tilt_sensor_sample_levels(
        &mut self,
        x_sample: u16,
        y_sample: u16,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .set_cartridge_tilt_sensor_sample_levels(x_sample, y_sample)
    }

    pub fn queue_cartridge_e_reader_scan_card_bytes(
        &mut self,
        scan_card_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        self.memory_map
            .queue_cartridge_e_reader_scan_card_bytes(scan_card_bytes)
    }

    pub fn cartridge_queued_e_reader_scan_card_count(&self) -> Result<usize, DolrusError> {
        self.memory_map.cartridge_queued_e_reader_scan_card_count()
    }

    pub fn cartridge_e_reader_scan_status(&self) -> Result<Option<GbaCartridgeEReaderScanStatus>, DolrusError> {
        self.memory_map.cartridge_e_reader_scan_status()
    }

    pub fn set_cartridge_e_reader_scan_enabled(
        &mut self,
        scan_enabled: bool,
    ) -> Result<(), DolrusError> {
        let game_pak_interrupt_request = self
            .memory_map
            .set_cartridge_e_reader_scan_enabled(scan_enabled)?;
        if game_pak_interrupt_request.requested() {
            return self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(game_pak_interrupt_request.additional_irq_entry_delay_cycles());
        }

        Ok(())
    }

    pub fn set_cartridge_e_reader_scan_height(
        &mut self,
        configured_scan_height: u16,
    ) -> Result<(), DolrusError> {
        self.memory_map
            .set_cartridge_e_reader_scan_height(configured_scan_height)
    }

    pub fn advance_cartridge_e_reader_scanline(&mut self) -> Result<(), DolrusError> {
        let game_pak_interrupt_request = self.memory_map.advance_cartridge_e_reader_scanline()?;
        if game_pak_interrupt_request.requested() {
            return self.request_game_pak_interrupt_with_additional_irq_entry_delay_cycles(game_pak_interrupt_request.additional_irq_entry_delay_cycles());
        }

        Ok(())
    }

    pub fn reset_cartridge_e_reader(&mut self) -> Result<(), DolrusError> {
        self.memory_map.reset_cartridge_e_reader()
    }

    pub fn bios_checksum(&self) -> Result<Option<u32>, DolrusError> {
        self.memory_map.bios_checksum()
    }

    pub fn bios_image_kind(&self) -> Result<Option<GbaFirmwareImageKind>, DolrusError> {
        self.memory_map.bios_image_kind()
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

    pub fn cartridge_save_bytes(&self) -> Result<Option<Vec<u8>>, DolrusError> {
        self.memory_map.cartridge_save_bytes()
    }

    pub fn cartridge_provisioned_save_type(&self) -> Result<Option<GbaCartridgeSaveType>, DolrusError> {
        self.memory_map.cartridge_provisioned_save_type()
    }

    pub fn cartridge_provisioned_rtc_gpio(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_rtc_gpio()
    }

    pub fn cartridge_provisioned_e_reader(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_e_reader()
    }

    pub fn cartridge_provisioned_light_sensor(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_light_sensor()
    }

    pub fn cartridge_provisioned_gyro_sensor(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_gyro_sensor()
    }

    pub fn cartridge_provisioned_rumble(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_rumble()
    }

    pub fn cartridge_provisioned_tilt_sensor(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_provisioned_tilt_sensor()
    }

    pub fn cartridge_rumble_active(&self) -> Result<bool, DolrusError> {
        self.memory_map.cartridge_rumble_active()
    }
}
