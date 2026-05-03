use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_multiply_execution::execute_decoded_arm_multiply_opcode;
use crate::arm_multiply_execution_outcome::ArmMultiplyExecutionOutcome;
use crate::arm_multiply_opcode::{ArmMultiplyOpcode, decode_arm_multiply_opcode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmMultiplyEffect {
    condition: ArmCondition,
    opcode: ArmMultiplyOpcode,
}

impl ArmMultiplyEffect {
    pub fn from_opcode_bits(opcode_bits: u32) -> Option<Self> {
        Some(Self {
            condition: decode_arm_opcode_condition(opcode_bits),
            opcode: decode_arm_multiply_opcode(opcode_bits)?,
        })
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ArmMultiplyExecutionOutcome, DolrusError> {
        execute_decoded_arm_multiply_opcode(register_file, self.condition, self.opcode)
    }
}
