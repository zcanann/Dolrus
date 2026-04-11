use crate::ui::fonts::font_set::FontSet;
use eframe::egui::{Context, FontData, FontDefinitions, FontFamily};

static FONT_NOTO_SANS: &[u8] = include_bytes!("../../../fonts/NotoSans.ttf");

pub struct FontLibrary {
    pub font_noto_sans: FontSet,
}

impl FontLibrary {
    pub fn new(context: &Context) -> Self {
        let mut fonts = FontDefinitions::default();

        Self::register_font(&mut fonts, "noto_sans", FONT_NOTO_SANS);

        context.set_fonts(fonts);

        Self {
            font_noto_sans: FontSet::new(FontFamily::Name("noto_sans".into()), 13.0, 14.0, 14.0),
        }
    }

    fn register_font(
        fonts: &mut FontDefinitions,
        name: &str,
        data: &'static [u8],
    ) {
        fonts
            .font_data
            .insert(name.to_owned(), FontData::from_static(data).into());
        fonts
            .families
            .insert(FontFamily::Name(name.into()), vec![name.to_owned()]);
    }
}
