use std::collections::{BTreeMap, VecDeque};

use emulation_arm_core::{
    ARM_GENERAL_REGISTER_COUNT, ARM_PROGRAM_COUNTER_REGISTER_INDEX, ARM_STACK_POINTER_REGISTER_INDEX, ArmExecutionMode, ArmPrivilegeMode,
    ArmProgramStatusRegister,
};

use super::{
    ARM7TDMI_MISALIGNED_STACK_BASE_REGISTER_WRITE_HISTORY_LIMIT, ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT,
    ARM7TDMI_STACK_BASE_ALIGNMENT_TRANSITION_HISTORY_LIMIT, ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT,
    GbaMachineArm7tdmiRecentProgramStatusRegisterChange,
};
use crate::gba_machine_hle_software_interrupt::GbaMachineHleSoftwareInterrupt;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiRecentGeneralRegisterWrite {
    pub(super) instruction_sequence_number: u64,
    pub(super) execution_mode: ArmExecutionMode,
    pub(super) instruction_address: u32,
    pub(super) opcode_bits: u32,
    pub(super) software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
    pub(super) register_index: usize,
    pub(super) previous_value: u32,
    pub(super) current_value: u32,
}

#[derive(Debug)]
pub(crate) struct GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiRecentGeneralRegisterWrite>,
}

