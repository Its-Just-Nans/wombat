//! ICC profile
//!
//! <https://www.color.org/icc_specs2/>
//! <https://media.color.org/icc1-2022.pdf>
//! <https://archive.color.org/specification/ICC.2-2023.pdf>

use std::{fmt::Display, ops::RangeInclusive};

use bladvak::eframe::egui::{self, Id, collapsing_header::CollapsingState};

use crate::windows::parsing::utils::{
    LengthOf, ParsingError, ReadFrom, StartAndSize, StartAndValue, Stream, U32Be, U64Be,
    define_type, parsed_struct,
};

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
struct DateTimeNumber {
    year: u16,
    month: u16,
    day: u16,
    hours: u16,
    minutes: u16,
    seconds: u16,
}

impl ReadFrom for DateTimeNumber {
    fn read_from(s: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let buffer = s.read::<[u8; 12]>()?;
        Ok(Self {
            year: u16::from_be_bytes([buffer[0], buffer[1]]),
            month: u16::from_be_bytes([buffer[2], buffer[3]]),
            day: u16::from_be_bytes([buffer[4], buffer[5]]),
            hours: u16::from_be_bytes([buffer[6], buffer[7]]),
            minutes: u16::from_be_bytes([buffer[8], buffer[9]]),
            seconds: u16::from_be_bytes([buffer[10], buffer[11]]),
        })
    }
}

impl Display for DateTimeNumber {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let Self {
            year,
            month,
            day,
            hours,
            minutes,
            seconds,
        } = self;
        write!(
            f,
            "{year:04}-{month:02}-{day:02} {hours:02}h{minutes:02}m{seconds:02}s"
        )
    }
}

impl LengthOf for DateTimeNumber {
    const SIZE: usize = std::mem::size_of::<[u8; 12]>();
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
enum ColourSpace {
    Xyz,
    Lab,
    Luv,
    YCbr,
    Yxy,
    Rgb,
    Gray,
    Hsv,
    Hls,
    Cmyk,
    Cmy,
    Clr2,
    Clr3,
    Clr4,
    Clr5,
    Clr6,
    Clr7,
    Clr8,
    Clr9,
    ClrA,
    ClrB,
    ClrC,
    ClrD,
    ClrE,
    ClrF,
    Unknown([u8; 4]),
}

impl LengthOf for ColourSpace {
    const SIZE: usize = std::mem::size_of::<[u8; 4]>();
}

impl ReadFrom for ColourSpace {
    /// Try parse
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let colour_space = stream.read::<[u8; 4]>()?;
        let res = match &colour_space {
            b"XYZ " => Self::Xyz,
            b"Lab " => Self::Lab,
            b"Luv " => Self::Luv,
            b"YCbr" => Self::YCbr,
            b"Yxy " => Self::Yxy,
            b"RGB " => Self::Rgb,
            b"GRAY" => Self::Gray,
            b"HSV " => Self::Hsv,
            b"HLS " => Self::Hls,
            b"CMYK" => Self::Cmyk,
            b"CMY " => Self::Cmy,
            b"2CLR" => Self::Clr2,
            b"3CLR" => Self::Clr3,
            b"4CLR" => Self::Clr4,
            b"5CLR" => Self::Clr5,
            b"6CLR" => Self::Clr6,
            b"7CLR" => Self::Clr7,
            b"8CLR" => Self::Clr8,
            b"9CLR" => Self::Clr9,
            b"ACLR" => Self::ClrA,
            b"BCLR" => Self::ClrB,
            b"CCLR" => Self::ClrC,
            b"DCLR" => Self::ClrD,
            b"ECLR" => Self::ClrE,
            b"FCLR" => Self::ClrF,
            _ => Self::Unknown(colour_space),
        };
        Ok(res)
    }
}

impl Display for ColourSpace {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Xyz => write!(f, "nCIEXYZ or PCSXYZ"),
            Self::Lab => write!(f, "CIELAB or PCSLAB"),
            Self::Luv => write!(f, "CIELUV"),
            Self::YCbr => write!(f, "YCbCr"),
            Self::Yxy => write!(f, "CIEYxy"),
            Self::Rgb => write!(f, "RGB"),
            Self::Gray => write!(f, "GRAY"),
            Self::Hsv => write!(f, "HSV"),
            Self::Hls => write!(f, "HLS"),
            Self::Cmyk => write!(f, "CMYK"),
            Self::Cmy => write!(f, "CMY"),
            Self::Clr2 => write!(f, "2 colour"),
            Self::Clr3 => write!(f, "3 colour"),
            Self::Clr4 => write!(f, "4 colour"),
            Self::Clr5 => write!(f, "5 colour"),
            Self::Clr6 => write!(f, "6 colour"),
            Self::Clr7 => write!(f, "7 colour"),
            Self::Clr8 => write!(f, "8 colour"),
            Self::Clr9 => write!(f, "9 colour"),
            Self::ClrA => write!(f, "10 colour"),
            Self::ClrB => write!(f, "11 colour"),
            Self::ClrC => write!(f, "12 colour"),
            Self::ClrD => write!(f, "13 colour"),
            Self::ClrE => write!(f, "14 colour"),
            Self::ClrF => write!(f, "15 colour"),
            Self::Unknown(d) => write!(f, "unknown: {d:?}"),
        }
    }
}

