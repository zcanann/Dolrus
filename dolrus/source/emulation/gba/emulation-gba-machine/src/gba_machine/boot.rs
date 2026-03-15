use common_errors::DolrusError;
use common_types::FrameIndex;
use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmRegisterFile};

use super::GbaMachine;
use crate::{GbaMachineBootPath, GbaMachineVisibleFrame};

const GBA_BIOS_ENTRY_ADDRESS: u32 = 0x0000_0000;
const GBA_EWRAM_START_ADDRESS: u32 = 0x0200_0000;
const GBA_MULTIBOOT_ENTRY_ADDRESS: u32 = GBA_EWRAM_START_ADDRESS + 0x0000_00C0;
const GBA_MULTIBOOT_DETECTION_ADDRESS: u32 = GBA_EWRAM_START_ADDRESS + 0x0000_0030;
const GBA_GAME_PAK_ENTRY_ADDRESS: u32 = 0x0800_0000;
const GBA_SYSTEM_STACK_POINTER: u32 = 0x0300_7F00;
const GBA_IRQ_STACK_POINTER: u32 = 0x0300_7FA0;
const GBA_SUPERVISOR_STACK_POINTER: u32 = 0x0300_7FE0;

impl GbaMachine {
    /// Initializes the loaded machine entry path, selecting BIOS or skip-BIOS boot.
    ///
    /// This currently resets machine-owned controller, IO, frame, and timing state while
    /// preserving staged address-space contents such as loaded BIOS, cartridge ROM, and any
    /// caller-prepared EWRAM multiboot payload.
    pub fn initialize_loaded_program_entry(&mut self) -> Result<GbaMachineBootPath, DolrusError> {
        self.reset_boot_coordinator_state()?;

        if self.memory_map.bios_loaded()? {
            self.initialize_bios_boot_state()?;
            return Ok(GbaMachineBootPath::Bios);
        }

        self.initialize_skip_bios_boot_state()?;
        Ok(GbaMachineBootPath::SkipBios)
    }

    /// Initializes the ARM7TDMI register file for a fresh BIOS boot entry.
    pub fn initialize_bios_boot_state(&mut self) -> Result<(), DolrusError> {
        self.arm7tdmi_register_file = build_boot_register_file(GBA_BIOS_ENTRY_ADDRESS)?;
        Ok(())
    }

    fn initialize_skip_bios_boot_state(&mut self) -> Result<(), DolrusError> {
        let entry_address = self.skip_bios_entry_address()?;
        self.arm7tdmi_register_file = build_boot_register_file(entry_address)?;
        self.ppu_controller.initialize_skip_bios_timing_state();
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.mark_skipped_bios_boot();
            Ok(())
        })
    }

    fn reset_boot_coordinator_state(&mut self) -> Result<(), DolrusError> {
        self.audio_controller = emulation_gba_audio::GbaAudioController::new();
        self.audio_dma_bindings = [None; 2];
        self.arm7tdmi_register_file = ArmRegisterFile::default();
        self.dma_controller = emulation_gba_dma::GbaDmaController::new();
        self.input_controller = emulation_gba_input::GbaInputController::new();
        self.ppu_controller = emulation_gba_ppu::GbaPpuController::new();
        self.serial_controller = emulation_gba_serial::GbaSerialController::new();
        self.timer_controller = emulation_gba_timers::GbaTimerController::new();
        self.completed_frame = None;
        self.next_completed_frame_index = FrameIndex(0);
        self.visible_frame = GbaMachineVisibleFrame::new();
        self.memory_map.with_io_register_bank_mut(|register_bank| {
            register_bank.reset_to_power_on_defaults();
            Ok(())
        })
    }

    fn skip_bios_entry_address(&self) -> Result<u32, DolrusError> {
        if self.memory_map.cartridge_rom_loaded()? {
            return Ok(GBA_GAME_PAK_ENTRY_ADDRESS);
        }

        if self.memory_map.read_u8(GBA_MULTIBOOT_DETECTION_ADDRESS)? != 0 {
            return Ok(GBA_MULTIBOOT_ENTRY_ADDRESS);
        }

        Ok(GBA_EWRAM_START_ADDRESS)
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
