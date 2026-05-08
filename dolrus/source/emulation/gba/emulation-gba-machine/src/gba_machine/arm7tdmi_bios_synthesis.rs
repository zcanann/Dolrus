use common_errors::DolrusError;
use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::{ARM_LINK_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode, ArmProgramStatusRegister, ArmRegisterFile};
use emulation_arm_interpreter::{ArmExceptionKind, prepare_program_counter_for_control_transfer};
use emulation_gba_firmware::{GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD, GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD};

use super::GbaMachine;
use super::arm7tdmi_instruction_addressing::{instruction_address_for_execution, is_bios_address};

const GBA_HLE_BIOS_NOP_CALL_ENTRY_ADDRESS: u32 = 0x0000_0000;
const GBA_HLE_BIOS_SOFTWARE_INTERRUPT_RETURN_ADDRESS: u32 = 0x0000_01A0;
const GBA_HLE_IRQ_DISPATCH_INSTRUCTION_ADDRESS: u32 = 0x0000_0190;
const GBA_HLE_IRQ_HANDLER_ENTRY_ADDRESS: u32 = 0x0000_0184;
const GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS: u32 = 0x0000_0198;
const GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS: u32 = 0x0300_004C;
const GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS: u32 = 0x03FF_FFFC;
const GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT: u32 = 8;
const GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS: u32 = 0x0300_0C78;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE: u32 = 0xE92D_4000;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE: u32 = 0xE28F_E004;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE: u32 = 0xE59F_0008;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE: u32 = 0xE12F_FF10;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE: u32 = 0xE8BD_4000;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE: u32 = 0xE12F_FF1E;
const GBA_SYNTHETIC_NO_BIOS_NOP_CALL_OPCODE: u32 = 0xE12F_FF1E;
const GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET: u32 = 24;
const ARM_NO_OPERATION_OPCODE: u32 = 0xE1A0_0000;
const ARM_BRANCH_EXCHANGE_LINK_REGISTER_OPCODE: u32 = 0xE12F_FF1E;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK: u32 = 0x0FB0_FFF0;
const ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS: u32 = 0x0120_F000;
const ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT: u32 = 1 << 22;
const ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT: u32 = 1 << 16;

impl GbaMachine {
    pub(in crate::gba_machine) fn latch_external_bios_prefetch_after_bios_control_transfer(
        &mut self,
        instruction_address: u32,
    ) -> Result<(), DolrusError> {
        if !is_bios_address(instruction_address) {
            return Ok(());
        }
        if !self.memory_map.bios_loaded()? {
            if let Some(hle_irq_prefetch_word) = hle_irq_prefetch_word_for_control_transfer(instruction_address) {
                return self.memory_map.latch_bios_prefetch_word(hle_irq_prefetch_word);
            }
        }

        let target_execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let target_instruction_address = instruction_address_for_execution(&self.arm7tdmi_register_file, target_execution_mode)?;
        if is_bios_address(target_instruction_address) {
            return Ok(());
        }

        let access_width = access_width_for_execution_mode(target_execution_mode);
        let prefetched_instruction_address = target_instruction_address.wrapping_add(target_execution_mode.instruction_width_bytes());
        let prefetched_instruction_bits = self
            .memory_map
            .load(prefetched_instruction_address, access_width)?;
        self.memory_map
            .latch_bios_prefetch_word(prefetched_instruction_bits)
    }
}

pub(in crate::gba_machine) fn synthesize_hle_software_interrupt_exception_state(
    register_file: &mut ArmRegisterFile,
    caller_program_status_register: ArmProgramStatusRegister,
    caller_program_counter: u32,
) -> Result<(), DolrusError> {
    let current_program_status_register = register_file.program_status_register();
    let current_privilege_mode = current_program_status_register.try_privilege_mode()?;
    if current_privilege_mode == ArmPrivilegeMode::Supervisor {
        register_file.set_saved_program_status_register(caller_program_status_register)?;
        return register_file.write_register(
            ARM_LINK_REGISTER_INDEX,
            ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
        );
    }

    register_file.set_privilege_mode(ArmPrivilegeMode::Supervisor)?;
    register_file.set_saved_program_status_register(caller_program_status_register)?;
    register_file.write_register(
        ARM_LINK_REGISTER_INDEX,
        ArmExceptionKind::SoftwareInterrupt.return_link_register_value(caller_program_counter, caller_program_status_register.execution_mode()),
    )?;
    register_file.apply_cpsr(current_program_status_register)
}

