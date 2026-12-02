//! Parsing

#![cfg(feature = "parsing")]

mod asc;
mod cert;
mod icc;
pub(crate) mod jpg;
mod mp4;
mod pdf;
mod pmtiles;
pub(crate) mod png;
mod raw;
mod utils;
mod xml;
mod zip;

use bladvak::eframe::egui;
use bladvak::errors::ErrorManager;
use std::ops::RangeInclusive;
use std::path::Path;
use std::sync::Arc;

use crate::WombatApp;
use crate::document::Document;
use crate::format::FileFormat;
use crate::windows::parsing::asc::AscData;
use crate::windows::parsing::cert::CertData;
use crate::windows::parsing::icc::IccProfileData;
use crate::windows::parsing::jpg::JpgData;
use crate::windows::parsing::mp4::Mp4Data;
use crate::windows::parsing::pdf::PdfData;
use crate::windows::parsing::pmtiles::PmTilesData;
use crate::windows::parsing::png::{PngData, PngDataViewer};
use crate::windows::parsing::raw::RawType;
use crate::windows::parsing::xml::XmlData;
use crate::windows::parsing::zip::ZipData;

/// Histogram data cache
#[derive(Default, Debug)]
pub(crate) enum ParsingCache {
    /// png data cached
    Png((PngDataViewer, PngData)),
    /// jpg data cached
    Jpg(JpgData),
    /// xml data cached
    Xml(XmlData),
    /// cert data cached
    Cert(CertData),
    /// mp4 data cached
    Mp4(Mp4Data),
    /// zip data cached
    Zip(ZipData),
    /// pmtiles
    PmTiles(PmTilesData),
    /// Pdf
    Pdf(PdfData),
    /// Message
    Message(String),
    /// Raw type
    RawType(RawType),
    /// Raw type
    Asc(AscData),
    /// ICC
    Icc(Box<IccProfileData>),
    /// Error
    ErrorMessage(String),
    /// no cache
    #[default]
    Empty,
}

impl ParsingCache {
    /// parse to create cache
    fn parse(binary_file: &Arc<Vec<u8>>, file_info: FileFormat, filename: &Path) -> Self {
        let filename_ext = filename.extension().unwrap_or_default().to_string_lossy();
        for extension in &[file_info.extension(), &filename_ext] {
            if let Some(parsing_cache) = Self::parse_from_extension(binary_file.clone(), extension)
            {
                return parsing_cache;
            }
        }
        if let Some(parsed) = RawType::parse(binary_file.as_ref().as_slice()) {
            return ParsingCache::RawType(parsed);
        }
        ParsingCache::Empty
    }

    /// parse to create cache
    fn parse_from_extension(binary_file: Arc<Vec<u8>>, extension: &str) -> Option<Self> {
        let binary_data = &binary_file;
        let parsing_cache = match extension {
            "png" => {
                let parsed = match PngData::try_parse(binary_data) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Png((PngDataViewer::default(), parsed))
            }
            "xml" | "svg" | "html" => {
                let parsed = XmlData::parse(binary_data);
                ParsingCache::Xml(parsed)
            }
            "crt" => {
                let parsed = match CertData::try_parse(binary_data, false) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Cert(parsed)
            }
            "der" => {
                let parsed = match CertData::try_parse(binary_data, true) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Cert(parsed)
            }
            "jpg" => {
                let parsed = match JpgData::try_parse(binary_data) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Jpg(parsed)
            }
            "mp4" => {
                let parsed = match Mp4Data::try_parse(binary_data) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Mp4(parsed)
            }
            "zip" => {
                let parsed = match ZipData::try_parse(binary_data) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Zip(parsed)
            }
            "qoi" => ParsingCache::Message("A QOI (Quite OK Image) image".to_string()),
            "pmtiles" => {
                let parsed = match PmTilesData::try_parse(binary_data) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };

                ParsingCache::PmTiles(parsed)
            }
            "pdf" => {
                let parsed = match PdfData::try_parse(binary_file) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Pdf(parsed)
            }
            "asc" => {
                let parsed = match AscData::try_parse(&binary_file) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err)),
                };
                ParsingCache::Asc(parsed)
            }
            "icc" => {
                let parsed = match IccProfileData::try_parse(&binary_file) {
                    Ok(parsed) => parsed,
                    Err(err) => return Some(ParsingCache::ErrorMessage(err.to_string())),
                };
                ParsingCache::Icc(Box::new(parsed))
            }
            _ => {
                return None;
            }
        };
        Some(parsing_cache)
    }
}

