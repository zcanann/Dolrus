use common_errors::DolrusError;

use crate::{AddressMapping, AddressRange, AddressTranslation, BusAddressMap, BusDevice};

#[derive(Clone, Copy, Debug, Eq, PartialEq, Hash)]
pub struct BusDeviceHandle(usize);

impl BusDeviceHandle {
    pub const fn from_index(device_index: usize) -> Self {
        Self(device_index)
    }

    pub const fn index(self) -> usize {
        self.0
    }
}

#[derive(Debug)]
pub struct MappedBus<Device> {
    address_map: BusAddressMap<BusDeviceHandle>,
    devices: Vec<Device>,
}

impl<Device> Default for MappedBus<Device> {
    fn default() -> Self {
        Self {
            address_map: BusAddressMap::default(),
            devices: Vec::new(),
        }
    }
}

impl<Device> MappedBus<Device> {
    pub fn insert_device(
        &mut self,
        device: Device,
    ) -> BusDeviceHandle {
        let device_handle = BusDeviceHandle::from_index(self.devices.len());
        self.devices.push(device);
        device_handle
    }

    pub fn register_mapping(
        &mut self,
        device_handle: BusDeviceHandle,
        address_range: AddressRange,
    ) -> Result<(), DolrusError> {
        self.register_mapping_with_translation(device_handle, address_range, AddressTranslation::identity_for_range(address_range))
    }

    pub fn register_mapping_with_translation(
        &mut self,
        device_handle: BusDeviceHandle,
        address_range: AddressRange,
        address_translation: AddressTranslation,
    ) -> Result<(), DolrusError> {
        if self.device(device_handle).is_none() {
            return Err(missing_device_handle_error(device_handle));
        }

        self.address_map
            .register_mapping(AddressMapping::new_with_translation(device_handle, address_range, address_translation))
    }

    pub fn address_map(&self) -> &BusAddressMap<BusDeviceHandle> {
        &self.address_map
    }

    pub fn device(
        &self,
        device_handle: BusDeviceHandle,
    ) -> Option<&Device> {
        self.devices.get(device_handle.index())
    }

    pub fn device_mut(
        &mut self,
        device_handle: BusDeviceHandle,
    ) -> Option<&mut Device> {
        self.devices.get_mut(device_handle.index())
    }
}

impl<Device> MappedBus<Device>
where
    Device: BusDevice,
{
    pub fn with_detached_device_view_mut<ResultValue>(
        &mut self,
        detached_device_handle: BusDeviceHandle,
        callback: impl FnOnce(&mut Device, DetachedMappedBusView<'_, Device>) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        let detached_device_index = detached_device_handle.index();
        if detached_device_index >= self.devices.len() {
            return Err(missing_device_handle_error(detached_device_handle));
        }

        let (devices_before_detached, detached_and_devices_after) = self.devices.split_at_mut(detached_device_index);
        let (detached_device, devices_after_detached) = detached_and_devices_after
            .split_first_mut()
            .ok_or_else(|| missing_device_handle_error(detached_device_handle))?;
        let detached_bus = DetachedMappedBusView {
            address_map: &self.address_map,
            detached_device_handle,
            devices_after_detached,
            devices_before_detached,
        };

        callback(detached_device, detached_bus)
    }

    pub fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let (device_handle, local_address) = self.resolve_device_handle(address)?;
        let device = self
            .device(device_handle)
            .ok_or_else(|| missing_device_handle_error(device_handle))?;

        device.read_u8(local_address)
    }

    pub fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let (device_handle, local_address) = self.resolve_device_handle(address)?;
        let device = self
            .device_mut(device_handle)
            .ok_or_else(|| missing_device_handle_error(device_handle))?;

        device.write_u8(local_address, value)
    }

    pub fn with_detached_device_mut<ResultValue>(
        &mut self,
        detached_device_handle: BusDeviceHandle,
        callback: impl FnOnce(&mut Device, &mut dyn BusDevice) -> Result<ResultValue, DolrusError>,
    ) -> Result<ResultValue, DolrusError> {
        self.with_detached_device_view_mut(detached_device_handle, |detached_device, mut detached_bus| {
            callback(detached_device, &mut detached_bus)
        })
    }

    fn resolve_device_handle(
        &self,
        address: u32,
    ) -> Result<(BusDeviceHandle, u32), DolrusError> {
        let resolution = self
            .address_map
            .resolve(address)
            .ok_or_else(|| unmapped_address_error(address))?;

        Ok((*resolution.device_handle, resolution.local_address))
    }
}

