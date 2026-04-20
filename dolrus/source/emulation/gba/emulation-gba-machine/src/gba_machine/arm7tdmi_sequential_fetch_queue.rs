use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};
use emulation_arm_core::ArmExecutionMode;
use emulation_gba_memory::GbaMemoryMap;

const GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH: usize = 3;
const GBA_BIOS_END_ADDRESS: u32 = 0x0000_3FFF;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct GbaMachineArm7tdmiSequentialFetchQueueEntry {
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
    opcode_bits: u32,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) struct GbaMachineArm7tdmiSequentialFetchQueue {
    entries: [Option<GbaMachineArm7tdmiSequentialFetchQueueEntry>; GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH],
}

impl Default for GbaMachineArm7tdmiSequentialFetchQueue {
    fn default() -> Self {
        Self::new()
    }
}

impl GbaMachineArm7tdmiSequentialFetchQueue {
    pub(super) const fn new() -> Self {
        Self {
            entries: [None; GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH],
        }
    }

    pub(super) fn clear(&mut self) {
        self.entries = [None; GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH];
    }

    pub(super) fn ensure_primed(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) {
        if self
            .current_opcode_bits(execution_mode, instruction_address)
            .is_some()
        {
            return;
        }

        self.refill(memory_map, execution_mode, instruction_address);
    }

    pub(super) fn current_opcode_bits(
        &self,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) -> Option<u32> {
        let Some(current_entry) = self.entries[0] else {
            return None;
        };
        if current_entry.execution_mode != execution_mode || current_entry.instruction_address != instruction_address {
            return None;
        }

        Some(current_entry.opcode_bits)
    }

    pub(super) fn refill(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) {
        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        for queue_index in 0..GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH {
            let queued_instruction_address = instruction_address.wrapping_add(instruction_width_bytes.wrapping_mul(queue_index as u32));
            self.entries[queue_index] = load_sequential_fetch_queue_entry(memory_map, execution_mode, queued_instruction_address);
        }
    }

    pub(super) fn advance_after_sequential_execution(
        &mut self,
        memory_map: &mut GbaMemoryMap,
        execution_mode: ArmExecutionMode,
        instruction_address: u32,
    ) {
        if self
            .current_opcode_bits(execution_mode, instruction_address)
            .is_none()
        {
            self.clear();
            return;
        }

        self.entries[0] = self.entries[1];
        self.entries[1] = self.entries[2];
        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let trailing_instruction_address =
            instruction_address.wrapping_add(instruction_width_bytes.wrapping_mul(GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH as u32));
        self.entries[GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH - 1] =
            load_sequential_fetch_queue_entry(memory_map, execution_mode, trailing_instruction_address);
    }
}

fn load_sequential_fetch_queue_entry(
    memory_map: &mut GbaMemoryMap,
    execution_mode: ArmExecutionMode,
    instruction_address: u32,
) -> Option<GbaMachineArm7tdmiSequentialFetchQueueEntry> {
    let access_width = match execution_mode {
        ArmExecutionMode::Arm => Arm7tdmiMemoryAccessWidth::Word,
        ArmExecutionMode::Thumb => Arm7tdmiMemoryAccessWidth::Halfword,
    };
    let opcode_bits = if is_bios_address(instruction_address) {
        memory_map
            .load_cpu_visible_bios_value(instruction_address, access_width, true)
            .ok()?
    } else {
        memory_map.load(instruction_address, access_width).ok()?
    };

    Some(GbaMachineArm7tdmiSequentialFetchQueueEntry {
        execution_mode,
        instruction_address,
        opcode_bits,
    })
}

const fn is_bios_address(address: u32) -> bool {
    address <= GBA_BIOS_END_ADDRESS
}

#[cfg(test)]
mod tests {
    use emulation_arm_core::ArmExecutionMode;
    use emulation_gba_memory::GbaMemoryMap;

    use super::GbaMachineArm7tdmiSequentialFetchQueue;

    #[test]
    fn advancing_the_thumb_queue_loads_the_next_sequential_instruction_after_the_prefetched_window() {
        const FIRST_THUMB_ADDRESS: u32 = 0x0200_0000;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS, 0x1111);
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS + 2, 0x2222);
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS + 4, 0x3333);
        write_halfword(&mut memory_map, FIRST_THUMB_ADDRESS + 6, 0x4444);

        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.refill(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS);

        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS),
            Some(0x1111)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2),
            Some(0x2222)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 2);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 4),
            Some(0x3333)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 4);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Thumb, FIRST_THUMB_ADDRESS + 6),
            Some(0x4444)
        );
    }

    #[test]
    fn advancing_the_arm_queue_loads_the_next_sequential_instruction_after_the_prefetched_window() {
        const FIRST_ARM_ADDRESS: u32 = 0x0200_0100;

        let mut memory_map = GbaMemoryMap::new().unwrap();
        write_word(&mut memory_map, FIRST_ARM_ADDRESS, 0x1111_1111);
        write_word(&mut memory_map, FIRST_ARM_ADDRESS + 4, 0x2222_2222);
        write_word(&mut memory_map, FIRST_ARM_ADDRESS + 8, 0x3333_3333);
        write_word(&mut memory_map, FIRST_ARM_ADDRESS + 12, 0x4444_4444);

        let mut sequential_fetch_queue = GbaMachineArm7tdmiSequentialFetchQueue::new();
        sequential_fetch_queue.refill(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS);

        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS),
            Some(0x1111_1111)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 4),
            Some(0x2222_2222)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 4);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 8),
            Some(0x3333_3333)
        );

        sequential_fetch_queue.advance_after_sequential_execution(&mut memory_map, ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 8);
        assert_eq!(
            sequential_fetch_queue.current_opcode_bits(ArmExecutionMode::Arm, FIRST_ARM_ADDRESS + 12),
            Some(0x4444_4444)
        );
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