/// Histogram data
#[derive(serde::Deserialize, serde::Serialize, Debug)]
pub(crate) struct Parsing {
    /// is open
    pub(crate) is_open: bool,

    #[serde(skip)]
    /// cached data
    pub(crate) cache: ParsingCache,
}

impl Parsing {
    /// New import data
    pub(crate) fn new() -> Self {
        Self {
            is_open: false,
            cache: ParsingCache::Empty,
        }
    }

    /// reset data
    pub(crate) fn reset(&mut self) {
        self.cache = ParsingCache::Empty;
    }
}

impl WombatApp {
    /// Show ui
    pub(crate) fn show_parsing_inner_ui(
        &mut self,
        ui: &mut egui::Ui,
        current_idx: usize,
        error_manager: &mut ErrorManager,
    ) -> (Option<RangeInclusive<usize>>, Option<Document>) {
        let Some(document) = self.documents.get_mut(current_idx) else {
            return (None, None);
        };
        ui.label(format!(
            "Name: {} ({}) - {}",
            document.file_format.name(),
            document.file_format.mime(),
            document.file_format.extension()
        ));
        ui.separator();
        if matches!(document.windows_data.parsing.cache, ParsingCache::Empty) {
            let binary_file = &document.binary_file;
            document.windows_data.parsing.cache =
                ParsingCache::parse(binary_file, document.file_format, &document.filename);
        }
        let parsing_cache = &mut document.windows_data.parsing.cache;
        let selection = match parsing_cache {
            ParsingCache::Png((viewer, data)) => {
                return viewer.ui(ui, data, &document.binary_file, error_manager);
            }
            ParsingCache::Jpg(data) => data.ui(ui),
            ParsingCache::Xml(data) => data.ui(ui),
            ParsingCache::Cert(data) => data.ui(ui),
            ParsingCache::Mp4(data) => data.ui(ui),
            ParsingCache::Zip(_) => self.parsing_ui_zip(ui),
            ParsingCache::PmTiles(data) => data.ui(ui),
            ParsingCache::Pdf(data) => data.ui(ui),
            ParsingCache::RawType(data) => data.ui(ui, &document.binary_file),
            ParsingCache::Asc(data) => {
                return data.ui(ui, &document.binary_file, error_manager);
            }
            ParsingCache::Icc(data) => {
                return (data.ui(ui), None);
            }
            ParsingCache::Message(str) => {
                ui.label(&*str);
                None
            }
            ParsingCache::ErrorMessage(err) => {
                ui.label(&*err);
                None
            }
            ParsingCache::Empty => {
                ui.label("No data");
                None
            }
        };
        (selection, None)
    }

    /// Show window ui
    pub(crate) fn show_parsing_window_ui(
        &mut self,
        ui: &mut egui::Ui,
        error_manager: &mut ErrorManager,
        current_idx: usize,
    ) -> (Option<RangeInclusive<usize>>, Option<Document>) {
        let is_open = self
            .documents
            .get_mut(current_idx)
            .is_some_and(|d| d.windows_data.parsing.is_open);
        if is_open {
            let mut is_open = is_open;
            let mut ret = (None, None);
            egui::Window::new("Parsing")
                .open(&mut is_open)
                .vscroll(true)
                .show(ui.ctx(), |ui| {
                    ret = self.show_parsing_inner_ui(ui, current_idx, error_manager);
                });
            if let Some(document) = self.documents.get_mut(current_idx) {
                document.windows_data.parsing.is_open = is_open;
            }
            return ret;
        }
        (None, None)
    }
}
