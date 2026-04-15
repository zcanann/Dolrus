use common_errors::DolrusError;

pub trait GcWiiApploaderBootstrapSurface {
    fn init_function_pointer_address(&self) -> u32;
    fn main_function_pointer_address(&self) -> u32;
    fn close_function_pointer_address(&self) -> u32;
    fn report_stub_address(&self) -> u32;
    fn report_stub_word_value(&self) -> u32;
    fn transfer_target_pointer_address(&self) -> u32;
    fn transfer_length_pointer_address(&self) -> u32;
    fn transfer_disc_offset_pointer_address(&self) -> u32;
}

pub fn seed_gc_wii_apploader_bootstrap_surface_words<Surface, WriteWord>(
    apploader_bootstrap_surface: &Surface,
    mut write_word: WriteWord,
) -> Result<(), DolrusError>
where
    Surface: GcWiiApploaderBootstrapSurface,
    WriteWord: FnMut(u32, u32) -> Result<(), DolrusError>,
{
    for callback_table_address in [
        apploader_bootstrap_surface.init_function_pointer_address(),
        apploader_bootstrap_surface.main_function_pointer_address(),
        apploader_bootstrap_surface.close_function_pointer_address(),
        apploader_bootstrap_surface.transfer_target_pointer_address(),
        apploader_bootstrap_surface.transfer_length_pointer_address(),
        apploader_bootstrap_surface.transfer_disc_offset_pointer_address(),
    ] {
        write_word(callback_table_address, 0)?;
    }

    write_word(
        apploader_bootstrap_surface.report_stub_address(),
        apploader_bootstrap_surface.report_stub_word_value(),
    )?;

    Ok(())
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;

    use super::{GcWiiApploaderBootstrapSurface, seed_gc_wii_apploader_bootstrap_surface_words};

    #[derive(Clone, Copy)]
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

    #[test]
    fn seeds_zeroed_callback_words_and_the_report_stub_word() {
        let apploader_bootstrap_surface = TestApploaderBootstrapSurface;
        let mut seeded_words = BTreeMap::new();

        seed_gc_wii_apploader_bootstrap_surface_words(&apploader_bootstrap_surface, |address, value| {
            seeded_words.insert(address, value);
            Ok(())
        })
        .unwrap();

        assert_eq!(seeded_words.len(), 7);
        assert_eq!(seeded_words[&0x8000_3100], 0);
        assert_eq!(seeded_words[&0x8000_3104], 0);
        assert_eq!(seeded_words[&0x8000_3108], 0);
        assert_eq!(seeded_words[&0x8130_0004], 0);
        assert_eq!(seeded_words[&0x8130_0008], 0);
        assert_eq!(seeded_words[&0x8130_000C], 0);
        assert_eq!(seeded_words[&0x8130_0000], 0x4E80_0020);
    }
}
