use crate::WiiMachineApploaderTransferRequest;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct WiiMachineApploaderMainCallResult {
    should_continue_loading: bool,
    transfer_request: WiiMachineApploaderTransferRequest,
}

impl WiiMachineApploaderMainCallResult {
    pub const fn new(
        should_continue_loading: bool,
        transfer_request: WiiMachineApploaderTransferRequest,
    ) -> Self {
        Self {
            should_continue_loading,
            transfer_request,
        }
    }

    pub const fn should_continue_loading(self) -> bool {
        self.should_continue_loading
    }

    pub const fn transfer_request(self) -> WiiMachineApploaderTransferRequest {
        self.transfer_request
    }
}

#[cfg(test)]
mod tests {
    use super::WiiMachineApploaderMainCallResult;
    use crate::WiiMachineApploaderTransferRequest;

    #[test]
    fn reports_each_main_call_result_field() {
        let main_call_result = WiiMachineApploaderMainCallResult::new(true, WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x1C00));

        assert!(main_call_result.should_continue_loading());
        assert_eq!(
            main_call_result.transfer_request(),
            WiiMachineApploaderTransferRequest::new(0x8000_3100, 0x240, 0x1C00)
        );
    }
}
