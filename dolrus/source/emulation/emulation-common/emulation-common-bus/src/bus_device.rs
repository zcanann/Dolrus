use common_errors::dolrus_error::DolrusError;

pub trait BusDevice {
    fn read_u8(
        &self,
        address: u32,
    ) -> Result<u8, DolrusError>;

    fn write_u8(
        &mut self,
        address: u32,
        value: u8,
    ) -> Result<(), DolrusError>;
}