pub(in crate::gba_machine) fn hle_software_interrupt_enters_no_bios_interrupt_wait(
    software_interrupt: crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt,
    pending_no_bios_intr_wait_interrupt_mask: Option<u16>,
) -> bool {
    pending_no_bios_intr_wait_interrupt_mask.is_some()
        && matches!(
            software_interrupt,
            crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::IntrWait { .. }
                | crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt::VBlankIntrWait
        )
}

pub(in crate::gba_machine) fn synthesize_no_bios_direct_irq_return_if_needed(
    register_file: &mut ArmRegisterFile,
    bios_loaded: bool,
    instruction_address: u32,
    previous_program_status_register: ArmProgramStatusRegister,
    previous_arm_opcode_bits: Option<u32>,
    opcode_bits: u32,
) -> Result<(), DolrusError> {
    if bios_loaded || opcode_bits != ARM_BRANCH_EXCHANGE_LINK_REGISTER_OPCODE {
        return Ok(());
    }
    if previous_program_status_register.try_privilege_mode()? == ArmPrivilegeMode::Supervisor
        && instruction_address == GBA_HLE_BIOS_SOFTWARE_INTERRUPT_RETURN_ADDRESS
    {
        return synthesize_no_bios_direct_supervisor_return(register_file);
    }
    if !matches!(previous_arm_opcode_bits, Some(previous_opcode) if arm_opcode_writes_saved_program_status_register_control_bits(previous_opcode)) {
        return Ok(());
    }
    if previous_program_status_register.try_privilege_mode()? != ArmPrivilegeMode::Irq {
        return Ok(());
    }

    let branch_target_execution_mode = register_file.program_status_register().execution_mode();
    let target_instruction_address = instruction_address_for_execution(register_file, branch_target_execution_mode)?;
    if is_bios_address(target_instruction_address) {
        return Ok(());
    }

    let saved_program_status_register = register_file.saved_program_status_register()?;
    register_file.apply_cpsr(saved_program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, saved_program_status_register.execution_mode())?;
    Ok(())
}

pub(in crate::gba_machine) fn synthetic_no_bios_irq_handler_opcode_bits(
    machine: &mut GbaMachine,
    bios_loaded: bool,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Result<Option<u32>, DolrusError> {
    if bios_loaded || execution_mode != ArmExecutionMode::Arm {
        return Ok(None);
    }

    if hle_bios_irq_trampoline_contains(instruction_address)
        && machine
            .arm7tdmi_register_file
            .program_status_register()
            .try_privilege_mode()?
            != ArmPrivilegeMode::Irq
    {
        return Ok(Some(ARM_NO_OPERATION_OPCODE));
    }

    if instruction_address == GBA_HLE_BIOS_NOP_CALL_ENTRY_ADDRESS {
        return Ok(Some(GBA_SYNTHETIC_NO_BIOS_NOP_CALL_OPCODE));
    }

    if !no_bios_irq_handler_window_contains(instruction_address) {
        return Ok(None);
    }

    let handler_pointer = machine
        .memory_map
        .load(GBA_NO_BIOS_IRQ_HANDLER_POINTER_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?;
    if handler_pointer != GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS {
        return Ok(None);
    }

    let handler_window_is_cleared = no_bios_irq_handler_window_matches_fill_value(machine, 0x0000_0000)?;
    let handler_window_is_uninitialized = no_bios_irq_handler_window_matches_fill_value(machine, 0xFFFF_FFFF)?;
    if !handler_window_is_cleared && !handler_window_is_uninitialized {
        return Ok(None);
    }

    let callback_pointer = machine
        .memory_map
        .load(GBA_SHARED_CALLBACK_ENTRY_WORD_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)?;
    if callback_pointer == 0 {
        return Ok((instruction_address == GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS).then_some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE));
    }

    Ok(synthetic_no_bios_irq_callback_thunk_opcode_bits(instruction_address, callback_pointer))
}

fn synthesize_no_bios_direct_supervisor_return(register_file: &mut ArmRegisterFile) -> Result<(), DolrusError> {
    let branch_target_execution_mode = register_file.program_status_register().execution_mode();
    let target_instruction_address = instruction_address_for_execution(register_file, branch_target_execution_mode)?;
    if is_bios_address(target_instruction_address) {
        return Ok(());
    }

    let saved_program_status_register = register_file.saved_program_status_register()?;
    register_file.apply_cpsr(saved_program_status_register)?;
    prepare_program_counter_for_control_transfer(register_file, target_instruction_address, saved_program_status_register.execution_mode())?;
    Ok(())
}

fn arm_opcode_writes_saved_program_status_register_control_bits(opcode_bits: u32) -> bool {
    opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_MASK == ARM_PROGRAM_STATUS_TRANSFER_WRITE_REGISTER_CLASS_BITS
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_SAVED_STATUS_REGISTER_BIT != 0
        && opcode_bits & ARM_PROGRAM_STATUS_TRANSFER_CONTROL_FIELD_BIT != 0
}

const fn access_width_for_execution_mode(execution_mode: ArmExecutionMode) -> Arm7tdmiMemoryAccessWidth {
    match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    }
}

