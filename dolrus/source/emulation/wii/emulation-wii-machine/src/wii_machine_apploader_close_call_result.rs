#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiMachineApploaderCloseCallResult {
    main_dol_entry_point_address: u32,
}

impl WiiMachineApploaderCloseCallResult {
    pub const fn new(main_dol_entry_point_address: u32) -> Self {
        Self { main_dol_entry_point_address }
    }

    pub const fn main_dol_entry_point_address(self) -> u32 {
        self.main_dol_entry_point_address
    }
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderCloseCallResult;

    #[test]
    fn reports_the_returned_main_dol_entry_point_address() {
        let close_call_result = WiiMachineApploaderCloseCallResult::new(0x8000_3100);

        assert_eq!(close_call_result.main_dol_entry_point_address(), 0x8000_3100);
    }
}
