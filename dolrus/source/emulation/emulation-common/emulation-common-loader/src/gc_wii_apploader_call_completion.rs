use common_errors::DolrusError;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum GcWiiApploaderMainCallCompletion {
    Continue,
    AdvanceToClose { close_function_address: u32 },
}

pub fn complete_gc_wii_apploader_main_call<ReadCallReturnValue, ReadCloseFunctionAddress>(
    machine_name: &str,
    current_phase_name: &str,
    is_main_phase: bool,
    read_call_return_value: ReadCallReturnValue,
    read_close_function_address: ReadCloseFunctionAddress,
) -> Result<GcWiiApploaderMainCallCompletion, DolrusError>
where
    ReadCallReturnValue: FnOnce() -> Result<u32, DolrusError>,
    ReadCloseFunctionAddress: FnOnce() -> Result<u32, DolrusError>,
{
    if !is_main_phase {
        return Err(DolrusError::new(format!(
            "{machine_name} can only complete an apploader main call from the main phase but the current phase is {current_phase_name}"
        )));
    }

    if read_call_return_value()? != 0 {
        return Ok(GcWiiApploaderMainCallCompletion::Continue);
    }

    let close_function_address = read_close_function_address()?;
    if close_function_address == 0 {
        return Err(DolrusError::new(format!(
            "{machine_name} cannot advance from the apploader main loop toward close before the entry callback populates the close function address"
        )));
    }

    Ok(GcWiiApploaderMainCallCompletion::AdvanceToClose { close_function_address })
}

pub fn complete_gc_wii_apploader_close_call<ReadCallReturnValue>(
    machine_name: &str,
    current_phase_name: &str,
    is_close_phase: bool,
    read_call_return_value: ReadCallReturnValue,
) -> Result<u32, DolrusError>
where
    ReadCallReturnValue: FnOnce() -> Result<u32, DolrusError>,
{
    if !is_close_phase {
        return Err(DolrusError::new(format!(
            "{machine_name} can only complete an apploader close call from the close phase but the current phase is {current_phase_name}"
        )));
    }

    read_call_return_value()
}

#[cfg(test)]
mod tests {
    use common_errors::DolrusError;

    use super::{GcWiiApploaderMainCallCompletion, complete_gc_wii_apploader_close_call, complete_gc_wii_apploader_main_call};

    #[test]
    fn rejects_completing_the_main_call_outside_the_main_phase() {
        let completion_error = complete_gc_wii_apploader_main_call("gamecube machine", "entry", false, || Ok(1), || Ok(0x8120_00A0)).unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine can only complete an apploader main call from the main phase but the current phase is entry"
        );
    }

    #[test]
    fn reports_a_continue_disposition_when_the_main_callback_returns_non_zero() {
        let completion = complete_gc_wii_apploader_main_call("wii machine", "main", true, || Ok(1), || Ok(0x8120_00A0)).unwrap();

        assert_eq!(completion, GcWiiApploaderMainCallCompletion::Continue);
    }

    #[test]
    fn rejects_advancing_to_close_before_the_close_function_is_populated() {
        let completion_error = complete_gc_wii_apploader_main_call("wii machine", "main", true, || Ok(0), || Ok(0)).unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine cannot advance from the apploader main loop toward close before the entry callback populates the close function address"
        );
    }

    #[test]
    fn returns_the_close_function_address_when_the_main_loop_advances_to_close() {
        let completion = complete_gc_wii_apploader_main_call("gamecube machine", "main", true, || Ok(0), || Ok(0x8120_00A0)).unwrap();

        assert_eq!(
            completion,
            GcWiiApploaderMainCallCompletion::AdvanceToClose {
                close_function_address: 0x8120_00A0,
            }
        );
    }

    #[test]
    fn propagates_call_return_value_errors_after_the_close_phase_is_validated() {
        let completion_error = complete_gc_wii_apploader_close_call("wii machine", "close", true, || {
            Err(DolrusError::new(
                "wii machine broadway boot state does not have a completed call return value available yet",
            ))
        })
        .unwrap_err();

        assert_eq!(
            completion_error.message(),
            "wii machine broadway boot state does not have a completed call return value available yet"
        );
    }

    #[test]
    fn rejects_completing_the_close_call_outside_the_close_phase() {
        let completion_error = complete_gc_wii_apploader_close_call("gamecube machine", "entry", false, || Ok(0x8000_3100)).unwrap_err();

        assert_eq!(
            completion_error.message(),
            "gamecube machine can only complete an apploader close call from the close phase but the current phase is entry"
        );
    }

    #[test]
    fn returns_the_main_dol_entry_point_after_the_close_call_completes() {
        let main_dol_entry_point_address = complete_gc_wii_apploader_close_call("gamecube machine", "close", true, || Ok(0x8000_3100)).unwrap();

        assert_eq!(main_dol_entry_point_address, 0x8000_3100);
    }
}
