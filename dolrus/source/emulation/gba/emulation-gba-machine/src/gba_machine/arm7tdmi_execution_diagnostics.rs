use std::collections::VecDeque;

use emulation_arm_core::{ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmExecutionMode, ArmRegisterFile};

use super::GbaMachine;
use crate::gba_machine_arm7tdmi_instruction_step::GbaMachineArm7tdmiInstructionStep;

const ARM7TDMI_RECENT_INSTRUCTION_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT: usize = 8;
const ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT: usize = 5;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentInstruction {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentInstructionHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentInstruction>,
}

impl GbaMachineArm7tdmiRecentInstructionHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_INSTRUCTION_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_instruction_step(
        &mut self,
        instruction_step: &GbaMachineArm7tdmiInstructionStep,
    ) {
        if self.entries.len() == ARM7TDMI_RECENT_INSTRUCTION_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentInstruction {
            execution_mode: instruction_step.execution_mode(),
            instruction_address: instruction_step.instruction_address(),
            opcode_bits: instruction_step.opcode_bits(),
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent instructions: none".to_owned();
        }

        let mut formatted_history = String::from("recent instructions:");
        for recent_instruction in &self.entries {
            let opcode_width_hex_digits = match recent_instruction.execution_mode {
                ArmExecutionMode::Arm => 8,
                ArmExecutionMode::Thumb => 4,
            };
            formatted_history.push_str(&format!(
                "\n  {:?} 0x{:08X}: 0x{:0opcode_width_hex_digits$X}",
                recent_instruction.execution_mode, recent_instruction.instruction_address, recent_instruction.opcode_bits,
            ));
        }

        formatted_history
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiRecentControlTransfer {
    source_execution_mode: ArmExecutionMode,
    source_instruction_address: u32,
    source_opcode_bits: u32,
    target_execution_mode: ArmExecutionMode,
    target_instruction_address: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentControlTransferHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentControlTransfer>,
}

impl GbaMachineArm7tdmiRecentControlTransferHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_control_transfer(
        &mut self,
        source_execution_mode: ArmExecutionMode,
        source_instruction_address: u32,
        source_opcode_bits: u32,
        target_execution_mode: ArmExecutionMode,
        target_instruction_address: u32,
    ) {
        if self.entries.len() == ARM7TDMI_RECENT_CONTROL_TRANSFER_HISTORY_LIMIT {
            self.entries.pop_front();
        }

        self.entries.push_back(GbaMachineArm7tdmiRecentControlTransfer {
            source_execution_mode,
            source_instruction_address,
            source_opcode_bits,
            target_execution_mode,
            target_instruction_address,
        });
    }

    fn format_for_error(&self) -> String {
        if self.entries.is_empty() {
            return "recent control transfers: none".to_owned();
        }

        let mut formatted_history = String::from("recent control transfers:");
        for control_transfer in &self.entries {
            let opcode_width_hex_digits = match control_transfer.source_execution_mode {
                ArmExecutionMode::Arm => 8,
                ArmExecutionMode::Thumb => 4,
            };
            formatted_history.push_str(&format!(
                "\n  {:?} 0x{:08X}: 0x{:0opcode_width_hex_digits$X} -> {:?} 0x{:08X}",
                control_transfer.source_execution_mode,
                control_transfer.source_instruction_address,
                control_transfer.source_opcode_bits,
                control_transfer.target_execution_mode,
                control_transfer.target_instruction_address,
            ));
        }

        formatted_history
    }
}

impl GbaMachine {
    pub(super) fn decorate_arm7tdmi_execution_error(
        &self,
        error_message: &str,
    ) -> String {
        format!(
            "{error_message}\n{}\n{}\n{}\n{}",
            format_arm7tdmi_register_snapshot(&self.arm7tdmi_register_file),
            self.format_arm7tdmi_current_fetch_window(),
            self.arm7tdmi_recent_control_transfer_history.format_for_error(),
            self.arm7tdmi_recent_instruction_history.format_for_error(),
        )
    }
}