struct XYZType {
    reserved: [u8; 4],
    x: u32,
    y: u32,
    z: u32,
}

#[derive(Debug)]
struct TagSignature([u8; 4]);

impl LengthOf for TagSignature {
    const SIZE: usize = std::mem::size_of::<[u8; 4]>();
}

impl Display for TagSignature {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}{}{}{}",
            self.0[0] as char, self.0[1] as char, self.0[2] as char, self.0[3] as char
        )
    }
}

impl ReadFrom for TagSignature {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let acsp_signature = stream.read::<[u8; 4]>()?;
        if &acsp_signature != b"acsp" {
            return Err(ParsingError::new("Incorrect acsp signature", stream.pos));
        }
        Ok(Self(acsp_signature))
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) struct Tag {
    signature: TagSignature,
    offset: u32,
    length: u32,
    inner: InnerTag,
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
struct LocalizedUnicodeData {
    first_record_lang_code: u16,
    first_record_country_code: u16,
    first_record_string_length: u32,
    first_record_string_offset: u32,
    value: String,
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
struct MultiLocalizedUnicodeData {
    /// Reserved data
    reserved: [u8; 4],
    /// number of records
    number_of_records: u32,
    /// record size
    record_size: u32,
    /// Values
    values: Vec<LocalizedUnicodeData>,
}

impl MultiLocalizedUnicodeData {
    /// Try to parse
    fn try_parse(s: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let reserved = s.read::<[u8; 4]>()?;
        if reserved != [0, 0, 0, 0] {
            return Err(ParsingError::new("Reserved is not empty", s.pos));
        }
        let number_of_records = s.read_be::<u32>()?;
        let record_size = s.read_be::<u32>()?;
        if record_size != 12 {
            return Err(ParsingError::new("Invalid record size", s.pos));
        }
        let mut values = Vec::new();
        for _ in 0..number_of_records {
            let first_record_lang_code = s.read_be::<u16>()?;
            let first_record_country_code = s.read_be::<u16>()?;
            let first_record_string_length = s.read_be::<u32>()?;
            let first_record_string_offset = s.read_be::<u32>()?;
            let value = s.read_bytes_dyn(first_record_string_length as usize)?;
            let value = String::from_utf8(value)
                .map_err(|_e| ParsingError::new("Failed to convert string", s.pos))?;

            values.push(LocalizedUnicodeData {
                first_record_lang_code,
                first_record_country_code,
                first_record_string_length,
                first_record_string_offset,
                value,
            });
        }
        let mluc = Self {
            reserved,
            number_of_records,
            record_size,
            values,
        };
        Ok(mluc)
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
enum InnerTag {
    MultiLocalizedUnicode(MultiLocalizedUnicodeData),
    Unknown,
    ParsingError(ParsingError),
}

impl InnerTag {
    /// ui
    fn ui(
        &self,
        ui: &mut egui::Ui,
        idx: usize,
        offset: u32,
        length: u32,
    ) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        CollapsingState::load_with_default_open(
            ui.ctx(),
            Id::unique(("inner_tag", self.signature(), idx)),
            false,
        )
        .show_header(ui, |ui| {
            ui.label(self.signature());
            if ui.button("Show").clicked() {
                let start = offset as usize;
                let end = start.saturating_add(length as usize).saturating_sub(1);
                range = Some(start..=end);
            }
        })
        .body(|ui| {
            ui.label(format!("{self:?}"));
        });
        range
    }

    /// signature
    fn signature(&self) -> &str {
        match self {
            Self::MultiLocalizedUnicode(_) => "mluc",
            Self::ParsingError(_pe) => "ERROR",
            Self::Unknown => "unknown",
        }
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) struct IccProfileData {
    header: IccProfileHeader,
    tags: Vec<Tag>,
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub enum IccVersion {
    Two,
    TwoDotOne,
    TwoDotFour,
    Four,
    FourDotTwo,
    FourDotThree,
    FourDotFour,
    Unknown(u32),
}

impl IccVersion {
    /// name
    fn name(&self) -> &'static str {
        match self {
            Self::Two => "2.0",
            Self::TwoDotOne => "2.1",
            Self::TwoDotFour => "2.4",
            Self::Four => "4.0",
            Self::FourDotTwo => "4.2",
            Self::FourDotThree => "4.3",
            Self::FourDotFour => "4.4",
            Self::Unknown(_s) => "Unknown",
        }
    }
}

impl LengthOf for IccVersion {
    const SIZE: usize = std::mem::size_of::<u32>();
}

impl ReadFrom for IccVersion {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let v = stream.read_be::<u32>()?;
        let res = match v {
            0x0200_0000 => Self::Two,
            0x0210_0000 => Self::TwoDotOne,
            0x0240_0000 => Self::TwoDotFour,
            0x0400_0000 => Self::Four,
            0x0420_0000 => Self::FourDotTwo,
            0x0430_0000 => Self::FourDotThree,
            0x0440_0000 => Self::FourDotFour,
            _ => Self::Unknown(v),
        };
        Ok(res)
    }
}

impl Display for IccVersion {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.name())
    }
}

define_type! {
    RenderingIntent: u32 {
        0 = Perceptual {
            name = "Perceptual"
        }
        1 = PublicKey {
            name = "Media-relative colorimetric"
        }
        2 = Saturation {
            name = "Saturation"
        }
        3 = ICCAbsoluteColorimetric {
            name = "ICC-absolute colorimetric"
        }
        _ = Unknown {
            name = "Unknown"
        }
    }
}

impl LengthOf for RenderingIntent {
    const SIZE: usize = std::mem::size_of::<u32>();
}

impl ReadFrom for RenderingIntent {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let pos = stream.pos;
        let v = stream.read_be::<u32>()?;
        let v = RenderingIntent::try_parse_from_code(stream, v, StartAndSize::new(pos, 4))?;
        Ok(v)
    }
}

