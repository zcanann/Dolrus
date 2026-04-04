use emulation_arm_arm7tdmi::{Arm7tdmiMemory, Arm7tdmiMemoryAccessWidth};

use crate::GbaMemoryMap;

const LOW_UNMAPPED_MEMORY_ADDRESS: u32 = 0x0000_4000;
const HIGH_UNMAPPED_MEMORY_ADDRESS: u32 = 0x01FF_FFFC;

#[test]
fn reads_from_unmapped_low_memory_return_zeroes_instead_of_bus_errors() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    assert_eq!(memory_map.read_u8(LOW_UNMAPPED_MEMORY_ADDRESS).unwrap(), 0x00);
    assert_eq!(
        memory_map
            .load(LOW_UNMAPPED_MEMORY_ADDRESS + 1, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(
        memory_map
            .load(HIGH_UNMAPPED_MEMORY_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
}

#[test]
fn writes_to_unmapped_low_memory_are_ignored_instead_of_bus_errors() {
    let mut memory_map = GbaMemoryMap::new().unwrap();

    memory_map.write_u8(LOW_UNMAPPED_MEMORY_ADDRESS, 0xAA).unwrap();
    memory_map
        .store(LOW_UNMAPPED_MEMORY_ADDRESS + 2, Arm7tdmiMemoryAccessWidth::Halfword, 0xBEEF)
        .unwrap();
    memory_map
        .store(HIGH_UNMAPPED_MEMORY_ADDRESS, Arm7tdmiMemoryAccessWidth::Word, 0x1122_3344)
        .unwrap();

    assert_eq!(memory_map.read_u8(LOW_UNMAPPED_MEMORY_ADDRESS).unwrap(), 0x00);
    assert_eq!(
        memory_map
            .load(LOW_UNMAPPED_MEMORY_ADDRESS + 2, Arm7tdmiMemoryAccessWidth::Halfword)
            .unwrap(),
        0x0000
    );
    assert_eq!(
        memory_map
            .load(HIGH_UNMAPPED_MEMORY_ADDRESS, Arm7tdmiMemoryAccessWidth::Word)
            .unwrap(),
        0x0000_0000
    );
}
