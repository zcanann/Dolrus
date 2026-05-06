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
pub(super) enum GbaMachineArm7tdmiExecutableEffectBlockBackend {
    DirectMemoryPlan { op_count: u16 },
    RegisterTape { op_count: u16 },
}

impl GbaMachineArm7tdmiExecutableEffectBlockBackend {
    const fn direct_memory_plan_op_count(self) -> u16 {
        match self {
            Self::DirectMemoryPlan { op_count } => op_count,
            Self::RegisterTape { .. } => 0,
        }
    }

    const fn register_tape_op_count(self) -> u16 {
        match self {
            Self::RegisterTape { op_count } => op_count,
            Self::DirectMemoryPlan { .. } => 0,
        }
    }

    fn with_max_direct_memory_plan_op_count(
        self,
        op_count: u16,
    ) -> Self {
        Self::DirectMemoryPlan {
            op_count: self.direct_memory_plan_op_count().max(op_count),
        }
    }

    fn with_max_register_tape_op_count(
        self,
        op_count: u16,
    ) -> Self {
        Self::RegisterTape {
            op_count: self.register_tape_op_count().max(op_count),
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

    pub(super) fn record_static_direct_memory_plan_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) {
        if op_count == 0 {
            return;
        }
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );
        let backend = GbaMachineArm7tdmiExecutableEffectBlockBackend::DirectMemoryPlan { op_count };
        match self.blocks.binary_search_by(|block| block.key.cmp(&key)) {
            Ok(block_index) => {
                self.blocks[block_index].backend = self.blocks[block_index]
                    .backend
                    .with_max_direct_memory_plan_op_count(op_count);
            }
            Err(block_index) => self
                .blocks
                .insert(block_index, GbaMachineArm7tdmiExecutableEffectBlock::new(key, backend)),
        }
    }

    pub(super) fn record_static_register_tape_run(
        &mut self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
        op_count: u16,
    ) {
        if op_count == 0 {
            return;
        }
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape,
        );
        let backend = GbaMachineArm7tdmiExecutableEffectBlockBackend::RegisterTape { op_count };
        match self.blocks.binary_search_by(|block| block.key.cmp(&key)) {
            Ok(block_index) => {
                self.blocks[block_index].backend = self.blocks[block_index]
                    .backend
                    .with_max_register_tape_op_count(op_count);
            }
            Err(block_index) => self
                .blocks
                .insert(block_index, GbaMachineArm7tdmiExecutableEffectBlock::new(key, backend)),
        }
    }

    pub(super) fn static_direct_memory_plan_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiExecutableEffectBlockKind::DirectMemoryPlan,
        );
        self.blocks
            .binary_search_by(|block| block.key.cmp(&key))
            .ok()
            .map(|block_index| self.blocks[block_index].backend.direct_memory_plan_op_count())
            .unwrap_or_default()
    }

    pub(super) fn static_register_tape_run_op_count(
        &self,
        instruction_address: u32,
        execution_mode: ArmExecutionMode,
    ) -> u16 {
        let key = GbaMachineArm7tdmiExecutableEffectBlockKey::for_static_region(
            instruction_address,
            execution_mode,
            GbaMachineArm7tdmiExecutableEffectBlockKind::RegisterTape,
        );
        self.blocks
            .binary_search_by(|block| block.key.cmp(&key))
            .ok()
            .map(|block_index| self.blocks[block_index].backend.register_tape_op_count())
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
        assert_eq!(table.static_direct_memory_plan_run_op_count(0x0800_0002, ArmExecutionMode::Thumb), 0);
        assert_eq!(table.static_register_tape_run_op_count(0x0800_0002, ArmExecutionMode::Thumb), 0);
    }
}