impl Display for RenderingIntent {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} (0x{:02X})", self.name(), self.repr())
    }
}

parsed_struct! {
    IccProfileHeader {
        field = size: U32Be
        check = check_size

        field = preferred_cmm: [u8; 4]
        ui = ui_hex

        field = profile_version: IccVersion
        field = profile_class: [u8; 4]
        ui = ui_hex

        field = colour_space: ColourSpace
        field = pcs: [u8; 4]
        ui = ui_hex

        field = date_created: DateTimeNumber
        field = acsp_signature: TagSignature
        field = primary_signature: [u8; 4]
        ui = ui_hex

        field = profile_flag: U32Be
        field = device_manufacturer: [u8; 4]
        ui = ui_hex

        field = device_model: [u8; 4]
        ui = ui_hex

        field = device_attributes: U64Be
        field = rendering_intent: RenderingIntent
        field = xyz_nums: [u8; 12]
        ui = ui_hex

        field = profile_creator: [u8; 4]
        ui = ui_hex

        field = profile_id: [u8; 16]
        ui = ui_hex

        field = spectral_pcs: [u8; 4]
        ui = ui_hex

        field = spectral_wavelength: [u8; 6]
        ui = ui_hex

        field = bi_spectral_wavelength: [u8; 6]
        ui = ui_hex

        field = mcs_signature: U32Be
        field = profile_sub_class: [u8; 4]
        ui = ui_hex

        field = reserved: U32Be
        check = check_reserved
    }
}

/// check size
fn check_size(v: &StartAndValue<U32Be>, stream: &mut Stream<'_>) -> Result<(), ParsingError> {
    if (v.value.0 as usize) != stream.end {
        return Err(ParsingError::new(
            "Incorrect length of ICC profile",
            stream.pos,
        ));
    }
    Ok(())
}
/// check reserved
fn check_reserved(v: &StartAndValue<U32Be>, stream: &mut Stream<'_>) -> Result<(), ParsingError> {
    if (v.value.0 as usize) != 0 {
        return Err(ParsingError::new("Reserved should be 0", stream.pos));
    }
    Ok(())
}

impl IccProfileData {
    /// Try to parse the profile
    pub(crate) fn try_parse(binary_file: &[u8]) -> Result<Self, ParsingError> {
        let mut stream = Stream::from_buffer(binary_file);
        let header = IccProfileHeader::read_from(&mut stream)?;
        let tag_table_len = stream.read_be::<u32>()?;
        let mut tags = Vec::new();
        for _idx in 0..tag_table_len {
            let signature = stream.read::<[u8; 4]>()?;
            let signature = TagSignature(signature);
            let offset = stream.read_be::<u32>()?;
            let length = stream.read_be::<u32>()?;
            let start = offset as usize;
            let end = offset as usize + length as usize;
            let inner = match binary_file.get(start..end) {
                Some(tag_section) if tag_section.get(0..4) == Some(b"mluc") => {
                    let mut stream = Stream::from_buffer(&tag_section[4..]);
                    match MultiLocalizedUnicodeData::try_parse(&mut stream) {
                        Ok(mluc) => InnerTag::MultiLocalizedUnicode(mluc),
                        Err(err) => InnerTag::ParsingError(err),
                    }
                }
                _ => InnerTag::Unknown,
            };
            let tag = Tag {
                signature,
                offset,
                length,
                inner,
            };
            tags.push(tag);
        }
        Ok(Self { header, tags })
    }

