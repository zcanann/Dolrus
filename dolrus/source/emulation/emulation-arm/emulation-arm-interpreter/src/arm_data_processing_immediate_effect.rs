use common_errors::DolrusError;
use emulation_arm_core::{ArmCondition, ArmRegisterFile};

use crate::arm_condition_gate::decode_arm_opcode_condition;
use crate::arm_data_processing_execution_outcome::ArmDataProcessingExecutionOutcome;
use crate::arm_data_processing_immediate_execution::execute_decoded_arm_data_processing_immediate_opcode;
use crate::arm_data_processing_immediate_opcode::{ArmDataProcessingImmediateOpcode, decode_arm_data_processing_immediate_opcode};

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct ArmDataProcessingImmediateEffect {
    condition: ArmCondition,
    opcode: ArmDataProcessingImmediateOpcode,
}

impl ArmDataProcessingImmediateEffect {
    pub fn from_opcode_bits(opcode_bits: u32) -> Option<Self> {
        Some(Self {
            condition: decode_arm_opcode_condition(opcode_bits),
            opcode: decode_arm_data_processing_immediate_opcode(opcode_bits)?,
        })
    }

    pub fn apply(
        self,
        register_file: &mut ArmRegisterFile,
    ) -> Result<ArmDataProcessingExecutionOutcome, DolrusError> {
        execute_decoded_arm_data_processing_immediate_opcode(register_file, self.condition, self.opcode)
    }
}