fn format_arm7tdmi_register_snapshot(register_file: &ArmRegisterFile) -> String {
    let mut formatted_register_snapshot = String::from("registers:");

    for register_index in 0..ARM_GENERAL_REGISTER_COUNT {
        match register_file.read_register(register_index) {
            Ok(register_value) => formatted_register_snapshot.push_str(&format!(" r{register_index}=0x{register_value:08X}")),
            Err(error) => formatted_register_snapshot.push_str(&format!(" r{register_index}=<error:{}>", error.message())),
        }
    }

    formatted_register_snapshot.push_str(&format!(" cpsr=0x{:08X}", register_file.program_status_register().bits()));
    match register_file.saved_program_status_register() {
        Ok(saved_program_status_register) => {
            formatted_register_snapshot.push_str(&format!(" spsr=0x{:08X}", saved_program_status_register.bits()));
        }
        Err(_) => formatted_register_snapshot.push_str(" spsr=unavailable"),
    }

    formatted_register_snapshot
}

impl GbaMachine {
    fn format_arm7tdmi_current_fetch_window(&self) -> String {
        let execution_mode = self
            .arm7tdmi_register_file
            .program_status_register()
            .execution_mode();
        let instruction_address = match current_instruction_address_for_diagnostics(&self.arm7tdmi_register_file, execution_mode) {
            Some(instruction_address) => instruction_address,
            None => return "current fetch window: unavailable".to_owned(),
        };

        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let half_window_slot_count = (ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT / 2) as u32;
        let first_window_address = instruction_address.wrapping_sub(half_window_slot_count.wrapping_mul(instruction_width_bytes));

        let mut formatted_fetch_window = format!("current fetch window ({:?}, current=0x{instruction_address:08X}):", execution_mode);
        for slot_index in 0..ARM7TDMI_SURROUNDING_FETCH_SLOT_COUNT as u32 {
            let slot_address = first_window_address.wrapping_add(slot_index.wrapping_mul(instruction_width_bytes));
            let slot_prefix = if slot_address == instruction_address { "=>" } else { "  " };
            match self.load_arm7tdmi_diagnostic_opcode(slot_address, execution_mode) {
                Some(opcode_bits) => {
                    let opcode_width_hex_digits = match execution_mode {
                        ArmExecutionMode::Arm => 8,
                        ArmExecutionMode::Thumb => 4,
                    };
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: 0x{opcode_bits:0opcode_width_hex_digits$X}",));
                }
                None => {
                    formatted_fetch_window.push_str(&format!("\n{slot_prefix} 0x{slot_address:08X}: <unavailable>"));
                }
            }
        }

        let program_counter_value = self
            .arm7tdmi_register_file
            .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
            .unwrap_or_default();
        formatted_fetch_window.push_str(&format!(" (pc-register=0x{program_counter_value:08X})"));

        formatted_fetch_window
    }

    fn load_arm7tdmi_diagnostic_opcode(
        &self,
        address: u32,
        execution_mode: ArmExecutionMode,
    ) -> Option<u32> {
        match execution_mode {
            ArmExecutionMode::Arm => {
                let byte_0 = self.memory_map.read_u8(address).ok()?;
                let byte_1 = self.memory_map.read_u8(address.wrapping_add(1)).ok()?;
                let byte_2 = self.memory_map.read_u8(address.wrapping_add(2)).ok()?;
                let byte_3 = self.memory_map.read_u8(address.wrapping_add(3)).ok()?;
                Some(u32::from_le_bytes([byte_0, byte_1, byte_2, byte_3]))
            }
            ArmExecutionMode::Thumb => {
                let byte_0 = self.memory_map.read_u8(address).ok()?;
                let byte_1 = self.memory_map.read_u8(address.wrapping_add(1)).ok()?;
                Some(u16::from_le_bytes([byte_0, byte_1]) as u32)
            }
        }
    }
}