    /// Show ui of tag table
    pub(crate) fn ui_tag_table(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        let state =
            CollapsingState::load_with_default_open(ui.ctx(), Id::unique("icc_tag_table"), false);
        let rep = state.show_header(ui, |ui| {
            let len = self.tags.len();
            ui.label(format!("Tag table ({len})"));

            if ui.button("👁️").clicked() {
                let start = 128_usize;
                let end = start.saturating_add(12 * len).saturating_sub(1);
                range = Some(start..=end);
            }
        });

        rep.body(|ui| {
            ui.horizontal(|ui| {
                ui.label("Length");
                if ui.button("👁️").clicked() {
                    let start = 128_usize;
                    let end = start.saturating_add(4 - 1);
                    range = Some(start..=end);
                }
            });
            egui::Grid::new("tag_table_content")
                .striped(true)
                .show(ui, |ui| {
                    ui.label("Signature");
                    ui.label("Offset");
                    ui.label("Length");
                    ui.label("");
                    ui.end_row();
                    for (idx, one_tag) in self.tags.iter().enumerate() {
                        ui.horizontal(|ui| {
                            ui.label(format!("{}", one_tag.signature));
                            if ui.button("👁️").clicked() {
                                let start = 128_usize.saturating_add(4).saturating_add(idx * 12);
                                let end = start.saturating_add(4 - 1);
                                range = Some(start..=end);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(format!("{}", one_tag.offset));
                            if ui.button("👁️").clicked() {
                                let start = 128_usize
                                    .saturating_add(4)
                                    .saturating_add(idx * 12)
                                    .saturating_add(4);
                                let end = start.saturating_add(4 - 1);
                                range = Some(start..=end);
                            }
                        });
                        ui.horizontal(|ui| {
                            ui.label(format!("{}", one_tag.length));
                            if ui.button("👁️").clicked() {
                                let start = 128_usize
                                    .saturating_add(4)
                                    .saturating_add(idx * 12)
                                    .saturating_add(4)
                                    .saturating_add(4);
                                let end = start.saturating_add(4 - 1);
                                range = Some(start..=end);
                            }
                        });
                        if ui.button("Show").clicked() {
                            let start = 128_usize.saturating_add(4).saturating_add(idx * 12);
                            let end = start.saturating_add(12 - 1);
                            range = Some(start..=end);
                        }
                        ui.end_row();
                    }
                });
        });
        range
    }

    /// Show ui
    pub(crate) fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        let state = CollapsingState::load_with_default_open(
            ui.ctx(),
            Id::unique("icc_profile_header"),
            false,
        );
        let rep = state.show_header(ui, |ui| {
            ui.label("Profile header");
            if ui.button("👁️").clicked() {
                let start = 0_usize;
                let end = start.saturating_add(128 - 1);
                range = Some(start..=end);
            }
        });

        rep.body(|ui| {
            if let Some(r) = self.header.ui(ui) {
                range = Some(r);
            }
        });

        if self.tags.is_empty() {
            ui.label("No tags");
        } else {
            if let Some(r) = self.ui_tag_table(ui) {
                range = Some(r);
            }
            let state =
                CollapsingState::load_with_default_open(ui.ctx(), Id::unique("icc_content"), false);
            let rep = state.show_header(ui, |ui| {
                ui.label("Profile content");
            });

            rep.body(|ui| {
                for (idx, one_tag) in self.tags.iter().enumerate() {
                    ui.horizontal(|ui| {
                        ui.label(format!("{}", one_tag.signature));
                        ui.label(format!("offset = {}", one_tag.offset));
                        ui.label(format!("length = {}", one_tag.length));
                        if ui.button("Show").clicked() {
                            let start = 128_usize.saturating_add(4).saturating_add(idx * 12);
                            let end = start.saturating_add(12).saturating_sub(1);
                            range = Some(start..=end);
                        }
                    });
                    if let Some(r) = one_tag.inner.ui(ui, idx, one_tag.offset, one_tag.length) {
                        range = Some(r);
                    }
                }
            });
        }
        range
    }
}