const fn hle_irq_prefetch_word_for_control_transfer(instruction_address: u32) -> Option<u32> {
    match instruction_address {
        GBA_HLE_IRQ_DISPATCH_INSTRUCTION_ADDRESS => Some(GBA_FIRMWARE_HLE_IRQ_HANDLER_PREFETCH_WORD),
        GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS => Some(GBA_FIRMWARE_HLE_IRQ_RETURN_PREFETCH_WORD),
        _ => None,
    }
}

const fn hle_bios_irq_trampoline_contains(instruction_address: u32) -> bool {
    instruction_address == 0x0000_0018
        || (instruction_address >= GBA_HLE_IRQ_HANDLER_ENTRY_ADDRESS && instruction_address <= GBA_HLE_IRQ_RETURN_INSTRUCTION_ADDRESS)
}

fn no_bios_irq_handler_window_contains(instruction_address: u32) -> bool {
    instruction_address >= GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS
        && instruction_address
            < GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT * Arm7tdmiMemoryAccessWidth::Word.byte_count()
}

fn no_bios_irq_handler_window_matches_fill_value(
    machine: &mut GbaMachine,
    expected_word: u32,
) -> Result<bool, DolrusError> {
    for window_word_index in 0..GBA_NO_BIOS_IRQ_HANDLER_WINDOW_WORD_COUNT {
        let window_word_address = GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS + window_word_index * 4;
        if machine
            .memory_map
            .load(window_word_address, Arm7tdmiMemoryAccessWidth::Word)?
            != expected_word
        {
            return Ok(false);
        }
    }

    Ok(true)
}

fn synthetic_no_bios_irq_callback_thunk_opcode_bits(
    instruction_address: u32,
    callback_pointer: u32,
) -> Option<u32> {
    if callback_pointer == 0 {
        return None;
    }

    match instruction_address.wrapping_sub(GBA_NO_BIOS_IRQ_HANDLER_ENTRY_ADDRESS) {
        0 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_PUSH_LINK_REGISTER_OPCODE),
        4 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LINK_REGISTER_CALLBACK_RETURN_OPCODE),
        8 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_LOAD_CALLBACK_POINTER_OPCODE),
        12 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_BRANCH_TO_CALLBACK_OPCODE),
        16 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_POP_LINK_REGISTER_OPCODE),
        20 => Some(GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_RETURN_OPCODE),
        GBA_SYNTHETIC_NO_BIOS_IRQ_HANDLER_CALLBACK_LITERAL_OFFSET => Some(callback_pointer),
        _ => None,
    }
}
