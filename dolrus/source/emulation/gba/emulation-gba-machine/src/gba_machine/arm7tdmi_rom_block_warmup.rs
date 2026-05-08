use emulation_arm_core::ArmExecutionMode;

pub(super) const GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT: usize = 64;
const GBA_ARM7TDMI_MAX_ROM_BLOCK_WARMUP_OP_COUNT: usize = 128;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupCandidate {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    max_instruction_count: u16,
    effect_instruction_count: u16,
    has_memory_effect: bool,
    starts_at_memory_effect: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupOutcome {
    warmed: bool,
    direct_safe_memory_plan_run_op_count: u16,
}

impl GbaMachineArm7tdmiRomBlockWarmupOutcome {
    pub(super) const fn success(direct_safe_memory_plan_run_op_count: u16) -> Self {
        Self {
            warmed: true,
            direct_safe_memory_plan_run_op_count,
        }
    }

    pub const fn warmed(self) -> bool {
        self.warmed
    }

    pub const fn direct_safe_memory_plan_run_op_count(self) -> u16 {
        self.direct_safe_memory_plan_run_op_count
    }
}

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
            has_memory_effect: false,
            starts_at_memory_effect: false,
        }
    }

    pub const fn with_memory_effect(mut self) -> Self {
        self.has_memory_effect = true;
        self
    }

    pub const fn with_memory_effect_start(mut self) -> Self {
        self.has_memory_effect = true;
        self.starts_at_memory_effect = true;
        self
    }

    pub const fn instruction_address(self) -> u32 {
        self.instruction_address
    }

    pub const fn execution_mode(self) -> ArmExecutionMode {
        self.execution_mode
    }

    pub const fn max_instruction_count(self) -> u16 {
        self.max_instruction_count
    }

    pub const fn effect_instruction_count(self) -> u16 {
        self.effect_instruction_count
    }

    pub const fn has_memory_effect(self) -> bool {
        self.has_memory_effect
    }

    pub const fn starts_at_memory_effect(self) -> bool {
        self.starts_at_memory_effect
    }

    pub(super) fn compile_op_limit(self) -> usize {
        usize::from(self.max_instruction_count)
    }
}
