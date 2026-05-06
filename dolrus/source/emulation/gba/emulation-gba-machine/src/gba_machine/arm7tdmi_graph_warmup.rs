use emulation_arm_core::ArmExecutionMode;

pub(super) const GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT: usize = 16;
const GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT: usize = 64;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupCandidate {
    instruction_address: u32,
    execution_mode: ArmExecutionMode,
    max_instruction_count: u16,
    effect_instruction_count: u16,
    starts_at_memory_effect: bool,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiRomBlockWarmupOutcome {
    warmed: bool,
    direct_safe_memory_plan_run_op_count: u16,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct GbaMachineArm7tdmiGraphWarmupProbe {
    cached_block_present: bool,
    runtime_safe_active_tail_op_count: u16,
    direct_safe_memory_plan_run_op_count: u16,
    graph_runtime_safe_run_op_count: u16,
    graph_memory_tail_direct_safe_run_op_count: u16,
    recorded_graph_memory_tail_direct_safe_run_op_count: u16,
}

impl GbaMachineArm7tdmiGraphWarmupProbe {
    pub(super) const fn from_cached_block(
        runtime_safe_active_tail_op_count: u16,
        direct_safe_memory_plan_run_op_count: u16,
        graph_runtime_safe_run_op_count: u16,
        graph_memory_tail_direct_safe_run_op_count: u16,
        recorded_graph_memory_tail_direct_safe_run_op_count: u16,
    ) -> Self {
        Self {
            cached_block_present: true,
            runtime_safe_active_tail_op_count,
            direct_safe_memory_plan_run_op_count,
            graph_runtime_safe_run_op_count,
            graph_memory_tail_direct_safe_run_op_count,
            recorded_graph_memory_tail_direct_safe_run_op_count,
        }
    }

    pub(super) const fn with_recorded_graph_memory_tail_direct_safe_run_op_count(recorded_graph_memory_tail_direct_safe_run_op_count: u16) -> Self {
        Self {
            recorded_graph_memory_tail_direct_safe_run_op_count,
            ..Self::empty()
        }
    }

    const fn empty() -> Self {
        Self {
            cached_block_present: false,
            runtime_safe_active_tail_op_count: 0,
            direct_safe_memory_plan_run_op_count: 0,
            graph_runtime_safe_run_op_count: 0,
            graph_memory_tail_direct_safe_run_op_count: 0,
            recorded_graph_memory_tail_direct_safe_run_op_count: 0,
        }
    }

    pub const fn cached_block_present(self) -> bool {
        self.cached_block_present
    }

    pub const fn runtime_safe_active_tail_op_count(self) -> u16 {
        self.runtime_safe_active_tail_op_count
    }

    pub const fn direct_safe_memory_plan_run_op_count(self) -> u16 {
        self.direct_safe_memory_plan_run_op_count
    }

    pub const fn graph_runtime_safe_run_op_count(self) -> u16 {
        self.graph_runtime_safe_run_op_count
    }

    pub const fn graph_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.graph_memory_tail_direct_safe_run_op_count
    }

    pub const fn recorded_graph_memory_tail_direct_safe_run_op_count(self) -> u16 {
        self.recorded_graph_memory_tail_direct_safe_run_op_count
    }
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
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16
        } else {
            max_instruction_count
        };
        let max_instruction_count = if max_instruction_count < GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_CONSERVATIVE_BLOCK_OP_COUNT as u16
        } else if max_instruction_count > GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16 {
            GBA_ARM7TDMI_MAX_GRAPH_WARMUP_BLOCK_OP_COUNT as u16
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

    pub const fn max_instruction_count(self) -> u16 {
        self.max_instruction_count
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
