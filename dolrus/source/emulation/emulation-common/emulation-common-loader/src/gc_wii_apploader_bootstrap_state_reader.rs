use common_errors::DolrusError;

use crate::{
    GcWiiApploaderBootstrapContext, GcWiiApploaderBootstrapState, GcWiiApploaderBootstrapSurface, GcWiiApploaderEntryFunctionTable,
    GcWiiApploaderTransferRequest,
};

/// Reconstructs the typed GC/Wii apploader bootstrap state from the bootstrap surface while optionally retaining cached callback table values.
pub fn read_gc_wii_apploader_bootstrap_state_from_surface<Context, ReadWord>(
    cached_bootstrap_state: Option<GcWiiApploaderBootstrapState<Context>>,
    phase_label: &str,
    transfer_request_is_live_in_surface: bool,
    init_function_is_required: bool,
    main_function_is_required: bool,
    close_function_is_required: bool,
    mut read_word: ReadWord,
) -> Result<GcWiiApploaderBootstrapState<Context>, DolrusError>
where
    Context: GcWiiApploaderBootstrapContext,
    ReadWord: FnMut(u32) -> Result<u32, DolrusError>,
{
    let apploader_bootstrap_surface = Context::Surface::default();
    let report_stub_word_value = read_word(apploader_bootstrap_surface.report_stub_address())?;
    let bootstrap_state = match cached_bootstrap_state {
        Some(cached_bootstrap_state) => {
            let transfer_request = if transfer_request_is_live_in_surface {
                read_gc_wii_apploader_transfer_request_from_surface(&apploader_bootstrap_surface, &mut read_word)?
            } else {
                cached_bootstrap_state.transfer_request()
            };
            GcWiiApploaderBootstrapState::<Context>::from_bootstrap_surface_values(
                report_stub_word_value,
                cached_bootstrap_state.entry_function_table(),
                transfer_request,
            )?
        }
        None => {
            let function_table = GcWiiApploaderEntryFunctionTable::from_surface_word_values(
                read_word(apploader_bootstrap_surface.init_function_pointer_address())?,
                read_word(apploader_bootstrap_surface.main_function_pointer_address())?,
                read_word(apploader_bootstrap_surface.close_function_pointer_address())?,
            );
            let transfer_request = read_gc_wii_apploader_transfer_request_from_surface(&apploader_bootstrap_surface, &mut read_word)?;
            GcWiiApploaderBootstrapState::<Context>::from_bootstrap_surface_values(report_stub_word_value, function_table, transfer_request)?
        }
    };

    bootstrap_state.validate_required_callback_functions(phase_label, init_function_is_required, main_function_is_required, close_function_is_required)
}

fn read_gc_wii_apploader_transfer_request_from_surface<Surface, ReadWord>(
    apploader_bootstrap_surface: &Surface,
    read_word: &mut ReadWord,
) -> Result<GcWiiApploaderTransferRequest, DolrusError>
where
    Surface: GcWiiApploaderBootstrapSurface,
    ReadWord: FnMut(u32) -> Result<u32, DolrusError>,
{
    Ok(GcWiiApploaderTransferRequest::from_surface_word_values(
        read_word(apploader_bootstrap_surface.transfer_target_pointer_address())?,
        read_word(apploader_bootstrap_surface.transfer_length_pointer_address())?,
        read_word(apploader_bootstrap_surface.transfer_disc_offset_pointer_address())?,
    ))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::read_gc_wii_apploader_bootstrap_state_from_surface;
    use crate::{GcWiiApploaderBootstrapContext, GcWiiApploaderBootstrapState, GcWiiApploaderBootstrapSurface};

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
    fn reconstructs_the_bootstrap_state_from_surface_words_without_cached_state() {
        let bootstrap_state = read_gc_wii_apploader_bootstrap_state_from_surface::<TestApploaderBootstrapContext, _>(
            None,
            "entry",
            false,
            false,
            false,
            false,
            read_surface_word([
                (0x8130_0000, 0x4E80_0020),
                (0x8000_3100, 0x8120_0040),
                (0x8000_3104, 0x8120_0098),
                (0x8000_3108, 0x8120_00A0),
                (0x8130_0004, 0x8000_3100),
                (0x8130_0008, 0x240),
                (0x8130_000C, 0x0C00),
            ]),
        )
        .unwrap();

        assert_eq!(
            bootstrap_state,
            TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00)
        );
    }

    #[test]
    fn reads_the_live_transfer_request_from_surface_when_cached_callback_words_are_retained() {
        let cached_bootstrap_state = TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00);

        let bootstrap_state = read_gc_wii_apploader_bootstrap_state_from_surface::<TestApploaderBootstrapContext, _>(
            Some(cached_bootstrap_state),
            "main",
            true,
            true,
            true,
            false,
            read_surface_word([
                (0x8130_0000, 0x4E80_0020),
                (0x8130_0004, 0x8000_3200),
                (0x8130_0008, 0x20),
                (0x8130_000C, 0x0C10),
            ]),
        )
        .unwrap();

        assert_eq!(
            bootstrap_state,
            TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3200, 0x20, 0x0C10)
        );
    }

    #[test]
    fn retains_the_cached_transfer_request_when_the_surface_request_is_not_live() {
        let cached_bootstrap_state = TestApploaderBootstrapState::new(0x8120_0040, 0x8120_0098, 0x8120_00A0, 0x8000_3100, 0x240, 0x0C00);

        let bootstrap_state = read_gc_wii_apploader_bootstrap_state_from_surface::<TestApploaderBootstrapContext, _>(
            Some(cached_bootstrap_state),
            "main-dol-ready",
            false,
            true,
            true,
            true,
            read_surface_word([
                (0x8130_0000, 0x4E80_0020),
                (0x8130_0004, 0x8000_3200),
                (0x8130_0008, 0x20),
                (0x8130_000C, 0x0C10),
            ]),
        )
        .unwrap();

        assert_eq!(bootstrap_state, cached_bootstrap_state);
    }

    #[test]
    fn rejects_report_stub_drift_before_reconstructing_the_bootstrap_state() {
        let bootstrap_error = read_gc_wii_apploader_bootstrap_state_from_surface::<TestApploaderBootstrapContext, _>(
            None,
            "entry",
            false,
            false,
            false,
            false,
            read_surface_word([
                (0x8130_0000, 0x6000_0000),
                (0x8000_3100, 0),
                (0x8000_3104, 0),
                (0x8000_3108, 0),
                (0x8130_0004, 0),
                (0x8130_0008, 0),
                (0x8130_000C, 0),
            ]),
        )
        .unwrap_err();

        assert_eq!(
            bootstrap_error.message(),
            "test machine apploader report stub word at 0x81300000 has 0x60000000 instead of 0x4E800020"
        );
    }

    fn read_surface_word<const COUNT: usize>(surface_words: [(u32, u32); COUNT]) -> impl FnMut(u32) -> Result<u32, common_errors::DolrusError> {
        let surface_words = BTreeMap::from(surface_words);
        move |address| {
            surface_words
                .get(&address)
                .copied()
                .ok_or_else(|| common_errors::DolrusError::new(format!("missing test surface word for address 0x{address:08X}")))
        }
    }
}