impl<Device> BusDevice for MappedBus<Device>
where
    Device: BusDevice,
{
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        MappedBus::read_u8(self, address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        MappedBus::write_u8(self, address, value)
    }
}

pub struct DetachedMappedBusView<'bus, Device> {
    address_map: &'bus BusAddressMap<BusDeviceHandle>,
    detached_device_handle: BusDeviceHandle,
    devices_after_detached: &'bus mut [Device],
    devices_before_detached: &'bus mut [Device],
}

impl<Device> DetachedMappedBusView<'_, Device> {
    pub fn device(
        &self,
        device_handle: BusDeviceHandle,
    ) -> Option<&Device> {
        let detached_device_index = self.detached_device_handle.index();
        let device_index = device_handle.index();

        if device_index == detached_device_index {
            return None;
        }

        if device_index < detached_device_index {
            return self.devices_before_detached.get(device_index);
        }

        self.devices_after_detached
            .get(device_index - detached_device_index - 1)
    }

    pub fn device_mut(
        &mut self,
        device_handle: BusDeviceHandle,
    ) -> Option<&mut Device> {
        let detached_device_index = self.detached_device_handle.index();
        let device_index = device_handle.index();

        if device_index == detached_device_index {
            return None;
        }

        if device_index < detached_device_index {
            return self.devices_before_detached.get_mut(device_index);
        }

        self.devices_after_detached
            .get_mut(device_index - detached_device_index - 1)
    }

    fn resolve_device_handle(
        &self,
        address: u32,
    ) -> Result<(BusDeviceHandle, u32), DolrusError> {
        let resolution = self
            .address_map
            .resolve(address)
            .ok_or_else(|| unmapped_address_error(address))?;
        let device_handle = *resolution.device_handle;
        if device_handle == self.detached_device_handle {
            return Err(detached_device_address_error(address, device_handle));
        }

        Ok((device_handle, resolution.local_address))
    }
}

impl<Device> BusDevice for DetachedMappedBusView<'_, Device>
where
    Device: BusDevice,
{
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError> {
        let (device_handle, local_address) = self.resolve_device_handle(address)?;
        let device = self
            .device(device_handle)
            .ok_or_else(|| missing_device_handle_error(device_handle))?;

        device.read_u8(local_address)
    }

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError> {
        let (device_handle, local_address) = self.resolve_device_handle(address)?;
        let device = self
            .device_mut(device_handle)
            .ok_or_else(|| missing_device_handle_error(device_handle))?;

        device.write_u8(local_address, value)
    }
}

fn missing_device_handle_error(device_handle: BusDeviceHandle) -> DolrusError {
    DolrusError::new(format!("bus device handle {} does not exist", device_handle.index()))
}

fn detached_device_address_error(
    address: u32,
    device_handle: BusDeviceHandle,
) -> DolrusError {
    DolrusError::new(format!(
        "address 0x{address:08X} is routed through detached bus device {}",
        device_handle.index()
    ))
}

