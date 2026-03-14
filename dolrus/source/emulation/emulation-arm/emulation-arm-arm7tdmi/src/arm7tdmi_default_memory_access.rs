#[cfg(test)]
use common_errors::DolrusError;

#[cfg(test)]
use crate::Arm7tdmiMemoryAccessWidth;

/// Exposes aligned memory primitives that the default ARM7TDMI access rules can build on.
#[cfg(test)]
pub trait Arm7tdmiAlignedMemory {
    fn load_byte(
        &mut self,
        address: u32,
    ) -> Result<u8, DolrusError>;

    fn load_halfword_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u16, DolrusError>;

    fn load_word_aligned(
        &mut self,
        aligned_address: u32,
    ) -> Result<u32, DolrusError>;

    fn store_byte(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError>;

    fn store_halfword_aligned(
        &mut self,
        aligned_address: u32,
        value: u16,
    ) -> Result<(), DolrusError>;

    fn store_word_aligned(
        &mut self,
        aligned_address: u32,
        value: u32,
    ) -> Result<(), DolrusError>;
}

/// Applies the default ARM7TDMI load behavior used by mGBA's GBA memory path.
#[cfg(test)]
pub fn load_arm7tdmi_default_memory(
    memory: &mut impl Arm7tdmiAlignedMemory,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
) -> Result<u32, DolrusError> {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => Ok(u32::from(memory.load_byte(address)?)),
        Arm7tdmiMemoryAccessWidth::Halfword => {
            let aligned_address = access_width.aligned_address(address);
            let loaded_value = u32::from(memory.load_halfword_aligned(aligned_address)?);
            Ok(access_width.apply_load_rotation(address, loaded_value))
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            let aligned_address = access_width.aligned_address(address);
            let loaded_value = memory.load_word_aligned(aligned_address)?;
            Ok(access_width.apply_load_rotation(address, loaded_value))
        }
    }
}

