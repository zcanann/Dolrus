pub(crate) const GBA_HLE_BIOS_IRQ_VECTOR_LOCAL_ADDRESS: u32 = 0x0000_0018;
pub(crate) const GBA_HLE_BIOS_IRQ_HANDLER_LOCAL_ADDRESS: u32 = 0x0000_0184;
pub const GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS: u32 = 0x0000_01A0;

const GBA_HLE_BIOS_IRQ_VECTOR_BYTES: [u8; 4] = [0x59, 0x00, 0x00, 0xEA];
const GBA_HLE_BIOS_IRQ_HANDLER_BYTES: [u8; 24] = [
    0x0F, 0x50, 0x2D, 0xE9, 0x01, 0x03, 0xA0, 0xE3, 0x00, 0xE0, 0x8F, 0xE2, 0x04, 0xF0, 0x10, 0xE5, 0x0F, 0x50, 0xBD, 0xE8, 0x04, 0xF0, 0x5E, 0xE2,
];
const GBA_HLE_BIOS_NOP_CALL_BYTES: [u8; 4] = [0x1E, 0xFF, 0x2F, 0xE1];

pub(crate) fn read_hle_bios_u8(local_address: u32) -> u8 {
    read_range_byte(local_address, GBA_HLE_BIOS_IRQ_VECTOR_LOCAL_ADDRESS, &GBA_HLE_BIOS_IRQ_VECTOR_BYTES)
        .or_else(|| read_range_byte(local_address, GBA_HLE_BIOS_IRQ_HANDLER_LOCAL_ADDRESS, &GBA_HLE_BIOS_IRQ_HANDLER_BYTES))
        .or_else(|| read_range_byte(local_address, GBA_HLE_BIOS_NOP_CALL_LOCAL_ADDRESS, &GBA_HLE_BIOS_NOP_CALL_BYTES))
        .unwrap_or(0)
}

fn read_range_byte(
    local_address: u32,
    range_start_address: u32,
    range_bytes: &[u8],
) -> Option<u8> {
    let range_end_address = range_start_address.checked_add(range_bytes.len() as u32)?;
    if !(range_start_address..range_end_address).contains(&local_address) {
        return None;
    }

    range_bytes
        .get((local_address - range_start_address) as usize)
        .copied()
}
