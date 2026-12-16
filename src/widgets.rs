use eframe::egui::{self, Key};

/// Escape empties a search field and keeps the keyboard focus in it, as in macOS search fields.
/// In an empty field, Escape only drops the focus, which egui does itself.
pub fn cleared_by_escape(ui: &egui::Ui, field: &egui::Response, text: &mut String) -> bool {
    let cleared =
        !text.is_empty() && field.lost_focus() && ui.input(|input| input.key_pressed(Key::Escape));
    if cleared {
        text.clear();
        field.request_focus();
    }
    cleared
}

#[cfg(test)]
mod tests {
    use super::*;
    use egui_native_look as look;

    /// Shows a search field for one frame, and returns whether Escape cleared it and whether it has the focus.
    fn frame(ctx: &egui::Context, text: &mut String, keys: &[Key], focus: bool) -> (bool, bool) {
        let events = keys
            .iter()
            .map(|&key| egui::Event::Key {
                key,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: egui::Modifiers::NONE,
            })
            .collect();
        let input = egui::RawInput {
            events,
            ..Default::default()
        };
        let mut result = (false, false);
        let mut output = ctx.run_ui(input, |ui| {
            let field = ui.add(look::TextField::new(text).search().id_salt("field"));
            if focus {
                field.request_focus();
            }
            let cleared = cleared_by_escape(ui, &field, text);
            result = (cleared, field.has_focus());
        });
        // epaint panics when texture changes are dropped without being handled.
        output.textures_delta.clear();
        result
    }

    #[test]
    fn escape_clears_the_focused_field_then_drops_the_focus() {
        let ctx = egui::Context::default();
        look::install(&ctx, look::Theme::system());
        let mut text = "cargo".to_owned();
        assert_eq!(
            frame(&ctx, &mut text, &[Key::Escape], false),
            (false, false),
            "a field without the focus keeps its text"
        );
        frame(&ctx, &mut text, &[], true);
        assert_eq!(frame(&ctx, &mut text, &[], false), (false, true));
        assert_eq!(text, "cargo");
        assert_eq!(
            frame(&ctx, &mut text, &[Key::Escape], false),
            (true, true),
            "the field is empty and keeps the focus"
        );
        assert_eq!(text, "");
        assert_eq!(
            frame(&ctx, &mut text, &[Key::Escape], false),
            (false, false)
        );
    }
}