/// Applies the default ARM7TDMI store behavior used by mGBA's GBA memory path.
#[cfg(test)]
pub fn store_arm7tdmi_default_memory(
    memory: &mut impl Arm7tdmiAlignedMemory,
    address: u32,
    access_width: Arm7tdmiMemoryAccessWidth,
    value: u32,
) -> Result<(), DolrusError> {
    match access_width {
        Arm7tdmiMemoryAccessWidth::Byte => memory.store_byte(address, value as u8),
        Arm7tdmiMemoryAccessWidth::Halfword => {
            let aligned_address = access_width.aligned_address(address);
            memory.store_halfword_aligned(aligned_address, value as u16)
        }
        Arm7tdmiMemoryAccessWidth::Word => {
            let aligned_address = access_width.aligned_address(address);
            memory.store_word_aligned(aligned_address, value)
        }
    }
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;

    use super::{Arm7tdmiAlignedMemory, load_arm7tdmi_default_memory, store_arm7tdmi_default_memory};
    use crate::Arm7tdmiMemoryAccessWidth;

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum RecordedLoad {
        Byte { address: u32 },
        Halfword { aligned_address: u32 },
        Word { aligned_address: u32 },
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    enum RecordedStore {
        Byte { address: u32, value: u8 },
        Halfword { aligned_address: u32, value: u16 },
        Word { aligned_address: u32, value: u32 },
    }

    #[derive(Default)]
    struct RecordingAlignedMemory {
        byte_value: u8,
        halfword_value: u16,
        word_value: u32,
        last_load: Option<RecordedLoad>,
        last_store: Option<RecordedStore>,
    }

    impl Arm7tdmiAlignedMemory for RecordingAlignedMemory {
        fn load_byte(
            &mut self,
            address: u32,
        ) -> Result<u8, DolrusError> {
            self.last_load = Some(RecordedLoad::Byte { address });
            Ok(self.byte_value)
        }

        fn load_halfword_aligned(
            &mut self,
            aligned_address: u32,
        ) -> Result<u16, DolrusError> {
            self.last_load = Some(RecordedLoad::Halfword { aligned_address });
            Ok(self.halfword_value)
        }

        fn load_word_aligned(
            &mut self,
            aligned_address: u32,
        ) -> Result<u32, DolrusError> {
            self.last_load = Some(RecordedLoad::Word { aligned_address });
            Ok(self.word_value)
        }

        fn store_byte(
            &mut self,
            address: u32,
            value: u8,
        ) -> Result<(), DolrusError> {
            self.last_store = Some(RecordedStore::Byte { address, value });
            Ok(())
        }

        fn store_halfword_aligned(
            &mut self,
            aligned_address: u32,
            value: u16,
        ) -> Result<(), DolrusError> {
            self.last_store = Some(RecordedStore::Halfword { aligned_address, value });
            Ok(())
        }

        fn store_word_aligned(
            &mut self,
            aligned_address: u32,
            value: u32,
        ) -> Result<(), DolrusError> {
            self.last_store = Some(RecordedStore::Word { aligned_address, value });
            Ok(())
        }
    }

    #[test]
    fn loads_byte_values_without_alignment_or_rotation() {
        let mut memory = RecordingAlignedMemory {
            byte_value: 0x7F,
            ..RecordingAlignedMemory::default()
        };

        let loaded_value = load_arm7tdmi_default_memory(&mut memory, 0x0200_0003, Arm7tdmiMemoryAccessWidth::Byte).unwrap();

        assert_eq!(loaded_value, 0x7F);
        assert_eq!(memory.last_load, Some(RecordedLoad::Byte { address: 0x0200_0003 }));
    }

    #[test]
    fn loads_halfword_values_with_mgba_style_odd_address_rotation() {
        let mut memory = RecordingAlignedMemory {
            halfword_value: 0x1234,
            ..RecordingAlignedMemory::default()
        };

        let loaded_value = load_arm7tdmi_default_memory(&mut memory, 0x0200_0001, Arm7tdmiMemoryAccessWidth::Halfword).unwrap();

        assert_eq!(loaded_value, 0x3400_0012);
        assert_eq!(memory.last_load, Some(RecordedLoad::Halfword { aligned_address: 0x0200_0000 }));
    }

    #[test]
    fn loads_word_values_with_mgba_style_unaligned_rotation() {
        let mut memory = RecordingAlignedMemory {
            word_value: 0x1122_3344,
            ..RecordingAlignedMemory::default()
        };

        let loaded_value = load_arm7tdmi_default_memory(&mut memory, 0x0800_0001, Arm7tdmiMemoryAccessWidth::Word).unwrap();

        assert_eq!(loaded_value, 0x4411_2233);
        assert_eq!(memory.last_load, Some(RecordedLoad::Word { aligned_address: 0x0800_0000 }));
    }

    #[test]
    fn stores_byte_values_without_alignment_and_truncates_to_a_byte() {
        let mut memory = RecordingAlignedMemory::default();

        store_arm7tdmi_default_memory(&mut memory, 0x0200_0003, Arm7tdmiMemoryAccessWidth::Byte, 0x1234_5678).unwrap();

        assert_eq!(
            memory.last_store,
            Some(RecordedStore::Byte {
                address: 0x0200_0003,
                value: 0x78,
            })
        );
    }

    #[test]
    fn stores_halfword_values_at_aligned_addresses_and_truncates_to_sixteen_bits() {
        let mut memory = RecordingAlignedMemory::default();

        store_arm7tdmi_default_memory(&mut memory, 0x0200_0003, Arm7tdmiMemoryAccessWidth::Halfword, 0x1234_5678).unwrap();

        assert_eq!(
            memory.last_store,
            Some(RecordedStore::Halfword {
                aligned_address: 0x0200_0002,
                value: 0x5678,
            })
        );
    }

    #[test]
    fn stores_word_values_at_aligned_addresses_without_modifying_the_written_bits() {
        let mut memory = RecordingAlignedMemory::default();

        store_arm7tdmi_default_memory(&mut memory, 0x0200_0003, Arm7tdmiMemoryAccessWidth::Word, 0x1234_5678).unwrap();

        assert_eq!(
            memory.last_store,
            Some(RecordedStore::Word {
                aligned_address: 0x0200_0000,
                value: 0x1234_5678,
            })
        );
    }
}
