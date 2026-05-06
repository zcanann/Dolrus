use emulation_arm_core::ArmExecutionMode;

pub(super) const GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION: u32 = 0;

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockKey {
    execution_mode_key: u8,
    instruction_address: u32,
    executable_region_generation: u32,
    backend_kind_key: u8,
}

impl GbaMachineArm7tdmiExecutableEffectBlockKey {
    pub(super) const fn new(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        executable_region_generation: u32,
        backend_kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    ) -> Self {
        Self {
            execution_mode_key: execution_mode_key(execution_mode),
            instruction_address,
            executable_region_generation,
            backend_kind_key: backend_kind.key(),
        }
    }

    pub(super) const fn for_static_region(
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        backend_kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    ) -> Self {
        Self::new(
            instruction_address,
            execution_mode,
            GBA_ARM7TDMI_STATIC_EXECUTABLE_REGION_GENERATION,
            backend_kind,
        )
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiExecutableEffectBlockKind {
    DirectMemoryPlan,
    RegisterTape,
}

impl GbaMachineArm7tdmiExecutableEffectBlockKind {
    const fn key(self) -> u8 {
        match self {
            Self::DirectMemoryPlan => 0,
            Self::RegisterTape => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockRun {
    kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    op_count: u16,
}

impl GbaMachineArm7tdmiExecutableEffectBlockRun {
    pub(super) const fn new(
        kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
        op_count: u16,
    ) -> Option<Self> {
        if op_count == 0 { None } else { Some(Self { kind, op_count }) }
    }

    pub(super) const fn direct_memory_plan(op_count: u16) -> Option<Self> {
        Self::new(GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan, op_count)
    }

    pub(super) const fn register_tape(op_count: u16) -> Option<Self> {
        Self::new(GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape, op_count)
    }

    pub(super) const fn kind(self) -> GbaMachineArm7tdmiExecutableEffectBlockKind {
        self.kind
    }

    pub(super) const fn op_count(self) -> u16 {
        self.op_count
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
    direct_memory_plan: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
    runtime_safe_op_count: u16,
}

impl GbaMachineArm7tdmiActiveTailExecutableEffectBlockRuns {
    pub(super) const fn new(
        direct_memory_plan: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
        register_tape: Option<GbaMachineArm7tdmiExecutableEffectBlockRun>,
        runtime_safe_op_count: u16,
    ) -> Self {
        Self {
            direct_memory_plan,
            register_tape,
            runtime_safe_op_count,
        }
    }

    pub(super) const fn direct_memory_plan(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        self.direct_memory_plan
    }

    pub(super) const fn register_tape(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        self.register_tape
    }

    pub(super) const fn runtime_safe_op_count(self) -> u16 {
        self.runtime_safe_op_count
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum GbaMachineArm7tdmiExecutableEffectBlockBackend {
    DirectMemoryPlan { op_count: u16 },
    RegisterTape { op_count: u16 },
}

impl GbaMachineArm7tdmiExecutableEffectBlockBackend {
    const fn kind(self) -> GbaMachineArm7tdmiExecutableEffectBlockKind {
        match self {
            Self::DirectMemoryPlan { .. } => GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
            Self::RegisterTape { .. } => GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape,
        }
    }

    const fn op_count(self) -> u16 {
        match self {
            Self::DirectMemoryPlan { op_count } => op_count,
            Self::RegisterTape { op_count } => op_count,
        }
    }

    const fn run(self) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        GbaMachineArm7tdmiExecutableEffectBlockRun::new(self.kind(), self.op_count())
    }

    fn with_max_op_count(
        self,
        op_count: u16,
    ) -> Self {
        match self {
            Self::DirectMemoryPlan { op_count: existing_op_count } => Self::DirectMemoryPlan {
                op_count: existing_op_count.max(op_count),
            },
            Self::RegisterTape { op_count: existing_op_count } => Self::RegisterTape {
                op_count: existing_op_count.max(op_count),
            },
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiExecutableEffectBlock {
    key: GbaMachineArm7tdmiExecutableEffectBlockKey,
    backend: GbaMachineArm7tdmiExecutableEffectBlockBackend,
}

impl GbaMachineArm7tdmiExecutableEffectBlock {
    const fn new(
        key: GbaMachineArm7tdmiExecutableEffectBlockKey,
        backend: GbaMachineArm7tdmiExecutableEffectBlockBackend,
    ) -> Self {
        Self { key, backend }
    }
}

#[derive(Debug, Default)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockTable {
    blocks: Vec<GbaMachineArm7tdmiExecutableEffectBlock>,
}

impl GbaMachineArm7tdmiExecutableEffectBlockTable {
    pub(super) fn clear(&mut self) {
        self.blocks.clear();
    }

    pub(super) fn record_static_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        run: GbaMachineArm7tdmiExecutableEffectBlockRun,
    ) {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode, run.kind());
        let backend = match run.kind() {
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan => {
                GbaMachineArm7tdmiExecutableEffectBlockBackend::DirectMemoryPlan { op_count: run.op_count() }
            }
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape => {
                GbaMachineArm7tdmiExecutableEffectBlockBackend::RegisterTape { op_count: run.op_count() }
            }
        };
        match self.blocks.binary_search_by(|block| block.key.cmp(&key)) {
            Ok(block_index) => {
                self.blocks[block_index].backend = self.blocks[block_index]
                    .backend
                    .with_max_op_count(run.op_count());
            }
            Err(block_index) => self
                .blocks
                .insert(block_index, GbaMachineArm7tdmiExecutableEffectBlock::new(key, backend)),
        }
    }

    pub(super) fn record_static_direct_memory_plan_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) {
        if let Some(run) = GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(op_count) {
            self.record_static_run(instruction_address, execution_mode, run);
        }
    }

    pub(super) fn record_static_register_tape_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) {
        if let Some(run) = GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(op_count) {
            self.record_static_run(instruction_address, execution_mode, run);
        }
    }

    pub(super) fn static_run(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    ) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode, kind);
        self.blocks
            .binary_search_by(|block| block.key.cmp(&key))
            .ok()
            .and_then(|block_index| self.blocks[block_index].backend.run())
    }

    pub(super) fn static_direct_memory_plan_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.static_run(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        )
        .map(GbaMachineArm7tdmiExecutableEffectBlockRun::op_count)
        .unwrap_or_default()
    }

    pub(super) fn static_register_tape_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        self.static_run(instruction_address, execution_mode, GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape)
            .map(GbaMachineArm7tdmiExecutableEffectBlockRun::op_count)
            .unwrap_or_default()
    }
}

const fn execution_mode_key(execution_mode: ArmExecutionMode) -> u8 {
    match execution_mode {
        ArmExecutionMode::Arm => 0,
        ArmExecutionMode::Thumb => 1,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn executable_effect_block_key_orders_by_mode_address_and_generation() {
        let older_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(
            0x0200_0000,
            ArmExecutionMode::Thumb,
            1,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );
        let newer_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(
            0x0200_0000,
            ArmExecutionMode::Thumb,
            2,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );
        let later_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(
            0x0200_0002,
            ArmExecutionMode::Thumb,
            1,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );
        let register_thumb_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(
            0x0200_0000,
            ArmExecutionMode::Thumb,
            1,
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape,
        );
        let arm_key = GbaMachineArm7tdmiExecutableEffectBlockKey::new(
            0x0200_0000,
            ArmExecutionMode::Arm,
            1,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );

        assert!(arm_key < older_thumb_key);
        assert!(older_thumb_key < later_thumb_key);
        assert!(older_thumb_key < newer_thumb_key);
        assert!(older_thumb_key < register_thumb_key);
    }

    #[test]
    fn executable_effect_block_table_keeps_largest_static_runs_by_backend() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_direct_memory_plan_run(0x0800_0000, ArmExecutionMode::Thumb, 2);
        table.record_static_direct_memory_plan_run(0x0800_0000, ArmExecutionMode::Thumb, 4);
        table.record_static_direct_memory_plan_run(0x0800_0000, ArmExecutionMode::Thumb, 3);
        table.record_static_register_tape_run(0x0800_0000, ArmExecutionMode::Thumb, 1);
        table.record_static_register_tape_run(0x0800_0000, ArmExecutionMode::Thumb, 5);
        table.record_static_register_tape_run(0x0800_0000, ArmExecutionMode::Thumb, 2);

        assert_eq!(table.static_direct_memory_plan_run_op_count(0x0800_0000, ArmExecutionMode::Thumb), 4);
        assert_eq!(table.static_register_tape_run_op_count(0x0800_0000, ArmExecutionMode::Thumb), 5);
        assert_eq!(
            table.static_run(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
            ),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(4)
        );
        assert_eq!(
            table.static_run(0x0800_0000, ArmExecutionMode::Thumb, GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape,),
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(5)
        );
        assert_eq!(table.static_direct_memory_plan_run_op_count(0x0800_0002, ArmExecutionMode::Thumb), 0);
        assert_eq!(table.static_register_tape_run_op_count(0x0800_0002, ArmExecutionMode::Thumb), 0);
    }
}
