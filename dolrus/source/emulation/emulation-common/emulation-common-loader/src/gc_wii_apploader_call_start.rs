use common_errors::DolrusError;

use crate::GcWiiApploaderCallbackKind;

pub fn resolve_gc_wii_apploader_callback_start_address<ReadCallbackAddress>(
    machine_name: &str,
    callback_kind: GcWiiApploaderCallbackKind,
    current_phase_name: &str,
    required_phase_description: &str,
    is_allowed_phase: bool,
    read_callback_address: ReadCallbackAddress,
) -> Result<u32, DolrusError>
where
    ReadCallbackAddress: FnOnce() -> Result<u32, DolrusError>,
{
    if !is_allowed_phase {
        return Err(DolrusError::new(format!(
            "{machine_name} can only begin the apploader {} call from {required_phase_description} but the current phase is {current_phase_name}",
            callback_kind.as_str()
        )));
    }

    let callback_address = read_callback_address()?;
    if callback_address == 0 {
        return Err(DolrusError::new(format!(
            "{machine_name} cannot begin the apploader {} call before the entry callback populates the {} function address",
            callback_kind.as_str(),
            callback_kind.as_str()
        )));
    }

    Ok(callback_address)
}

#[cfg(test)]
mod tests {
    use super::resolve_gc_wii_apploader_callback_start_address;
    use crate::GcWiiApploaderCallbackKind;

    #[test]
    fn rejects_beginning_the_init_call_outside_the_entry_phase() {
        let start_error =
            resolve_gc_wii_apploader_callback_start_address("gamecube machine", GcWiiApploaderCallbackKind::Init, "main", "the entry phase", false, || {
                Ok(0x8120_0040)
            })
            .unwrap_err();

        assert_eq!(
            start_error.message(),
            "gamecube machine can only begin the apploader init call from the entry phase but the current phase is main"
        );
    }

    #[test]
    fn rejects_beginning_the_main_call_outside_the_init_or_main_phase() {
        let start_error = resolve_gc_wii_apploader_callback_start_address(
            "wii machine",
            GcWiiApploaderCallbackKind::Main,
            "entry",
            "the init or main phase",
            false,
            || Ok(0x8120_0060),
        )
        .unwrap_err();

        assert_eq!(
            start_error.message(),
            "wii machine can only begin the apploader main call from the init or main phase but the current phase is entry"
        );
    }

    #[test]
    fn rejects_beginning_the_init_call_before_the_entry_callback_populates_the_function_address() {
        let start_error =
            resolve_gc_wii_apploader_callback_start_address("wii machine", GcWiiApploaderCallbackKind::Init, "entry", "the entry phase", true, || Ok(0))
                .unwrap_err();

        assert_eq!(
            start_error.message(),
            "wii machine cannot begin the apploader init call before the entry callback populates the init function address"
        );
    }

    #[test]
    fn returns_the_main_callback_address_when_the_begin_call_is_valid() {
        let callback_address = resolve_gc_wii_apploader_callback_start_address(
            "gamecube machine",
            GcWiiApploaderCallbackKind::Main,
            "main",
            "the init or main phase",
            true,
            || Ok(0x8120_0060),
        )
        .unwrap();

        assert_eq!(callback_address, 0x8120_0060);
    }
}
