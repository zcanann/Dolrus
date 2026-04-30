use emulation_arm_arm7tdmi::Arm7tdmiMemoryAccessWidth;
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_memory::GbaMemoryMap;

const GBA_ARM7TDMI_PREFETCHED_FUTURE_OPCODE_COUNT: usize = 2;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum GbaMachineArm7tdmiPrefetchMaterializationKind {
    AddressOnly,
    Materialized,
    VisibleRom,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum GbaMachineArm7tdmiPrefetchedOpcodeState {
    AddressOnly,
    Materialized(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiPrefetchedOpcode {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    cached_opcode_state: GbaMachineArm7tdmiPrefetchedOpcodeState,
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
struct GbaMachineArm7tdmiPrefetchRomLoadedCache {
    cartridge_rom_loaded: Option<bool>,
}

impl GbaMachineArm7tdmiPrefetchRomLoadedCache {
    const fn from_current_prefetched_opcode(current_prefetched_opcode: GbaMachineArm7tdmiPrefetchedOpcode) -> Self {
        if matches!(
            current_prefetched_opcode.cached_opcode_state,
            GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly
        ) && is_visible_rom_prefetch_address(current_prefetched_opcode.instruction_address)
        {
            return Self {
                cartridge_rom_loaded: Some(true),
            };
        }

        Self { cartridge_rom_loaded: None }
    }

    fn cartridge_rom_loaded(
        &mut self,
        memory_map: &GbaMemoryMap,
    ) -> bool {
        match self.cartridge_rom_loaded {
            Some(cartridge_rom_loaded) => cartridge_rom_loaded,
            None => {
                let cartridge_rom_loaded = memory_map.cartridge_rom_loaded();
                self.cartridge_rom_loaded = Some(cartridge_rom_loaded);
                cartridge_rom_loaded
            }
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSequentialFetchQueue {
    prefetched_future_opcodes: [Option<GbaMachineArm7tdmiPrefetchedOpcode>; GBA_ARM7TDMI_PREFETCHED_FUTURE_OPCODE_COUNT],
}

impl Default for GbaMachineArm7tdmiSequentialFetchQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaMachineArm7tdmiSequentialFetchQueue {
    pub(super) const fn new() -> Self {
        Self {
            prefetched_future_opcodes: [None; GBA_ARM7TDMI_PREFETCHED_FUTURE_OPCODE_COUNT],
        }
    }

    pub(super) fn clear(&mut self) {
        self.prefetched_future_opcodes = [None; GBA_ARM7TDMI_PREFETCHED_FUTURE_OPCODE_COUNT];
    }

    pub(super) const fn is_empty(&self) -> bool {
        self.prefetched_future_opcodes[0].is_none() && self.prefetched_future_opcodes[1].is_none()
    }

    pub(super) fn prime_prefetched_future_window(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) {
        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let next_instruction_address = instruction_address.wrapping_add(instruction_width_bytes);
        let trailing_instruction_address = next_instruction_address.wrapping_add(instruction_width_bytes);
        let mut rom_loaded_cache = GbaMachineArm7tdmiPrefetchRomLoadedCache::default();
        self.prefetched_future_opcodes = [
            prefetched_opcode_for_address(memory_map, execution_mode, next_instruction_address, &mut rom_loaded_cache),
            prefetched_opcode_for_address(memory_map, execution_mode, trailing_instruction_address, &mut rom_loaded_cache),
        ];
    }

    pub(super) fn current_prefetched_opcode(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Option<GbaMachineArm7tdmiPrefetchedOpcodeState> {
        let Some(prefetched_opcode) = self.prefetched_future_opcodes[0] else {
            return None;
        };
        if prefetched_opcode.execution_mode != execution_mode || prefetched_opcode.instruction_address != instruction_address {
            return None;
        }

        Some(prefetched_opcode.cached_opcode_state)
    }

    pub(super) fn advance_after_sequential_execution(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) {
        let Some(current_prefetched_opcode) = self.prefetched_future_opcodes[0] else {
            return;
        };
        if current_prefetched_opcode.execution_mode != execution_mode || current_prefetched_opcode.instruction_address != instruction_address {
            return;
        }

        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let trailing_instruction_address = instruction_address.wrapping_add(instruction_width_bytes.wrapping_mul(2));
        let mut rom_loaded_cache = GbaMachineArm7tdmiPrefetchRomLoadedCache::from_current_prefetched_opcode(current_prefetched_opcode);
        self.prefetched_future_opcodes[0] = self.prefetched_future_opcodes[1];
        self.prefetched_future_opcodes[1] = prefetched_opcode_for_address(memory_map, execution_mode, trailing_instruction_address, &mut rom_loaded_cache);
    }
}

fn prefetched_opcode_for_address(
    memory_map: &mut GbaMemoryMap,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    rom_loaded_cache: &mut GbaMachineArm7tdmiPrefetchRomLoadedCache,
) -> Option<GbaMachineArm7tdmiPrefetchedOpcode> {
    let cached_opcode_state = match prefetch_materialization_kind(memory_map, instruction_address, rom_loaded_cache) {
        GbaMachineArm7tdmiPrefetchMaterializationKind::AddressOnly => GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly,
        GbaMachineArm7tdmiPrefetchMaterializationKind::Materialized => {
            let access_width = match execution_mode {
                ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
                ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
            };
            GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(
                memory_map
                    .load_sequential_fetch_opcode_bits(instruction_address, access_width)
                    .ok()?,
            )
        }
        GbaMachineArm7tdmiPrefetchMaterializationKind::VisibleRom => GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly,
    };

    Some(GbaMachineArm7tdmiPrefetchedOpcode {
        execution_mode,
        instruction_address,
        cached_opcode_state,
    })
}

fn prefetch_materialization_kind(
    memory_map: &GbaMemoryMap,
    instruction_address: u32,
    rom_loaded_cache: &mut GbaMachineArm7tdmiPrefetchRomLoadedCache,
) -> GbaMachineArm7tdmiPrefetchMaterializationKind {
    match instruction_region_index(instruction_address) {
        0x00 => GbaMachineArm7tdmiPrefetchMaterializationKind::AddressOnly,
        0x08..=0x0C if rom_loaded_cache.cartridge_rom_loaded(memory_map) => GbaMachineArm7tdmiPrefetchMaterializationKind::VisibleRom,
        _ => GbaMachineArm7tdmiPrefetchMaterializationKind::Materialized,
    }
}

const fn is_visible_rom_prefetch_address(instruction_address: u32) -> bool {
    matches!(instruction_region_index(instruction_address), 0x08..=0x0C)
}

const fn instruction_region_index(instruction_address: u32) -> u32 {
    instruction_address >> 24
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_memory::GbaMemoryMap;

    use super::{GbaMachineArm7tdmiPrefetchedOpcodeState, GbaMachineArm7tdmiSequentialFetchQueue};

    #[test]
    fn priming_the_thumb_future_window_caches_the_next_two_instructions() {
        const FIRST_THUMB_ADDRESS: u32 = 0x0200_0000;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS, 0x1111);
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS + 2, 0x2222);
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS + 4, 0x3333);

        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.prime_prefetched_future_window(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(0x2222))
        );
        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 4),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(0x3333))
        );
    }

    #[test]
    fn priming_the_arm_future_window_caches_the_next_two_instructions() {
        const FIRST_ARM_ADDRESS: u32 = 0x0200_0100;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        write_word(&mut memory_map, FIRST_ARM_ADDRESS, 0x1111_1111);
        write_word(&mut memory_map, FIRST_ARM_ADDRESS + 4, 0x2222_2222);
        write_word(&mut memory_map, FIRST_ARM_ADDRESS + 8, 0x3333_3333);

        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.prime_prefetched_future_window(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 4),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(0x2222_2222))
        );
        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 4);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 8),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(0x3333_3333))
        );
    }

    #[test]
    fn priming_the_common_rom_future_window_tracks_addresses_without_caching_opcode_bits() {
        const FIRST_THUMB_ADDRESS: u32 = 0x0800_0000;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut rom_bytes = vec![0; 0xC0];
        rom_bytes[0x00..0x08].copy_from_slice(&[0x11, 0x11, 0x22, 0x22, 0x33, 0x33, 0x44, 0x44]);
        memory_map.load_cartridge_rom_bytes(&rom_bytes).unwrap();

        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.prime_prefetched_future_window(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly)
        );
        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2);
        assert_eq!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 4),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::AddressOnly)
        );
    }

    #[test]
    fn priming_the_unloaded_rom_future_window_materializes_opcode_bits() {
        const FIRST_THUMB_ADDRESS: u32 = 0x0800_0000;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.prime_prefetched_future_window(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS);

        assert!(matches!(
            sequential_fetch_queue.current_prefetched_opcode(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2),
            Some(GbaMachineArm7tdmiPrefetchedOpcodeState::Materialized(_))
        ));
    }

    fn write_halfword(
        memory_map: &mut GbaMemoryMap,
        address: u32,
        value: u16,
    ) {
        memory_map.write_u8(address, value as u8).unwrap();
        memory_map.write_u8(address + 1, (value >> 8) as u8).unwrap();
    }

    fn write_word(
        memory_map: &mut GbaMemoryMap,
        address: u32,
        value: u32,
    ) {
        memory_map.write_u8(address, value as u8).unwrap();
        memory_map.write_u8(address + 1, (value >> 8) as u8).unwrap();
        memory_map.write_u8(address + 2, (value >> 16) as u8).unwrap();
        memory_map.write_u8(address + 3, (value >> 24) as u8).unwrap();
    }
}