impl GbaMachineArm7tdmiRecentGeneralRegisterWriteHistory {
    pub(crate) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT),
        }
    }

    pub(crate) fn clear(&mut self) {
        self.entries.clear();
    }

    pub(crate) fn record_register_changes(
        &mut self,
        instruction_sequence_number: u64,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        previous_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        current_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) {
        for register_index in 0..ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            let previous_value = previous_general_register_values[register_index];
            let current_value = current_general_register_values[register_index];
            if previous_value == current_value {
                continue;
            }

            if self.entries.len() == ARM7TDMI_RECENT_GENERAL_REGISTER_WRITE_HISTORY_LIMIT {
                self.entries.pop_front();
            }

            self.entries
                .push_back(GbaMachineArm7tdmiRecentGeneralRegisterWrite {
                    instruction_sequence_number,
                    execution_mode,
                    instruction_address,
                    opcode_bits,
                    software_interrupt,
                    register_index,
                    previous_value,
                    current_value,
                });
        }
    }

    pub(super) fn entries(&self) -> impl Iterator<Item = &GbaMachineArm7tdmiRecentGeneralRegisterWrite> {
        self.entries.iter()
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiTrackedStackPointerBankSwap {
    pub(super) previous_privilege_mode: ArmPrivilegeMode,
    pub(super) current_privilege_mode: ArmPrivilegeMode,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiTrackedGeneralRegisterWrite {
    pub(super) register_write: GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    pub(super) stack_pointer_bank_swap: Option<GbaMachineArm7tdmiTrackedStackPointerBankSwap>,
    pub(super) instruction_general_register_values: [u32; ARM_GENERAL_REGISTER_COUNT],
    pub(super) instruction_general_register_value_sources: [Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
}

#[derive(Debug)]
pub(super) struct GbaMachineArm7tdmiTrackedGeneralRegisterWriteHistory {
    entries: VecDeque<GbaMachineArm7tdmiTrackedGeneralRegisterWrite>,
    entries_by_instruction_register: BTreeMap<(u64, usize), GbaMachineArm7tdmiTrackedGeneralRegisterWrite>,
    retained_misaligned_stack_base_register_writes: VecDeque<GbaMachineArm7tdmiTrackedGeneralRegisterWrite>,
    retained_stack_base_alignment_transition_writes: VecDeque<GbaMachineArm7tdmiTrackedGeneralRegisterWrite>,
}

impl GbaMachineArm7tdmiTrackedGeneralRegisterWriteHistory {
    pub(super) fn new() -> Self {
        Self {
            entries: VecDeque::with_capacity(ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT),
            entries_by_instruction_register: BTreeMap::new(),
            retained_misaligned_stack_base_register_writes: VecDeque::with_capacity(ARM7TDMI_MISALIGNED_STACK_BASE_REGISTER_WRITE_HISTORY_LIMIT),
            retained_stack_base_alignment_transition_writes: VecDeque::with_capacity(ARM7TDMI_STACK_BASE_ALIGNMENT_TRANSITION_HISTORY_LIMIT),
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries.clear();
        self.entries_by_instruction_register.clear();
        self.retained_misaligned_stack_base_register_writes.clear();
        self.retained_stack_base_alignment_transition_writes.clear();
    }

    pub(super) fn record_register_changes(
        &mut self,
        instruction_sequence_number: u64,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
        opcode_bits: u32,
        software_interrupt: Option<GbaMachineHleSoftwareInterrupt>,
        program_status_register_change: Option<GbaMachineArm7tdmiRecentProgramStatusRegisterChange>,
        instruction_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        instruction_general_register_value_sources: &[Option<GbaMachineArm7tdmiRecentGeneralRegisterWrite>; ARM_GENERAL_REGISTER_COUNT],
        previous_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
        current_general_register_values: &[u32; ARM_GENERAL_REGISTER_COUNT],
    ) {
        for register_index in 0..ARM_PROGRAM_COUNTER_REGISTER_INDEX {
            let previous_value = previous_general_register_values[register_index];
            let current_value = current_general_register_values[register_index];
            if previous_value == current_value {
                continue;
            }

            let tracked_write = GbaMachineArm7tdmiTrackedGeneralRegisterWrite {
                register_write: GbaMachineArm7tdmiRecentGeneralRegisterWrite {
                    instruction_sequence_number,
                    execution_mode,
                    instruction_address,
                    opcode_bits,
                    software_interrupt,
                    register_index,
                    previous_value,
                    current_value,
                },
                stack_pointer_bank_swap: tracked_general_register_write_stack_pointer_bank_swap(
                    register_index,
                    previous_value,
                    current_value,
                    program_status_register_change,
                ),
                instruction_general_register_values: *instruction_general_register_values,
                instruction_general_register_value_sources: *instruction_general_register_value_sources,
            };
            if tracked_general_register_write_is_misaligned_stack_base_write(&tracked_write) {
                if self.retained_misaligned_stack_base_register_writes.len() == ARM7TDMI_MISALIGNED_STACK_BASE_REGISTER_WRITE_HISTORY_LIMIT {
                    self.retained_misaligned_stack_base_register_writes.pop_front();
                }
                self.retained_misaligned_stack_base_register_writes
                    .push_back(tracked_write);
            }
            if tracked_general_register_write_changes_stack_base_alignment(&tracked_write) {
                if self.retained_stack_base_alignment_transition_writes.len() == ARM7TDMI_STACK_BASE_ALIGNMENT_TRANSITION_HISTORY_LIMIT {
                    self.retained_stack_base_alignment_transition_writes.pop_front();
                }
                self.retained_stack_base_alignment_transition_writes
                    .push_back(tracked_write);
            }
            if self.entries.len() == ARM7TDMI_TRACKED_GENERAL_REGISTER_WRITE_HISTORY_LIMIT {
                if let Some(evicted_write) = self.entries.pop_front() {
                    self.entries_by_instruction_register
                        .remove(&tracked_general_register_write_key(&evicted_write.register_write));
                }
            }

            self.entries_by_instruction_register
                .insert(tracked_general_register_write_key(&tracked_write.register_write), tracked_write);
            self.entries.push_back(tracked_write);
        }
    }

    #[cfg(test)]
    pub(super) fn contains_instruction_address(
        &self,
        instruction_address: u32,
    ) -> bool {
        self.entries
            .iter()
            .any(|tracked_write| tracked_write.register_write.instruction_address == instruction_address)
    }

    pub(super) fn retained_misaligned_stack_base_register_writes(&self) -> impl DoubleEndedIterator<Item = &GbaMachineArm7tdmiTrackedGeneralRegisterWrite> {
        self.retained_misaligned_stack_base_register_writes.iter()
    }

    pub(super) fn retained_stack_base_alignment_transition_writes(&self) -> impl DoubleEndedIterator<Item = &GbaMachineArm7tdmiTrackedGeneralRegisterWrite> {
        self.retained_stack_base_alignment_transition_writes.iter()
    }

    pub(super) fn tracked_write_for_register_write(
        &self,
        register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    ) -> Option<&GbaMachineArm7tdmiTrackedGeneralRegisterWrite> {
        self.entries_by_instruction_register
            .get(&tracked_general_register_write_key(register_write))
            .or_else(|| self.retained_stack_base_write_for_register_write(register_write))
    }

    fn retained_stack_base_write_for_register_write(
        &self,
        register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite,
    ) -> Option<&GbaMachineArm7tdmiTrackedGeneralRegisterWrite> {
        let register_write_key = tracked_general_register_write_key(register_write);

        self.retained_misaligned_stack_base_register_writes
            .iter()
            .chain(self.retained_stack_base_alignment_transition_writes.iter())
            .find(|tracked_write| tracked_general_register_write_key(&tracked_write.register_write) == register_write_key)
    }
}

fn tracked_general_register_write_key(register_write: &GbaMachineArm7tdmiRecentGeneralRegisterWrite) -> (u64, usize) {
    (register_write.instruction_sequence_number, register_write.register_index)
}

fn tracked_general_register_write_is_misaligned_stack_base_write(tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite) -> bool {
    matches!(tracked_write.register_write.register_index, 11 | 13) && tracked_write.register_write.current_value & 0b11 != 0
}

fn tracked_general_register_write_changes_stack_base_alignment(tracked_write: &GbaMachineArm7tdmiTrackedGeneralRegisterWrite) -> bool {
    matches!(tracked_write.register_write.register_index, 11 | 13)
        && (tracked_write.register_write.previous_value & 0b11) != (tracked_write.register_write.current_value & 0b11)
}

fn tracked_general_register_write_stack_pointer_bank_swap(
    register_index: usize,
    previous_value: u32,
    current_value: u32,
    program_status_register_change: Option<GbaMachineArm7tdmiRecentProgramStatusRegisterChange>,
) -> Option<GbaMachineArm7tdmiTrackedStackPointerBankSwap> {
    if register_index != ARM_STACK_POINTER_REGISTER_INDEX || previous_value == current_value {
        return None;
    }

    let program_status_register_change = program_status_register_change?;
    let previous_privilege_mode = ArmProgramStatusRegister::from_bits(program_status_register_change.previous_program_status_register_bits)
        .try_privilege_mode()
        .ok()?;
    let current_privilege_mode = ArmProgramStatusRegister::from_bits(program_status_register_change.current_program_status_register_bits)
        .try_privilege_mode()
        .ok()?;
    if arm_stack_pointer_bank_slot(previous_privilege_mode) == arm_stack_pointer_bank_slot(current_privilege_mode) {
        return None;
    }

    Some(GbaMachineArm7tdmiTrackedStackPointerBankSwap {
        previous_privilege_mode,
        current_privilege_mode,
    })
}

fn arm_stack_pointer_bank_slot(privilege_mode: ArmPrivilegeMode) -> u8 {
    match privilege_mode {
        ArmPrivilegeMode::User | ArmPrivilegeMode::System | ArmPrivilegeMode::Unrecognized(_) => 0,
        ArmPrivilegeMode::Fiq => 1,
        ArmPrivilegeMode::Irq => 2,
        ArmPrivilegeMode::Supervisor => 3,
        ArmPrivilegeMode::Abort => 4,
        ArmPrivilegeMode::Undefined => 5,
    }
}
