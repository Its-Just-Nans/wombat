//! Edition

use std::sync::Arc;

use bladvak::{ErrorManager, eframe::egui};

use crate::WombatApp;

/// Edition data
#[derive(serde::Deserialize, serde::Serialize, Debug)]
pub(crate) struct Edition {
    /// is open
    pub(crate) is_open: bool,

    /// char to remove
    char_to_remove: u8,
}

impl Edition {
    /// New import data
    pub(crate) fn new() -> Self {
        Self {
            is_open: false,
            char_to_remove: 0,
        }
    }

    /// reset data
    pub(crate) fn reset(&mut self) {
        self.char_to_remove = 0;
    }
}

impl WombatApp {
    /// Show the ui
    pub(crate) fn edition_inner_ui(
        &mut self,
        ui: &mut egui::Ui,
        current_idx: usize,
        error_manager: &mut ErrorManager,
    ) {
        let Some(document) = self.documents.get_mut(current_idx) else {
            return;
        };
        let edition = &mut document.windows_data.edition;
        let binary_data = &mut document.binary_file;
        let selection_range = document.selection.range;
        let mut should_stale = false;
        ui.horizontal(|ui| {
            ui.label("Remove byte");
            ui.add(
                egui::DragValue::new(&mut edition.char_to_remove).custom_formatter(|n, _| {
                    #[allow(clippy::cast_possible_truncation)]
                    #[allow(clippy::cast_sign_loss)]
                    let v = n as u8;
                    format!("{v} (0x{v:02X})")
                }),
            );
            let ascii_char = self
                .display_settings
                .ascii_to_string(edition.char_to_remove);
            ui.label(ascii_char);
        });
        if ui.button("Delete").clicked() {
            if let Some(ve) = Arc::get_mut(binary_data) {
                let mut index = 0;

                ve.retain(|&x| {
                    let current_index = index;
                    index += 1;

                    let in_selection = match selection_range {
                        Some((start, end)) => current_index >= start && current_index <= end,
                        None => true,
                    };

                    !(in_selection && x == edition.char_to_remove)
                });
                should_stale = true;
            } else {
                error_manager.add_error("Cannot mutate the file");
            }
        }
        if should_stale {
            document.stale();
            document.selection.reset();
        }
    }

    /// Show the histogram ui
    pub(crate) fn edition_window_ui(
        &mut self,
        ui: &mut egui::Ui,
        current_idx: usize,
        error_manager: &mut ErrorManager,
    ) {
        let Some(doc) = self.documents.get_mut(current_idx) else {
            return;
        };
        let curr_open = doc.windows_data.edition.is_open;
        if curr_open {
            let mut is_open = curr_open;
            egui::Window::new("Edition")
                .open(&mut is_open)
                .vscroll(true)
                .show(ui.ctx(), |ui| {
                    self.edition_inner_ui(ui, current_idx, error_manager);
                });
            if is_open != curr_open {
                let Some(doc) = self.documents.get_mut(current_idx) else {
                    return;
                };
                doc.windows_data.edition.is_open = is_open;
            }
        }
    }
}
