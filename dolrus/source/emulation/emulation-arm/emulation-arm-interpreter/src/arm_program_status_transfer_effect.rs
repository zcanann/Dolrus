use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_program_status_transfer_execution::execute_decoded_arm_program_status_transfer_opcode;
use crate::arm_program_status_transfer_execution_outcome::ArmProgramStatusTransferExecutionOutcome;
use crate::arm_program_status_transfer_opcode::{ArmProgramStatusTransferOpcode, decode_arm_program_status_transfer_opcode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmProgramStatusTransferEffect {
    condition: ArmCondition,
    opcode: ArmProgramStatusTransferOpcode,
}

impl ArmProgramStatusTransferEffect {
    pub fn from_opcode_bits(opcode_bits: u32) -> Option<Self> {
        Some(Self {
            condition: decode_arm_opcode_condition(opcode_bits),
            opcode: decode_arm_program_status_transfer_opcode(opcode_bits)?,
        })
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ArmProgramStatusTransferExecutionOutcome, DolrusError> {
        execute_decoded_arm_program_status_transfer_opcode(register_file, self.condition, self.opcode)
    }
}
