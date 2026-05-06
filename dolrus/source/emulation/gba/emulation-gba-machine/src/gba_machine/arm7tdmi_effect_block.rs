use common_types::{Arena, ArenaHandle};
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

impl Default for GbaMachineArm7tdmiExecutableEffectBlockBackend {
    fn default() -> Self {
        Self::DirectMemoryPlan { op_count: 0 }
    }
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

#[derive(Debug, Default)]
pub(super) struct GbaMachineArm7tdmiExecutableEffectBlockTable {
    keys: Vec<GbaMachineArm7tdmiExecutableEffectBlockKey>,
    backend_handles: Vec<ArenaHandle>,
    backend_arena: Arena<GbaMachineArm7tdmiExecutableEffectBlockBackend>,
}

impl GbaMachineArm7tdmiExecutableEffectBlockTable {
    pub(super) fn clear(&mut self) {
        self.keys.clear();
        self.backend_handles.clear();
        self.backend_arena.reset();
    }

    pub(super) fn reserve_static_run_capacity(
        &mut self,
        additional_run_count: usize,
    ) {
        self.keys.reserve(additional_run_count);
        self.backend_handles.reserve(additional_run_count);
        self.backend_arena.ensure_min_capacity(
            self.backend_handles
                .len()
                .saturating_add(additional_run_count)
                .saturating_add(1),
        );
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
        match self.keys.binary_search(&key) {
            Ok(block_index) => {
                let backend = self.backend_arena.get_mut(self.backend_handles[block_index]);
                *backend = backend.with_max_op_count(run.op_count());
            }
            Err(block_index) => {
                let backend_handle = self.backend_arena.insert(backend);
                self.keys.insert(block_index, key);
                self.backend_handles.insert(block_index, backend_handle);
            }
        }
    }

    pub(super) fn static_run(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        kind: GbaMachineArm7tdmiExecutableEffectBlockKind,
    ) -> Option<GbaMachineArm7tdmiExecutableEffectBlockRun> {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(instruction_address, execution_mode, kind);
        self.keys
            .binary_search(&key)
            .ok()
            .and_then(|block_index| self.backend_handles.get(block_index))
            .and_then(|backend_handle| self.backend_arena.get(*backend_handle).run())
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

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(4).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(1).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(5).unwrap(),
        );
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::register_tape(2).unwrap(),
        );

        assert_eq!(table.keys.len(), table.backend_handles.len());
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
        assert_eq!(
            table.static_run(
                0x0800_0002,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
            ),
            None
        );
        assert_eq!(
            table.static_run(0x0800_0002, ArmExecutionMode::Thumb, GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape),
            None
        );
    }

    #[test]
    fn executable_effect_block_table_recycles_backend_storage_on_clear() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(2).unwrap(),
        );
        let backend_capacity = table.backend_arena.capacity();

        table.clear();
        table.record_static_run(
            0x0800_0000,
            ArmExecutionMode::Thumb,
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3).unwrap(),
        );

        assert_eq!(table.backend_arena.capacity(), backend_capacity);
        assert_eq!(
            table.static_run(
                0x0800_0000,
                ArmExecutionMode::Thumb,
                GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
            ),
            GbaMachineArm7tdmiExecutableEffectBlockRun::direct_memory_plan(3)
        );
    }

    #[test]
    fn executable_effect_block_table_reserves_key_handle_and_backend_storage_together() {
        let mut table = GbaMachineArm7tdmiExecutableEffectBlockTable::default();

        table.reserve_static_run_capacity(4);

        assert!(table.keys.capacity() >= 4);
        assert!(table.backend_handles.capacity() >= 4);
        assert!(table.backend_arena.capacity() >= 5);
    }
}
