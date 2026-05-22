use crate::{EffectGraphMemoryEffectLayout, EffectInstructionSet};

#[derive(Clone, Copy, Debug, Eq, Ord, PartialEq, PartialOrd, Hash)]
pub struct EffectGraphPreparedEntryKey {
    instruction_set: EffectInstructionSet,
    entry_address: u64,
    executable_region_generation: u64,
}

impl Default for EffectGraphPreparedEntryKey {
    fn default() -> Self {
        Self {
            instruction_set: EffectInstructionSet::new(0),
            entry_address: 0,
            executable_region_generation: 0,
        }
    }
}

impl EffectGraphPreparedEntryKey {
    pub const fn new(
        entry_address: u64,
        instruction_set: EffectInstructionSet,
        executable_region_generation: u64,
    ) -> Self {
        Self {
            instruction_set,
            entry_address,
            executable_region_generation,
        }
    }

    pub const fn instruction_set(self) -> EffectInstructionSet {
        self.instruction_set
    }

    pub const fn entry_address(self) -> u64 {
        self.entry_address
    }

    pub const fn executable_region_generation(self) -> u64 {
        self.executable_region_generation
    }

    pub const fn is_dummy(self) -> bool {
        self.instruction_set.id() == 0 && self.entry_address == 0 && self.executable_region_generation == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedExitKind {
    #[default]
    None,
    StaticFallthrough,
    ConditionalBranch,
    UnconditionalBranch,
    IndirectBranch,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedExitContract {
    kind: EffectGraphPreparedExitKind,
    terminal_instruction_address: u64,
    terminal_opcode_bits: u32,
    fallthrough_program_counter: u64,
    taken_program_counter: u64,
}

impl EffectGraphPreparedExitContract {
    pub const fn none() -> Self {
        Self {
            kind: EffectGraphPreparedExitKind::None,
            terminal_instruction_address: 0,
            terminal_opcode_bits: 0,
            fallthrough_program_counter: 0,
            taken_program_counter: 0,
        }
    }

    pub const fn static_fallthrough(fallthrough_program_counter: u64) -> Self {
        if fallthrough_program_counter == 0 {
            return Self::none();
        }
        Self {
            kind: EffectGraphPreparedExitKind::StaticFallthrough,
            terminal_instruction_address: 0,
            terminal_opcode_bits: 0,
            fallthrough_program_counter,
            taken_program_counter: 0,
        }
    }

    pub const fn conditional_branch(
        terminal_instruction_address: u64,
        terminal_opcode_bits: u32,
        fallthrough_program_counter: u64,
        taken_program_counter: u64,
    ) -> Self {
        if terminal_instruction_address == 0 || terminal_opcode_bits == 0 || fallthrough_program_counter == 0 || taken_program_counter == 0 {
            return Self::none();
        }
        Self {
            kind: EffectGraphPreparedExitKind::ConditionalBranch,
            terminal_instruction_address,
            terminal_opcode_bits,
            fallthrough_program_counter,
            taken_program_counter,
        }
    }

    pub const fn unconditional_branch(
        terminal_instruction_address: u64,
        terminal_opcode_bits: u32,
        taken_program_counter: u64,
    ) -> Self {
        if terminal_instruction_address == 0 || terminal_opcode_bits == 0 || taken_program_counter == 0 {
            return Self::none();
        }
        Self {
            kind: EffectGraphPreparedExitKind::UnconditionalBranch,
            terminal_instruction_address,
            terminal_opcode_bits,
            fallthrough_program_counter: 0,
            taken_program_counter,
        }
    }

    pub const fn indirect_branch(
        terminal_instruction_address: u64,
        terminal_opcode_bits: u32,
    ) -> Self {
        if terminal_instruction_address == 0 || terminal_opcode_bits == 0 {
            return Self::none();
        }
        Self {
            kind: EffectGraphPreparedExitKind::IndirectBranch,
            terminal_instruction_address,
            terminal_opcode_bits,
            fallthrough_program_counter: 0,
            taken_program_counter: 0,
        }
    }

    pub const fn kind(self) -> EffectGraphPreparedExitKind {
        self.kind
    }

    pub const fn terminal_instruction_address(self) -> u64 {
        self.terminal_instruction_address
    }

    pub const fn terminal_opcode_bits(self) -> u32 {
        self.terminal_opcode_bits
    }

    pub const fn fallthrough_program_counter(self) -> u64 {
        self.fallthrough_program_counter
    }

    pub const fn taken_program_counter(self) -> u64 {
        self.taken_program_counter
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedExitKind::None)
    }

    pub const fn is_static_fallthrough(self) -> bool {
        matches!(self.kind, EffectGraphPreparedExitKind::StaticFallthrough)
    }

    pub const fn has_dynamic_exit(self) -> bool {
        matches!(
            self.kind,
            EffectGraphPreparedExitKind::ConditionalBranch | EffectGraphPreparedExitKind::UnconditionalBranch | EffectGraphPreparedExitKind::IndirectBranch
        )
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedRegisterEntryContract {
    entry_key: EffectGraphPreparedEntryKey,
    op_count: u16,
    exit_contract: EffectGraphPreparedExitContract,
}

impl EffectGraphPreparedRegisterEntryContract {
    pub const fn new(
        entry_key: EffectGraphPreparedEntryKey,
        op_count: u16,
    ) -> Self {
        Self::new_with_exit_contract(entry_key, op_count, EffectGraphPreparedExitContract::none())
    }

    pub const fn new_with_exit_contract(
        entry_key: EffectGraphPreparedEntryKey,
        op_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if op_count == 0 {
            return Self {
                entry_key,
                op_count: 0,
                exit_contract: EffectGraphPreparedExitContract::none(),
            };
        }
        Self {
            entry_key,
            op_count,
            exit_contract,
        }
    }

    pub const fn entry_key(self) -> EffectGraphPreparedEntryKey {
        self.entry_key
    }

    pub const fn op_count(self) -> u16 {
        self.op_count
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub const fn is_noop(self) -> bool {
        self.op_count == 0
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedControlEntryKind {
    #[default]
    None,
    TerminalBranch,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedControlEntryContract {
    entry_key: EffectGraphPreparedEntryKey,
    kind: EffectGraphPreparedControlEntryKind,
    instruction_count: u16,
    exit_contract: EffectGraphPreparedExitContract,
}

impl EffectGraphPreparedControlEntryContract {
    pub const fn terminal_branch(
        entry_key: EffectGraphPreparedEntryKey,
        instruction_count: u16,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if instruction_count == 0 || !exit_contract.has_dynamic_exit() {
            return Self {
                entry_key,
                kind: EffectGraphPreparedControlEntryKind::None,
                instruction_count: 0,
                exit_contract: EffectGraphPreparedExitContract::none(),
            };
        }
        Self {
            entry_key,
            kind: EffectGraphPreparedControlEntryKind::TerminalBranch,
            instruction_count,
            exit_contract,
        }
    }

    pub const fn entry_key(self) -> EffectGraphPreparedEntryKey {
        self.entry_key
    }

    pub const fn kind(self) -> EffectGraphPreparedControlEntryKind {
        self.kind
    }

    pub const fn instruction_count(self) -> u16 {
        self.instruction_count
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedControlEntryKind::None) || self.instruction_count == 0
    }
}

impl EffectGraphPreparedControlEntryKind {
    pub const fn from_packed_key(key: u16) -> Self {
        match key {
            1 => Self::TerminalBranch,
            _ => Self::None,
        }
    }

    pub const fn packed_key(self) -> u16 {
        match self {
            Self::None => 0,
            Self::TerminalBranch => 1,
        }
    }

    pub const fn is_noop(self) -> bool {
        matches!(self, Self::None)
    }
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub enum EffectGraphPreparedMemoryEntryKind {
    #[default]
    None,
    BlockMemory,
    DenseMemory,
    DirectMemory,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct EffectGraphPreparedMemoryEntryContract {
    entry_key: EffectGraphPreparedEntryKey,
    kind: EffectGraphPreparedMemoryEntryKind,
    op_count: u16,
    memory_effect_layout: EffectGraphMemoryEffectLayout,
    exit_contract: EffectGraphPreparedExitContract,
}

impl EffectGraphPreparedMemoryEntryContract {
    pub const fn new(
        entry_key: EffectGraphPreparedEntryKey,
        kind: EffectGraphPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
    ) -> Self {
        Self::new_with_exit_contract(entry_key, kind, op_count, memory_effect_layout, EffectGraphPreparedExitContract::none())
    }

    pub const fn new_with_exit_contract(
        entry_key: EffectGraphPreparedEntryKey,
        kind: EffectGraphPreparedMemoryEntryKind,
        op_count: u16,
        memory_effect_layout: EffectGraphMemoryEffectLayout,
        exit_contract: EffectGraphPreparedExitContract,
    ) -> Self {
        if matches!(kind, EffectGraphPreparedMemoryEntryKind::None) || op_count == 0 {
            return Self {
                entry_key,
                kind: EffectGraphPreparedMemoryEntryKind::None,
                op_count: 0,
                memory_effect_layout: EffectGraphMemoryEffectLayout::none(),
                exit_contract: EffectGraphPreparedExitContract::none(),
            };
        }
        Self {
            entry_key,
            kind,
            op_count,
            memory_effect_layout,
            exit_contract,
        }
    }

    pub const fn entry_key(self) -> EffectGraphPreparedEntryKey {
        self.entry_key
    }

    pub const fn kind(self) -> EffectGraphPreparedMemoryEntryKind {
        self.kind
    }

    pub const fn op_count(self) -> u16 {
        self.op_count
    }

    pub const fn memory_effect_layout(self) -> EffectGraphMemoryEffectLayout {
        self.memory_effect_layout
    }

    pub const fn exit_contract(self) -> EffectGraphPreparedExitContract {
        self.exit_contract
    }

    pub const fn is_noop(self) -> bool {
        matches!(self.kind, EffectGraphPreparedMemoryEntryKind::None) || self.op_count == 0
    }
}

impl EffectGraphPreparedMemoryEntryKind {
    pub const fn from_packed_key(key: u16) -> Self {
        match key {
            1 => Self::BlockMemory,
            2 => Self::DenseMemory,
            3 => Self::DirectMemory,
            _ => Self::None,
        }
    }

    pub const fn packed_key(self) -> u16 {
        match self {
            Self::None => 0,
            Self::BlockMemory => 1,
            Self::DenseMemory => 2,
            Self::DirectMemory => 3,
        }
    }

    pub const fn is_noop(self) -> bool {
        matches!(self, Self::None)
    }
}

#[cfg(test)]
mod tests {
    use super::{
        EffectGraphPreparedControlEntryKind, EffectGraphPreparedEntryKey, EffectGraphPreparedExitContract, EffectGraphPreparedExitKind,
        EffectGraphPreparedMemoryEntryKind,
    };
    use crate::{EffectGraphMemoryEffectLayout, EffectInstructionSet};

    #[test]
    fn default_prepared_entry_key_is_dummy() {
        assert!(EffectGraphPreparedEntryKey::default().is_dummy());
    }

    #[test]
    fn prepared_entry_key_orders_by_instruction_set_address_and_generation() {
        let older_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let newer_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 2);
        let later_thumb_key = EffectGraphPreparedEntryKey::new(0x0800_0002, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let arm_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_ARM, 1);

        assert!(arm_key < older_thumb_key);
        assert!(older_thumb_key < later_thumb_key);
        assert!(older_thumb_key < newer_thumb_key);
    }

    #[test]
    fn prepared_register_entry_contract_uses_zero_op_count_as_noop() {
        let entry_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let noop_contract = super::EffectGraphPreparedRegisterEntryContract::new(entry_key, 0);
        let live_contract = super::EffectGraphPreparedRegisterEntryContract::new(entry_key, 3);

        assert!(noop_contract.is_noop());
        assert_eq!(noop_contract.entry_key(), entry_key);
        assert_eq!(noop_contract.op_count(), 0);
        assert!(!live_contract.is_noop());
        assert_eq!(live_contract.op_count(), 3);
    }

    #[test]
    fn prepared_control_entry_contract_uses_zero_instruction_count_as_noop() {
        let entry_key = EffectGraphPreparedEntryKey::new(0x0800_0004, EffectInstructionSet::ARM7TDMI_ARM, 1);
        let exit_contract = EffectGraphPreparedExitContract::conditional_branch(0x0800_0004, 0xBAFF_FFFD, 0x0800_0010, 0x0800_0000);
        let noop_contract = super::EffectGraphPreparedControlEntryContract::terminal_branch(entry_key, 0, exit_contract);
        let live_contract = super::EffectGraphPreparedControlEntryContract::terminal_branch(entry_key, 1, exit_contract);

        assert!(noop_contract.is_noop());
        assert_eq!(noop_contract.entry_key(), entry_key);
        assert_eq!(noop_contract.instruction_count(), 0);
        assert!(!live_contract.is_noop());
        assert_eq!(live_contract.kind(), EffectGraphPreparedControlEntryKind::TerminalBranch);
        assert_eq!(live_contract.instruction_count(), 1);
        assert_eq!(live_contract.exit_contract(), exit_contract);
    }

    #[test]
    fn prepared_control_entry_contract_rejects_non_dynamic_exits() {
        let entry_key = EffectGraphPreparedEntryKey::new(0x0800_0004, EffectInstructionSet::ARM7TDMI_ARM, 1);
        let static_exit = EffectGraphPreparedExitContract::static_fallthrough(0x0800_0010);

        let contract = super::EffectGraphPreparedControlEntryContract::terminal_branch(entry_key, 1, static_exit);

        assert!(contract.is_noop());
        assert_eq!(contract.entry_key(), entry_key);
        assert_eq!(contract.kind(), EffectGraphPreparedControlEntryKind::None);
        assert_eq!(contract.exit_contract(), EffectGraphPreparedExitContract::none());
    }

    #[test]
    fn prepared_exit_contract_uses_zero_as_noop() {
        let none = EffectGraphPreparedExitContract::none();
        let static_exit = EffectGraphPreparedExitContract::static_fallthrough(0x0800_0008);
        let dynamic_exit = EffectGraphPreparedExitContract::conditional_branch(0x0800_0004, 0xD101, 0x0800_0008, 0x0800_0010);
        let unconditional_exit = EffectGraphPreparedExitContract::unconditional_branch(0x0800_0004, 0xE7FC, 0x0800_0000);
        let indirect_exit = EffectGraphPreparedExitContract::indirect_branch(0x0800_0004, 0x4708);

        assert!(none.is_noop());
        assert_eq!(none.kind(), EffectGraphPreparedExitKind::None);
        assert!(static_exit.is_static_fallthrough());
        assert_eq!(static_exit.fallthrough_program_counter(), 0x0800_0008);
        assert!(dynamic_exit.has_dynamic_exit());
        assert_eq!(dynamic_exit.terminal_instruction_address(), 0x0800_0004);
        assert_eq!(dynamic_exit.terminal_opcode_bits(), 0xD101);
        assert_eq!(dynamic_exit.fallthrough_program_counter(), 0x0800_0008);
        assert_eq!(dynamic_exit.taken_program_counter(), 0x0800_0010);
        assert!(unconditional_exit.has_dynamic_exit());
        assert_eq!(unconditional_exit.kind(), EffectGraphPreparedExitKind::UnconditionalBranch);
        assert_eq!(unconditional_exit.fallthrough_program_counter(), 0);
        assert_eq!(unconditional_exit.taken_program_counter(), 0x0800_0000);
        assert!(indirect_exit.has_dynamic_exit());
        assert_eq!(indirect_exit.kind(), EffectGraphPreparedExitKind::IndirectBranch);
        assert_eq!(indirect_exit.terminal_instruction_address(), 0x0800_0004);
        assert_eq!(indirect_exit.terminal_opcode_bits(), 0x4708);
        assert_eq!(indirect_exit.fallthrough_program_counter(), 0);
        assert_eq!(indirect_exit.taken_program_counter(), 0);
    }

    #[test]
    fn prepared_memory_entry_contract_zeroes_noop_payloads() {
        let entry_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let contract = super::EffectGraphPreparedMemoryEntryContract::new(
            entry_key,
            EffectGraphPreparedMemoryEntryKind::None,
            4,
            EffectGraphMemoryEffectLayout::direct_read(1, 2, 4, 0),
        );

        assert!(contract.is_noop());
        assert_eq!(contract.entry_key(), entry_key);
        assert_eq!(contract.op_count(), 0);
        assert_eq!(contract.memory_effect_layout(), EffectGraphMemoryEffectLayout::none());
        assert!(contract.exit_contract().is_noop());
    }

    #[test]
    fn prepared_memory_entry_contract_keeps_effect_payload() {
        let entry_key = EffectGraphPreparedEntryKey::new(0x0800_0000, EffectInstructionSet::ARM7TDMI_THUMB, 1);
        let layout = EffectGraphMemoryEffectLayout::direct_read(1, 2, 4, 0);
        let exit_contract = EffectGraphPreparedExitContract::static_fallthrough(0x0800_0006);
        let contract = super::EffectGraphPreparedMemoryEntryContract::new_with_exit_contract(
            entry_key,
            EffectGraphPreparedMemoryEntryKind::DirectMemory,
            1,
            layout,
            exit_contract,
        );

        assert!(!contract.is_noop());
        assert_eq!(contract.entry_key(), entry_key);
        assert_eq!(contract.kind(), EffectGraphPreparedMemoryEntryKind::DirectMemory);
        assert_eq!(contract.op_count(), 1);
        assert_eq!(contract.memory_effect_layout(), layout);
        assert_eq!(contract.exit_contract(), exit_contract);
    }

    #[test]
    fn zero_prepared_memory_entry_kind_is_noop() {
        assert_eq!(EffectGraphPreparedMemoryEntryKind::default(), EffectGraphPreparedMemoryEntryKind::None);
        assert_eq!(EffectGraphPreparedMemoryEntryKind::from_packed_key(0), EffectGraphPreparedMemoryEntryKind::None);
        assert!(EffectGraphPreparedMemoryEntryKind::None.is_noop());
    }

    #[test]
    fn zero_prepared_control_entry_kind_is_noop() {
        assert_eq!(EffectGraphPreparedControlEntryKind::default(), EffectGraphPreparedControlEntryKind::None);
        assert_eq!(
            EffectGraphPreparedControlEntryKind::from_packed_key(0),
            EffectGraphPreparedControlEntryKind::None
        );
        assert!(EffectGraphPreparedControlEntryKind::None.is_noop());
    }

    #[test]
    fn prepared_memory_entry_kind_round_trips_packed_keys() {
        for entry_kind in [
            EffectGraphPreparedMemoryEntryKind::BlockMemory,
            EffectGraphPreparedMemoryEntryKind::DenseMemory,
            EffectGraphPreparedMemoryEntryKind::DirectMemory,
        ] {
            assert_eq!(EffectGraphPreparedMemoryEntryKind::from_packed_key(entry_kind.packed_key()), entry_kind);
        }
    }

    #[test]
    fn prepared_control_entry_kind_round_trips_packed_keys() {
        assert_eq!(
            EffectGraphPreparedControlEntryKind::from_packed_key(EffectGraphPreparedControlEntryKind::TerminalBranch.packed_key()),
            EffectGraphPreparedControlEntryKind::TerminalBranch
        );
    }
}
