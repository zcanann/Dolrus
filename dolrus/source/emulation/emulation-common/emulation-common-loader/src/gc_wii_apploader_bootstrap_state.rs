use std::marker::PhantomData;

use common_errors::DolrusError;

use crate::{
    GcWiiApploaderBootstrapSurface, GcWiiApploaderEntryFunctionTable, GcWiiApploaderRequiredCallbackFunctions, GcWiiApploaderTransferRequest,
    validate_gc_wii_apploader_report_stub_word, validate_gc_wii_apploader_required_callback_functions,
};

pub trait GcWiiApploaderBootstrapContext {
    type Surface: GcWiiApploaderBootstrapSurface + Default;

    fn machine_label() -> &'static str;
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct GcWiiApploaderBootstrapState<Context>
where
    Context: GcWiiApploaderBootstrapContext,
{
    init_function_address: u32,
    main_function_address: u32,
    close_function_address: u32,
    transfer_target_address: u32,
    transfer_byte_count: u32,
    transfer_disc_offset_word_units: u32,
    context: PhantomData<Context>,
}

impl<Context> GcWiiApploaderBootstrapState<Context>
where
    Context: GcWiiApploaderBootstrapContext,
{
    pub const fn new(
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        transfer_target_address: u32,
        transfer_byte_count: u32,
        transfer_disc_offset_word_units: u32,
    ) -> Self {
        Self {
            init_function_address,
            main_function_address,
            close_function_address,
            transfer_target_address,
            transfer_byte_count,
            transfer_disc_offset_word_units,
            context: PhantomData,
        }
    }

    pub fn from_bootstrap_surface_values(
        report_stub_word_value: u32,
        function_table: GcWiiApploaderEntryFunctionTable,
        transfer_request: GcWiiApploaderTransferRequest,
    ) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = Context::Surface::default();
        validate_gc_wii_apploader_report_stub_word(Context::machine_label(), &apploader_bootstrap_surface, report_stub_word_value)?;

        Ok(Self::new(
            function_table.init_function_address(),
            function_table.main_function_address(),
            function_table.close_function_address(),
            transfer_request.target_address(),
            transfer_request.byte_count(),
            transfer_request.disc_offset_word_units(),
        ))
    }

    pub fn from_surface_word_values(
        report_stub_word_value: u32,
        init_function_address: u32,
        main_function_address: u32,
        close_function_address: u32,
        transfer_target_address: u32,
        transfer_byte_count: u32,
        transfer_disc_offset_word_units: u32,
    ) -> Result<Self, DolrusError> {
        Self::from_bootstrap_surface_values(
            report_stub_word_value,
            GcWiiApploaderEntryFunctionTable::from_surface_word_values(init_function_address, main_function_address, close_function_address),
            GcWiiApploaderTransferRequest::from_surface_word_values(transfer_target_address, transfer_byte_count, transfer_disc_offset_word_units),
        )
    }

    pub fn validate_required_callback_functions(
        self,
        phase_label: &str,
        init_function_is_required: bool,
        main_function_is_required: bool,
        close_function_is_required: bool,
    ) -> Result<Self, DolrusError> {
        let apploader_bootstrap_surface = Context::Surface::default();
        validate_gc_wii_apploader_required_callback_functions(
            &apploader_bootstrap_surface,
            GcWiiApploaderRequiredCallbackFunctions::new(
                Context::machine_label(),
                phase_label,
                self.init_function_address(),
                self.main_function_address(),
                self.close_function_address(),
                init_function_is_required,
                main_function_is_required,
                close_function_is_required,
            ),
        )?;

        Ok(self)
    }

    pub const fn init_function_address(&self) -> u32 {
        self.init_function_address
    }

    pub const fn main_function_address(&self) -> u32 {
        self.main_function_address
    }

    pub const fn close_function_address(&self) -> u32 {
        self.close_function_address
    }

    pub const fn entry_function_table(&self) -> GcWiiApploaderEntryFunctionTable {
        GcWiiApploaderEntryFunctionTable::new(self.init_function_address, self.main_function_address, self.close_function_address)
    }

    pub const fn transfer_target_address(&self) -> u32 {
        self.transfer_target_address
    }

    pub const fn transfer_byte_count(&self) -> u32 {
        self.transfer_byte_count
    }

