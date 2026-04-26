use common_errors::DolrusError;
use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

use super::{GbaMachine, arm7tdmi_execution_diagnostics::GbaMachineArm7tdmiMachineWorkRamWriteContext, frame_store::GbaMachineFrameStore};
use crate::GbaMachineBootPath;

const GBA_BIOS_ENTRY_ADDRESS: u32 = 0x0000_0000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_EWRAM_BYTE_COUNT: usize = 0x0004_0000;
const GBA_GAME_PAK_ENTRY_ADDRESS: u32 = 0x0800_0000;
const GBA_MULTIBOOT_ENTRY_OFFSET: u32 = 0x0000_00C0;
const GBA_MULTIBOOT_ENTRY_ADDRESS: u32 = GBA_EWRAM_START_ADDRESS + GBA_MULTIBOOT_ENTRY_OFFSET;
const GBA_MULTIBOOT_MAX_PAYLOAD_BYTE_COUNT: usize = GBA_EWRAM_BYTE_COUNT - GBA_MULTIBOOT_ENTRY_OFFSET as usize;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;
const GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS: u32 = 0x03FF_FFF8;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;

impl GbaMachine {
    /// Infers which boot entry path the currently staged media would use without mutating machine state.
    pub fn loaded_program_boot_path(&self) -> Result<Option<GbaMachineBootPath>, DolrusError> {
        if self.memory_map.bios_loaded()? {
            return Ok(Some(GbaMachineBootPath::Bios));
        }

        if self.memory_map.cartridge_rom_loaded()? {
            return Ok(Some(GbaMachineBootPath::SkipBios));
        }

        if self.staged_multiboot_payload_byte_count != 0 {
            return Ok(Some(GbaMachineBootPath::Multiboot));
        }

        Ok(None)
    }

    /// Initializes the loaded machine entry path, selecting BIOS, cartridge skip-BIOS, or multiboot boot.
    ///
    /// This currently resets machine-owned controller, IO, frame, and timing state while
    /// preserving staged address-space contents such as loaded BIOS, cartridge ROM, save media,
    /// RTC-backed persistent state, and explicitly staged multiboot payload bytes.
    pub fn initialize_loaded_program_entry(&mut self) -> Result<GbaMachineBootPath, DolrusError> {
        self.reset_boot_coordinator_state()?;

        if self.memory_map.bios_loaded()? {
            self.initialize_bios_boot_state()?;
            return Ok(GbaMachineBootPath::Bios);
        }

        if self.memory_map.cartridge_rom_loaded()? {
            self.initialize_skip_bios_boot_state()?;
            return Ok(GbaMachineBootPath::SkipBios);
        }

        if self.staged_multiboot_payload_byte_count == 0 {
            return Err(DolrusError::new(
                "gba machine cannot initialize a program entry without loaded BIOS firmware, cartridge ROM, or multiboot payload",
            ));
        }

        self.initialize_multiboot_boot_state()?;
        Ok(GbaMachineBootPath::Multiboot)
    }

    /// Initializes the ARM7TDMI register file for a fresh BIOS boot entry.
    pub fn initialize_bios_boot_state(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file = build_boot_register_file(GBA_BIOS_ENTRY_ADDRESS)?;
        self.arm7tdmi_audio_mmio_replay_overrun = None;
        self.arm7tdmi_cycle_overrun = 0;
        self.arm7tdmi_execution_enabled = true;
        self.arm7tdmi_irq_entry_delay_remaining_cycles = None;
        self.arm7tdmi_low_power_state = None;
        self.pending_no_bios_intr_wait_interrupt_mask = None;
        self.pending_no_bios_intr_wait_return_state = None;
        self.no_bios_irq_handler_active = false;
        self.arm7tdmi_execution_diagnostics.clear();
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.active_game_pak_irq_entry_delay_cycles = None;
        self.pending_game_pak_irq_entry_delay_cycles = None;
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
        self.invalidate_all_runtime_deadlines();
        Ok(())
    }

