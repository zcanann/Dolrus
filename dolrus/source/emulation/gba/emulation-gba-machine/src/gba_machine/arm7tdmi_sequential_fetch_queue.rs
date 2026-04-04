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

        self.entries.rotate_left(1);
        let instruction_width_bytes = execution_mode.instruction_width_bytes();
        let trailing_instruction_address =
            instruction_address.wrapping_add(instruction_width_bytes.wrapping_mul((GBA_ARM7TDMI_SEQUENTIAL_FETCH_QUEUE_DEPTH - 1) as u32));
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
