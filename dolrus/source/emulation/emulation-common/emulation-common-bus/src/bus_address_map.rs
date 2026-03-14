use common_errors::DolrusError;

use crate::{AddressRange, AddressTranslation};

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AddressMapping<DeviceHandle> {
    pub address_range: AddressRange,
    pub address_translation: AddressTranslation,
    pub device_handle: DeviceHandle,
}

impl<DeviceHandle> AddressMapping<DeviceHandle> {
    pub fn new(
        device_handle: DeviceHandle,
        address_range: AddressRange,
    ) -> Self {
        Self {
            address_range,
            address_translation: AddressTranslation::identity_for_range(address_range),
            device_handle,
        }
    }

    pub fn new_with_translation(
        device_handle: DeviceHandle,
        address_range: AddressRange,
        address_translation: AddressTranslation,
    ) -> Self {
        Self {
            address_range,
            address_translation,
            device_handle,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AddressResolution<'bus, DeviceHandle> {
    pub address_range: AddressRange,
    pub address_translation: AddressTranslation,
    pub device_handle: &'bus DeviceHandle,
    pub local_address: u32,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct BusAddressMap<DeviceHandle> {
    mappings: Vec<AddressMapping<DeviceHandle>>,
}

impl<DeviceHandle> Default for BusAddressMap<DeviceHandle> {
    fn default() -> Self {
        Self { mappings: Vec::new() }
    }
}

impl<DeviceHandle> BusAddressMap<DeviceHandle> {
    pub fn register_mapping(
        &mut self,
        new_mapping: AddressMapping<DeviceHandle>,
    ) -> Result<(), DolrusError> {
        if let Some(overlapping_mapping) = self.mappings.iter().find(|existing_mapping| {
            existing_mapping
                .address_range
                .overlaps(new_mapping.address_range)
        }) {
            return Err(DolrusError::new(format!(
                "address range 0x{:08X}-0x{:08X} overlaps existing mapping 0x{:08X}-0x{:08X}",
                new_mapping.address_range.start_address,
                new_mapping.address_range.end_address_inclusive,
                overlapping_mapping.address_range.start_address,
                overlapping_mapping.address_range.end_address_inclusive
            )));
        }

        self.mappings.push(new_mapping);
        self.mappings
            .sort_by_key(|existing_mapping| existing_mapping.address_range.start_address);
        Ok(())
    }

    pub fn mappings(&self) -> &[AddressMapping<DeviceHandle>] {
        &self.mappings
    }

    pub fn resolve(
        &self,
        address: u32,
    ) -> Option<AddressResolution<'_, DeviceHandle>> {
        self.mappings.iter().find_map(|mapping| {
            mapping
                .address_range
                .translate_address(address)
                .map(|range_offset| mapping.address_translation.translate_offset(range_offset))
                .map(|local_address| AddressResolution {
                    address_range: mapping.address_range,
                    address_translation: mapping.address_translation,
                    device_handle: &mapping.device_handle,
                    local_address,
                })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::{AddressMapping, AddressResolution, BusAddressMap};
    use crate::{AddressRange, AddressTranslation};

    #[test]
    fn keeps_registered_mappings_sorted_by_start_address() {
        let mut bus_address_map = BusAddressMap::default();

        bus_address_map
            .register_mapping(AddressMapping::new("iwram", AddressRange::new(0x0300_0000, 0x0300_7FFF).unwrap()))
            .unwrap();
        bus_address_map
            .register_mapping(AddressMapping::new("bios", AddressRange::new(0x0000_0000, 0x0000_3FFF).unwrap()))
            .unwrap();

        let mapping_names: Vec<_> = bus_address_map
            .mappings()
            .iter()
            .map(|mapping| mapping.device_handle)
            .collect();

        assert_eq!(mapping_names, vec!["bios", "iwram"]);
    }

    #[test]
    fn resolves_address_to_device_and_local_offset() {
        let mut bus_address_map = BusAddressMap::default();
        bus_address_map
            .register_mapping(AddressMapping::new("ewram", AddressRange::new(0x0200_0000, 0x0203_FFFF).unwrap()))
            .unwrap();

        let resolution = bus_address_map.resolve(0x0200_0123);

        assert_eq!(
            resolution,
            Some(AddressResolution {
                address_range: AddressRange::new(0x0200_0000, 0x0203_FFFF).unwrap(),
                address_translation: AddressTranslation::identity_for_range(AddressRange::new(0x0200_0000, 0x0203_FFFF).unwrap(),),
                device_handle: &"ewram",
                local_address: 0x0123,
            })
        );
    }

    #[test]
    fn resolves_addresses_with_non_zero_local_base_offsets() {
        let mut bus_address_map = BusAddressMap::default();
        bus_address_map
            .register_mapping(AddressMapping::new_with_translation(
                "mmio",
                AddressRange::new(0x0400_0000, 0x0400_00FF).unwrap(),
                AddressTranslation::new(0x0000_8000, 0x100).unwrap(),
            ))
            .unwrap();

        let resolution = bus_address_map.resolve(0x0400_0042);

        assert_eq!(
            resolution,
            Some(AddressResolution {
                address_range: AddressRange::new(0x0400_0000, 0x0400_00FF).unwrap(),
                address_translation: AddressTranslation::new(0x0000_8000, 0x100).unwrap(),
                device_handle: &"mmio",
                local_address: 0x0000_8042,
            })
        );
    }

    #[test]
    fn resolves_addresses_with_mirrored_local_windows() {
        let mut bus_address_map = BusAddressMap::default();
        bus_address_map
            .register_mapping(AddressMapping::new_with_translation(
                "ewram",
                AddressRange::new(0x0200_0000, 0x02FF_FFFF).unwrap(),
                AddressTranslation::new(0x0000_0000, 0x0004_0000).unwrap(),
            ))
            .unwrap();

        let resolution = bus_address_map.resolve(0x0204_1234);

        assert_eq!(
            resolution,
            Some(AddressResolution {
                address_range: AddressRange::new(0x0200_0000, 0x02FF_FFFF).unwrap(),
                address_translation: AddressTranslation::new(0x0000_0000, 0x0004_0000).unwrap(),
                device_handle: &"ewram",
                local_address: 0x0000_1234,
            })
        );
    }

    #[test]
    fn returns_none_for_unmapped_addresses() {
        let mut bus_address_map = BusAddressMap::default();
        bus_address_map
            .register_mapping(AddressMapping::new("palette", AddressRange::new(0x0500_0000, 0x0500_03FF).unwrap()))
            .unwrap();

        assert_eq!(bus_address_map.resolve(0x0600_0000), None);
    }

    #[test]
    fn rejects_overlapping_mappings() {
        let mut bus_address_map = BusAddressMap::default();
        bus_address_map
            .register_mapping(AddressMapping::new("vram-a", AddressRange::new(0x0600_0000, 0x0600_FFFF).unwrap()))
            .unwrap();

        let overlap_error = bus_address_map
            .register_mapping(AddressMapping::new("vram-b", AddressRange::new(0x0600_8000, 0x0601_7FFF).unwrap()))
            .unwrap_err();

        assert_eq!(
            overlap_error.message(),
            "address range 0x06008000-0x06017FFF overlaps existing mapping 0x06000000-0x0600FFFF"
        );
    }
}