    /// Stages a multiboot payload into EWRAM so the loader can boot it explicitly.
    pub fn load_multiboot_payload_bytes(
        &mut self,
        payload_bytes: &[u8],
    ) -> Result<(), DolrusError> {
        if payload_bytes.is_empty() {
            return Err(DolrusError::new("gba multiboot payload requires at least one byte"));
        }
        if payload_bytes.len() > GBA_MULTIBOOT_MAX_PAYLOAD_BYTE_COUNT {
            return Err(DolrusError::new(format!(
                "gba multiboot payload length {} exceeds the EWRAM staging capacity {}",
                payload_bytes.len(),
                GBA_MULTIBOOT_MAX_PAYLOAD_BYTE_COUNT,
            )));
        }

        for (payload_byte_index, payload_byte) in payload_bytes.iter().enumerate() {
            let payload_address = GBA_MULTIBOOT_ENTRY_ADDRESS
                .checked_add(payload_byte_index as u32)
                .ok_or_else(|| DolrusError::new("gba multiboot payload staging address overflowed"))?;
            self.memory_map.write_u8(payload_address, *payload_byte)?;
            self.arm7tdmi_decode_cache
                .invalidate_work_ram_write(payload_address, Arm7tdmiMemoryAccessWidth::Byte);
            self.invalidate_arm7tdmi_work_ram_block_store_write(payload_address, Arm7tdmiMemoryAccessWidth::Byte);
        }

        if self.staged_multiboot_payload_byte_count > payload_bytes.len() {
            for stale_payload_byte_index in payload_bytes.len()..self.staged_multiboot_payload_byte_count {
                let stale_payload_address = GBA_MULTIBOOT_ENTRY_ADDRESS
                    .checked_add(stale_payload_byte_index as u32)
                    .ok_or_else(|| DolrusError::new("gba multiboot payload staging address overflowed"))?;
                self.memory_map.write_u8(stale_payload_address, 0)?;
                self.arm7tdmi_decode_cache
                    .invalidate_work_ram_write(stale_payload_address, Arm7tdmiMemoryAccessWidth::Byte);
                self.invalidate_arm7tdmi_work_ram_block_store_write(stale_payload_address, Arm7tdmiMemoryAccessWidth::Byte);
            }
        }

        self.staged_multiboot_payload_byte_count = payload_bytes.len();
        Ok(())
    }

    pub(super) fn initialize_staged_multiboot_entry(&mut self) -> Result<(), DolrusError> {
        if self.staged_multiboot_payload_byte_count == 0 {
            return Err(DolrusError::new(
                "gba machine cannot initialize a staged multiboot entry without a multiboot payload",
            ));
        }

        self.reset_boot_coordinator_state()?;
        self.initialize_multiboot_boot_state()
    }

    fn initialize_skip_bios_boot_state(&mut self) -> Result<(), DolrusError> {
        self.initialize_non_bios_boot_state(GBA_GAME_PAK_ENTRY_ADDRESS)
    }

    fn initialize_multiboot_boot_state(&mut self) -> Result<(), DolrusError> {
        self.initialize_non_bios_boot_state(GBA_MULTIBOOT_ENTRY_ADDRESS)
    }

