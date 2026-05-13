pub(crate) const fn optional_register_mask(register_index: Option<u8>) -> u16 {
    match register_index {
        Some(register_index) if register_index < 16 => 1u16 << register_index,
        _ => 0,
    }
}

pub(crate) const fn pack_optional_register_index(register_index: Option<u8>) -> u8 {
    match register_index {
        Some(register_index) => register_index.saturating_add(1),
        None => 0,
    }
}

pub(crate) const fn unpack_optional_register_index(register_index_plus_one: u8) -> Option<u8> {
    if register_index_plus_one == 0 {
        None
    } else {
        Some(register_index_plus_one - 1)
    }
}
