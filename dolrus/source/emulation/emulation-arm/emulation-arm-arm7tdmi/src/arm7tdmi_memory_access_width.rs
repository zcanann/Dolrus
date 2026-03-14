#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Arm7tdmiMemoryAccessWidth {
    Byte,
    Halfword,
    Word,
}

impl Arm7tdmiMemoryAccessWidth {
    pub const fn byte_count(self) -> u32 {
        match self {
            Self::Byte => 1,
            Self::Halfword => 2,
            Self::Word => 4,
        }
    }

    pub const fn aligned_address(
        self,
        address: u32,
    ) -> u32 {
        match self {
            Self::Byte => address,
            Self::Halfword => address & !1,
            Self::Word => address & !3,
        }
    }

    pub const fn load_rotation_bits(
        self,
        address: u32,
    ) -> u32 {
        match self {
            Self::Byte => 0,
            Self::Halfword => (address & 1) << 3,
            Self::Word => (address & 3) << 3,
        }
    }

    pub fn apply_load_rotation(
        self,
        address: u32,
        loaded_value: u32,
    ) -> u32 {
        loaded_value.rotate_right(self.load_rotation_bits(address))
    }
}

#[cfg(test)]
mod tests {
    use super::Arm7tdmiMemoryAccessWidth;

    #[test]
    fn reports_byte_counts_for_each_access_width() {
        assert_eq!(Arm7tdmiMemoryAccessWidth::Byte.byte_count(), 1);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Halfword.byte_count(), 2);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Word.byte_count(), 4);
    }

    #[test]
    fn aligns_addresses_by_access_width() {
        assert_eq!(Arm7tdmiMemoryAccessWidth::Byte.aligned_address(0x0800_0003), 0x0800_0003);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Halfword.aligned_address(0x0800_0003), 0x0800_0002);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Word.aligned_address(0x0800_0003), 0x0800_0000);
    }

    #[test]
    fn reports_unaligned_load_rotation_rules() {
        assert_eq!(Arm7tdmiMemoryAccessWidth::Byte.load_rotation_bits(0x0200_0003), 0);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Halfword.load_rotation_bits(0x0200_0001), 8);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Word.load_rotation_bits(0x0200_0003), 24);
    }

    #[test]
    fn rotates_loaded_values_using_the_access_width_rules() {
        assert_eq!(Arm7tdmiMemoryAccessWidth::Halfword.apply_load_rotation(0x0200_0001, 0x0000_1234), 0x3400_0012);
        assert_eq!(Arm7tdmiMemoryAccessWidth::Word.apply_load_rotation(0x0200_0001, 0x1122_3344), 0x4411_2233);
    }
}
