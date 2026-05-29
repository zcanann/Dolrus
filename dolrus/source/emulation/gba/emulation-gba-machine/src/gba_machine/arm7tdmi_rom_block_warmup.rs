use super::arm7tdmi_effect_block::{GbaMachineArm7tdmiPreparedBlockMemoryEntryImport, GbaMachineArm7tdmiPreparedRegisterEntryImport};
use emulation_arm_core::ArmExecutionMode;

pub(super) const GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT: usize = 64;
#[allow(dead_code)]
const GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT: usize = 128;

#[allow(dead_code)]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiRomBlockWarmupCandidate {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    max_instruction_count: u16,
    effect_instruction_count: u16,
    starts_at_memory_effect: bool,
}

#[allow(dead_code)]
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub(crate) struct GbaMachineArm7tdmiRomBlockWarmupOutcome {
    warmed: bool,
    direct_safe_memory_plan_run_op_count: u16,
    prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
    prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
}

#[allow(dead_code)]
impl GbaMachineArm7tdmiRomBlockWarmupOutcome {
    pub(super) fn success(
        direct_safe_memory_plan_run_op_count: u16,
        prepared_register_entry_imports: Vec<GbaMachineArm7tdmiPreparedRegisterEntryImport>,
        prepared_block_memory_entry_imports: Vec<GbaMachineArm7tdmiPreparedBlockMemoryEntryImport>,
    ) -> Self {
        Self {
            warmed: true,
            direct_safe_memory_plan_run_op_count,
            prepared_register_entry_imports,
            prepared_block_memory_entry_imports,
        }
    }

    pub const fn warmed(&self) -> bool {
        self.warmed
    }

    pub const fn direct_safe_memory_plan_run_op_count(&self) -> u16 {
        self.direct_safe_memory_plan_run_op_count
    }

    pub fn prepared_register_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedRegisterEntryImport] {
        &self.prepared_register_entry_imports
    }

    pub fn prepared_block_memory_entry_imports(&self) -> &[GbaMachineArm7tdmiPreparedBlockMemoryEntryImport] {
        &self.prepared_block_memory_entry_imports
    }
}

#[allow(dead_code)]
impl GbaMachineArm7tdmiRomBlockWarmupCandidate {
    pub const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        max_instruction_count: u16,
    ) -> Self {
        let effect_instruction_count = if max_instruction_count == 0 {
            1
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT as u16
        } else {
            max_instruction_count
        };
        let max_instruction_count = if max_instruction_count < GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT as u16
        } else {
            max_instruction_count
        };
        Self {
            instruction_address,
            execution_mode,
            max_instruction_count,
            effect_instruction_count,
            starts_at_memory_effect: false,
        }
    }

    pub const fn with_memory_effect_start(mut self) -> Self {
        self.starts_at_memory_effect = true;
        self
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn effect_instruction_count(self) -> u16 {
        self.effect_instruction_count
    }

    pub const fn starts_at_memory_effect(self) -> bool {
        self.starts_at_memory_effect
    }

    pub(super) fn compile_op_limit(self) -> usize {
        usize::from(self.max_instruction_count)
    }
}