    pub const fn transfer_disc_offset_word_units(&self) -> u32 {
        self.transfer_disc_offset_word_units
    }

    pub const fn transfer_request(&self) -> GcWiiApploaderTransferRequest {
        GcWiiApploaderTransferRequest::new(self.transfer_target_address, self.transfer_byte_count, self.transfer_disc_offset_word_units)
    }

    pub const fn transfer_disc_offset_bytes(&self) -> u64 {
        (self.transfer_disc_offset_word_units as u64) << 2
    }
}

#[cfg(test)]
mod tests {
    use super::{GcWiiApploaderBootstrapContext, GcWiiApploaderBootstrapState};
    use crate::{GcWiiApploaderBootstrapSurface, GcWiiApploaderEntryFunctionTable, GcWiiApploaderTransferRequest};

    #[derive(Clone, Copy, Default)]
    struct TestApploaderBootstrapSurface;

    impl GcWiiApploaderBootstrapSurface for TestApploaderBootstrapSurface {
        fn init_function_pointer_address(&self) -> u32 {
            0x8000_3100
        }

        fn main_function_pointer_address(&self) -> u32 {
            0x8000_3104
        }

        fn close_function_pointer_address(&self) -> u32 {
            0x8000_3108
        }

        fn report_stub_address(&self) -> u32 {
            0x8130_0000
        }

        fn report_stub_word_value(&self) -> u32 {
            0x4E80_0020
        }

        fn transfer_target_pointer_address(&self) -> u32 {
            0x8130_0004
        }

        fn transfer_length_pointer_address(&self) -> u32 {
            0x8130_0008
        }

        fn transfer_disc_offset_pointer_address(&self) -> u32 {
            0x8130_000C
        }
    }

    #[derive(Clone, Copy, Debug, Eq, PartialEq)]
    struct TestApploaderBootstrapContext;

    impl GcWiiApploaderBootstrapContext for TestApploaderBootstrapContext {
        type Surface = TestApploaderBootstrapSurface;

        fn machine_label() -> &'static str {
            "test machine"
        }
    }

    type TestApploaderBootstrapState = GcWiiApploaderBootstrapState<TestApploaderBootstrapContext>;

    #[test]
    fn reconstructs_a_typed_apploader_bootstrap_state_from_surface_values() {
        let bootstrap_state =
            TestApploaderBootstrapState::from_surface_word_values(0x4E80_0020, 0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00).unwrap();

        assert_eq!(
            bootstrap_state,
            TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
        );
        assert_eq!(bootstrap_state.transfer_disc_offset_bytes(), 0x3000);
        assert_eq!(
            bootstrap_state.entry_function_table(),
            GcWiiApploaderEntryFunctionTable::new(0x8120_0040, 0x8120_0060, 0x8120_00A0)
        );
        assert_eq!(
            bootstrap_state.transfer_request(),
            GcWiiApploaderTransferRequest::new(0x8000_3100, 0x240, 0x0C00)
        );
    }

    #[test]
    fn rejects_report_stub_drift() {
        let bootstrap_error = TestApploaderBootstrapState::from_surface_word_values(0x6000_0000, 0, 0, 0, 0, 0, 0).unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "test machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }

    #[test]
    fn validates_required_callback_population_for_a_later_phase() {
        let bootstrap_state = TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
            .validate_required_callback_functions("main-dol-ready", true, true, true)
            .unwrap();

        assert_eq!(
            bootstrap_state,
            TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0060, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
        );
    }

    #[test]
    fn rejects_a_required_main_callback_when_it_is_still_zero() {
        let bootstrap_error = TestApploaderBootstrapState::new(0x8120_0040, 0, 0x8120_00A0, 0, 0, 0)
            .validate_required_callback_functions("main", true, true, false)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "test machine apploader main function word at 0x80003104 is still zero even though the current phase is main"
        );
    }

    #[test]
    fn rejects_a_required_close_callback_when_it_is_still_zero() {
        let bootstrap_error = TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0, 0x8000_3100, 0x30, 0x0C00)
            .validate_required_callback_functions("main-dol-ready", true, true, true)
            .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "test machine apploader close function word at 0x80003108 is still zero even though the current phase is main-dol-ready"
        );
    }
}