fn current_instruction_address_for_diagnostics(
    register_file: &ArmRegisterFile,
    execution_mode: ArmExecutionMode,
) -> Option<u32> {
    let biased_program_counter = register_file
        .read_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX)
        .ok()?;
    let pipeline_bias = execution_mode.instruction_width_bytes().wrapping_mul(2);

    Some(biased_program_counter.wrapping_sub(pipeline_bias))
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::{ARM_PROGRAM_COUNTER_REGISTER_INDEX, ArmProgramStatusRegister, ArmRegisterFile};

    use super::{GbaMachineArm7tdmiRecentControlTransferHistory, GbaMachineArm7tdmiRecentInstructionHistory};
    use crate::gba_machine_arm7tdmi_instruction_step::{GbaMachineArm7tdmiInstructionExecutionOutcome, GbaMachineArm7tdmiInstructionStep};

    #[test]
    fn recent_instruction_history_keeps_only_the_most_recent_entries() {
        let mut recent_instruction_history = GbaMachineArm7tdmiRecentInstructionHistory::new();

        for instruction_index in 0..10u32 {
            recent_instruction_history.record_instruction_step(&GbaMachineArm7tdmiInstructionStep::new(
                1,
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0800_0000 + instruction_index * 4,
                0xE1A0_0000 + instruction_index,
                GbaMachineArm7tdmiInstructionExecutionOutcome::Arm(emulation_arm_arm7tdmi::Arm7tdmiArmOpcodeExecutionOutcome::DataProcessingImmediate(
                    emulation_arm_interpreter::ArmDataProcessingExecutionOutcome::RegisterWrite {
                        register_index: 0,
                        value: instruction_index,
                    },
                )),
                None,
            ));
        }

        let formatted_history = recent_instruction_history.format_for_error();

        assert!(!formatted_history.contains("0x08000000"));
        assert!(!formatted_history.contains("0x08000004"));
        assert!(formatted_history.contains("0x08000008"));
        assert!(formatted_history.contains("0x08000024"));
    }

    #[test]
    fn recent_control_transfer_history_keeps_only_the_most_recent_entries() {
        let mut recent_control_transfer_history = GbaMachineArm7tdmiRecentControlTransferHistory::new();

        for instruction_index in 0..10u32 {
            recent_control_transfer_history.record_control_transfer(
                emulation_arm_core::ArmExecutionMode::Arm,
                0x0800_0000 + instruction_index * 4,
                0xEA00_0000 + instruction_index,
                emulation_arm_core::ArmExecutionMode::Thumb,
                0x0200_0000 + instruction_index * 2,
            );
        }

        let formatted_history = recent_control_transfer_history.format_for_error();

        assert!(!formatted_history.contains("0x08000000"));
        assert!(!formatted_history.contains("0x08000004"));
        assert!(formatted_history.contains("0x08000008"));
        assert!(formatted_history.contains("-> Thumb 0x02000012"));
    }

    #[test]
    fn register_snapshot_reports_missing_saved_program_status_registers_as_unavailable() {
        let mut register_file = ArmRegisterFile::default();
        register_file
            .write_register(ARM_PROGRAM_COUNTER_REGISTER_INDEX, 0x0800_0008)
            .unwrap();

        let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

        assert!(formatted_register_snapshot.contains("r15=0x08000008"));
        assert!(formatted_register_snapshot.contains("cpsr=0x0000001F"));
        assert!(formatted_register_snapshot.contains("spsr=unavailable"));
    }

    #[test]
    fn register_snapshot_reports_saved_program_status_registers_when_the_current_mode_has_one() {
        let mut register_file = ArmRegisterFile::default();
        let mut irq_program_status_register = ArmProgramStatusRegister::from_bits(0);
        irq_program_status_register.set_privilege_mode(emulation_arm_core::ArmPrivilegeMode::Irq);
        register_file.apply_cpsr(irq_program_status_register).unwrap();
        register_file
            .set_saved_program_status_register(ArmProgramStatusRegister::from_bits(0xA000_001F))
            .unwrap();

        let formatted_register_snapshot = super::format_arm7tdmi_register_snapshot(&register_file);

        assert!(formatted_register_snapshot.contains("cpsr=0x00000012"));
        assert!(formatted_register_snapshot.contains("spsr=0xA000001F"));
    }
}