fn unmapped_address_error(address: u32) -> DolrusError {
    DolrusError::new(format!("address 0x{address:08X} is not mapped to a bus device"))
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;

    use super::{BusDeviceHandle, MappedBus};
    use crate::{AddressRange, AddressTranslation, BusDevice};

    #[derive(Clone, Debug, Eq, PartialEq)]
    struct TestBusDevice {
        memory: Vec<u8>,
    }

    impl TestBusDevice {
        fn new(memory: Vec<u8>) -> Self {
            Self { memory }
        }
    }

    impl BusDevice for TestBusDevice {
        fn read_u8(
            &self,
            address: u32,
        ) -> Result<u8, DolrusError> {
            self.memory
                .get(address as usize)
                .copied()
                .ok_or_else(|| DolrusError::new(format!("local address 0x{address:08X} is out of range")))
        }

        fn write_u8(
            &mut self,
            address: u32,
            value: u8,
        ) -> Result<(), DolrusError> {
            let memory_slot = self
                .memory
                .get_mut(address as usize)
                .ok_or_else(|| DolrusError::new(format!("local address 0x{address:08X} is out of range")))?;

            *memory_slot = value;
            Ok(())
        }
    }

    #[test]
    fn routes_reads_to_local_device_offsets() {
        let mut mapped_bus = MappedBus::default();
        let device_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x11, 0x22, 0x33]));
        mapped_bus
            .register_mapping(device_handle, AddressRange::new(0x0800, 0x0802).unwrap())
            .unwrap();

        let read_value = mapped_bus.read_u8(0x0801).unwrap();

        assert_eq!(read_value, 0x22);
    }

    #[test]
    fn routes_writes_to_local_device_offsets() {
        let mut mapped_bus = MappedBus::default();
        let device_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x00, 0x00, 0x00]));
        mapped_bus
            .register_mapping(device_handle, AddressRange::new(0x1000, 0x1002).unwrap())
            .unwrap();

        mapped_bus.write_u8(0x1002, 0x7F).unwrap();

        assert_eq!(mapped_bus.device(device_handle).unwrap(), &TestBusDevice::new(vec![0x00, 0x00, 0x7F]));
    }

    #[test]
    fn returns_error_for_unmapped_reads() {
        let mapped_bus = MappedBus::<TestBusDevice>::default();

        let unmapped_read_error = mapped_bus.read_u8(0x0400).unwrap_err();

        assert_eq!(unmapped_read_error.message(), "address 0x00000400 is not mapped to a bus device");
    }

    #[test]
    fn rejects_mappings_for_unknown_device_handles() {
        let mut mapped_bus = MappedBus::<TestBusDevice>::default();

        let mapping_error = mapped_bus
            .register_mapping(BusDeviceHandle::from_index(9), AddressRange::new(0x0200, 0x02FF).unwrap())
            .unwrap_err();

        assert_eq!(mapping_error.message(), "bus device handle 9 does not exist");
    }

    #[test]
    fn allows_alias_mappings_for_the_same_device() {
        let mut mapped_bus = MappedBus::default();
        let device_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0xAA, 0xBB]));
        mapped_bus
            .register_mapping(device_handle, AddressRange::new(0x2000, 0x2001).unwrap())
            .unwrap();
        mapped_bus
            .register_mapping(device_handle, AddressRange::new(0x3000, 0x3001).unwrap())
            .unwrap();

        mapped_bus.write_u8(0x3001, 0x5A).unwrap();

        assert_eq!(mapped_bus.read_u8(0x2001).unwrap(), 0x5A);
    }

    #[test]
    fn routes_mirrored_mappings_to_wrapped_local_offsets() {
        let mut mapped_bus = MappedBus::default();
        let device_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x10, 0x20, 0x30, 0x40]));
        mapped_bus
            .register_mapping_with_translation(
                device_handle,
                AddressRange::new(0x0200_0000, 0x0200_000B).unwrap(),
                AddressTranslation::new(0x0000_0000, 4).unwrap(),
            )
            .unwrap();

        assert_eq!(mapped_bus.read_u8(0x0200_0006).unwrap(), 0x30);

        mapped_bus.write_u8(0x0200_0009, 0x7E).unwrap();

        assert_eq!(mapped_bus.read_u8(0x0200_0001).unwrap(), 0x7E);
    }

    #[test]
    fn detaches_one_device_while_still_allowing_access_to_the_rest_of_the_bus() {
        let mut mapped_bus = MappedBus::default();
        let bios_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x11, 0x22]));
        let io_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x33, 0x44]));

        mapped_bus
            .register_mapping(bios_handle, AddressRange::new(0x0000_0000, 0x0000_0001).unwrap())
            .unwrap();
        mapped_bus
            .register_mapping(io_handle, AddressRange::new(0x0400_0000, 0x0400_0001).unwrap())
            .unwrap();

        mapped_bus
            .with_detached_device_mut(io_handle, |detached_device, detached_bus| {
                detached_device.write_u8(1, 0xAA)?;
                detached_bus.write_u8(0x0000_0000, 0x55)?;
                Ok(())
            })
            .unwrap();

        assert_eq!(mapped_bus.read_u8(0x0000_0000).unwrap(), 0x55);
        assert_eq!(mapped_bus.read_u8(0x0400_0001).unwrap(), 0xAA);
    }

    #[test]
    fn rejects_detached_bus_accesses_that_resolve_back_to_the_detached_device() {
        let mut mapped_bus = MappedBus::default();
        let device_handle = mapped_bus.insert_device(TestBusDevice::new(vec![0x11, 0x22]));

        mapped_bus
            .register_mapping(device_handle, AddressRange::new(0x0400_0000, 0x0400_0001).unwrap())
            .unwrap();

        let detached_access_error = mapped_bus
            .with_detached_device_mut(device_handle, |_detached_device, detached_bus| detached_bus.read_u8(0x0400_0000))
            .unwrap_err();

        assert_eq!(detached_access_error.message(), "address 0x04000000 is routed through detached bus device 0");
    }
}