    fn initialize_non_bios_boot_state(
        &mut self,
        entry_address: u32,
    ) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file = build_boot_register_file(entry_address)?;
        self.arm7tdmi_audio_mmio_replay_overrun = None;
        self.arm7tdmi_cycle_overrun = 0;
        self.arm7tdmi_execution_enabled = true;
        self.arm7tdmi_irq_entry_delay_remaining_cycles = None;
        self.arm7tdmi_low_power_state = None;
        self.pending_no_bios_intr_wait_interrupt_mask = None;
        self.pending_no_bios_intr_wait_return_state = None;
        self.no_bios_irq_handler_active = false;
        self.arm7tdmi_execution_diagnostics.clear();
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.active_game_pak_irq_entry_delay_cycles = None;
        self.pending_game_pak_irq_entry_delay_cycles = None;
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
        self.ppu_controller.initialize_skip_bios_timing_state();
        self.clear_no_bios_irq_scratch_words()?;
        self.invalidate_all_runtime_deadlines();
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.mark_skipped_bios_boot();
            Ok(())
        })
    }

    fn reset_boot_coordinator_state(&mut self) -> Result<(), DolrusError> {
        self.audio_controller = emulation_gba_audio::GbaAudioController::new();
        self.audio_dma_bindings = [None; 2];
        self.arm7tdmi_audio_mmio_replay_overrun = None;
        self.arm7tdmi_cycle_overrun = 0;
        self.arm7tdmi_execution_enabled = false;
        self.arm7tdmi_irq_entry_delay_remaining_cycles = None;
        self.arm7tdmi_low_power_state = None;
        self.pending_no_bios_intr_wait_interrupt_mask = None;
        self.pending_no_bios_intr_wait_return_state = None;
        self.no_bios_irq_handler_active = false;
        self.arm7tdmi_execution_diagnostics.clear();
        self.arm7tdmi_sequential_fetch_queue.clear();
        self.active_game_pak_irq_entry_delay_cycles = None;
        self.pending_game_pak_irq_entry_delay_cycles = None;
        self.arm7tdmi_game_pak_prefetch_state = None;
        self.arm7tdmi_next_instruction_fetch_is_sequential = false;
        self.arm7tdmi_register_file = ArmRegisterFile::default();
        self.dma_controller = emulation_gba_dma::GbaDmaController::new();
        self.input_controller = emulation_gba_input::GbaInputController::new();
        self.ppu_controller = emulation_gba_ppu::GbaPpuController::new();
        self.serial_controller = emulation_gba_serial::GbaSerialController::new();
        self.timer_controller = emulation_gba_timers::GbaTimerController::new();
        *self.frame_store = GbaMachineFrameStore::new();
        self.memory_map
            .reset_cartridge_volatile_hardware_state_preserving_media()?;
        self.clear_no_bios_irq_scratch_words()?;
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.reset_to_power_on_defaults();
            Ok(())
        })?;
        self.invalidate_all_runtime_deadlines();
        Ok(())
    }

    fn clear_no_bios_irq_scratch_words(&mut self) -> Result<(), DolrusError> {
        self.store_machine_work_ram_value(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear,
            GBA_NO_BIOS_IRQ_ACKNOWLEDGE_FLAGS_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0,
        )?;
        self.store_machine_work_ram_value(
            GbaMachineArm7tdmiMachineWorkRamWriteContext::NoBiosIrqScratchWordsClear,
            GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS,
            Arm7tdmiMemoryAccessWidth::Word,
            0,
        )
    }
}

fn build_boot_register_file(entry_address: u32) -> Result<ArmRegisterFile, DolrusError> {
    let mut register_file = ArmRegisterFile::default();
    let mut program_status_register = register_file.program_status_register();
    program_status_register.set_execution_mode(ArmExecutionMode::Arm);
    program_status_register.set_privilege_mode(ArmPrivilegeMode::System);
    register_file.apply_cpsr(program_status_register)?;

    register_file.write_register(
        ARM_PROGRAM_COUNTER_REGISTER_INDEX,
        pipeline_biased_program_counter(entry_address, ArmExecutionMode::Arm),
    )?;
    configure_banked_stack_pointers(&mut register_file)?;
    Ok(register_file)
}

fn configure_banked_stack_pointers(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SYSTEM_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Irq)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_IRQ_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.write_register(ARM_STACK_POINTER_REGISTER_INDEX, GBA_SUPERVISOR_STACK_POINTER)?;
    register_file.set_privilege_mode(ArmPrivilegeMode::System)
}

fn pipeline_biased_program_counter(
    entry_address: u32,
    execution_mode: ArmExecutionMode,
) -> u32 {
    entry_address.wrapping_add(execution_mode.instruction_width_bytes().wrapping_mul(2))
}
