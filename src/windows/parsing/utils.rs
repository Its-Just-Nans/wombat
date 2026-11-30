//! utils functions for parsing

use std::{fmt::Display, ops::RangeInclusive};

/// read a u16
pub(crate) fn read_u16(buffer: &[u8], little_endian: bool) -> Result<(&[u8], u16), &'static str> {
    if buffer.len() < 2 {
        return Err("Buffer is not big enough to read u16");
    }
    let bytes = [buffer[0], buffer[1]];
    let num = if little_endian {
        u16::from_le_bytes(bytes)
    } else {
        u16::from_be_bytes(bytes)
    };
    Ok((&buffer[2..], num))
}

/// read a u32
pub(crate) fn read_u32(buffer: &[u8], little_endian: bool) -> Result<(&[u8], u32), &'static str> {
    if buffer.len() < 4 {
        return Err("Buffer is not big enough to read u32");
    }
    let bytes = [buffer[0], buffer[1], buffer[2], buffer[3]];
    let num = if little_endian {
        u32::from_le_bytes(bytes)
    } else {
        u32::from_be_bytes(bytes)
    };
    Ok((&buffer[4..], num))
}

/// read a u64
pub(crate) fn read_u64(buffer: &[u8], little_endian: bool) -> Result<(&[u8], u64), &'static str> {
    if buffer.len() < 8 {
        return Err("Buffer is not big enough to read u64");
    }
    let bytes = [
        buffer[0], buffer[1], buffer[2], buffer[3], buffer[4], buffer[5], buffer[6], buffer[7],
    ];
    let num = if little_endian {
        u64::from_le_bytes(bytes)
    } else {
        u64::from_be_bytes(bytes)
    };
    Ok((&buffer[8..], num))
}

/// read a fixed buffer
pub(crate) fn read_buffer<const N: usize>(buffer: &[u8]) -> Result<(&[u8], [u8; N]), &'static str> {
    if buffer.len() < N {
        return Err("Buffer is not big enough to read buffer");
    }
    let bytes = buffer[0..N]
        .try_into()
        .map_err(|_e| "Cannot convert buffer size")?;
    Ok((&buffer[N..], bytes))
}

/// Read a buffer of dynamic size
pub(crate) fn read_buffer_dyn(buffer: &[u8], size: usize) -> Result<(&[u8], &[u8]), &'static str> {
    if buffer.len() < size {
        return Err("Buffer is not big enough to read dynamic buffer");
    }

    Ok((&buffer[size..], &buffer[..size]))
}

#[derive(Debug)]
pub(crate) struct ParsingError {
    pub(crate) text: &'static str,
    pub(crate) pos: usize,
}

/// Stream of data
#[derive(Debug)]
pub(crate) struct Stream<'a> {
    /// all bytes
    pub bytes: &'a [u8],
    // pub start: usize,
    /// end index
    pub end: usize,
    pub length_headers: Vec<usize>,
    /// current position
    pub pos: usize,
}

impl<'a> Stream<'a> {
    /// Stream
    pub fn from_buffer(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            // start,
            end: bytes.len(),
            length_headers: Vec::new(),
            pos: 0,
        }
    }
    // /// New a stream
    // pub fn new(bytes: &'a [u8], _start: usize, end: usize) -> Self {
    //     Self {
    //         bytes,
    //         // start,
    //         end,
    //         length_headers: Vec::new(),
    //         pos: 0,
    //     }
    // }
    //
    // pub fn remaining(&self) -> usize {
    //     self.end.saturating_sub(self.pos)
    // }
    //
    // pub fn to_array(&self) -> &[u8] {
    //     &self.bytes[self.start..self.end]
    // }

    pub fn octet(&mut self) -> Option<u8> {
        if self.pos >= self.end {
            return None;
        }

        while self.length_headers.first() == Some(&self.pos) {
            self.pos += 1;
            self.length_headers.remove(0);
        }

        if self.pos >= self.end {
            return None;
        }

        let value = self.bytes[self.pos];
        self.pos += 1;

        Some(value)
    }

    pub fn uint(&mut self, n: usize) -> Option<u32> {
        let mut ret = 0u32;

        for _ in 0..n {
            ret = (ret << 8) | self.octet()? as u32;
        }

        Some(ret)
    }

    pub fn advance_by(&mut self, len: usize) -> Result<(), String> {
        if self.pos >= self.end {
            return Err("Cannot advance_by - no lon enough".into());
        }
        self.pos += len;
        Ok(())
    }

    pub fn utf8(&mut self, n: usize) -> Option<String> {
        let mut bytes = Vec::with_capacity(n);

        for _ in 0..n {
            bytes.push(self.octet()?);
        }

        String::from_utf8(bytes).ok()
    }

    // RFC 4880 4.2.2, 5.2.3.1
    pub fn variable_length_length(
        &mut self,
        support_partial: bool,
        mark: bool,
    ) -> Option<(usize, usize)> {
        let mut count = 0;
        let mut length = self.octet()? as usize;
        count += 1;

        if mark {
            self.length_headers.push(self.pos - 1);
        }

        if length < 192 {
            return Some((length, count));
        }

        if length < if support_partial { 224 } else { 255 } {
            length = ((length - 192) << 8) + self.octet()? as usize + 192;
            count += 1;

            if mark {
                self.length_headers.push(self.pos - 1);
            }

            return Some((length, count));
        }

        // Partial lengths
        if length < 255 {
            let next = 1usize << (length & 0x1f);
            let current_pos = self.pos;

            self.pos = self.pos.checked_add(next + 1)?;

            let (next_jump, new_count) = self.variable_length_length(support_partial, true)?;
            count += new_count;

            self.pos = current_pos;

            return Some((next + next_jump, count));
        }

        let a = self.uint(4)?;
        length = a as usize;
        count += 1;

        if mark {
            self.length_headers.push(self.pos - 1);
            self.length_headers.push(self.pos - 2);
            self.length_headers.push(self.pos - 3);
            self.length_headers.push(self.pos - 4);
        }

        Some((length, count))
    }

    // pub fn sub_parse<F>(&mut self, n: usize, f: F) -> bool
    // where
    //     F: FnOnce(&mut Self),
    // {
    //     let old_end = self.end;
    //     let old_start = self.start;
    //
    //     self.start = self.pos;
    //     self.end = self.pos.saturating_add(n).min(old_end);
    //
    //     f(self);
    //
    //     let incomplete = self.pos != self.end;
    //
    //     if incomplete {
    //         self.pos = self.end;
    //     }
    //
    //     self.start = old_start;
    //     self.end = old_end;
    //
    //     incomplete
    // }

    /// Read
    pub fn read<T: ReadFrom>(&mut self) -> Result<T, String> {
        T::read_from(self)
    }
    /// Read from be
    pub fn read_be<T: ReadFrom>(&mut self) -> Result<T, String> {
        T::read_from_be(self)
    }

    /// Read bytes
    pub fn read_bytes<const N: usize>(&mut self) -> Result<[u8; N], String> {
        let end = self.pos.checked_add(N).ok_or("Position overflow")?;

        if end > self.end {
            return Err("Unexpected end of stream".into());
        }

        let bytes = self.bytes[self.pos..end]
            .try_into()
            .map_err(|_| "Invalid byte length")?;

        self.pos = end;

        Ok(bytes)
    }

    /// read n bytes
    pub fn read_bytes_dyn(&mut self, n: usize) -> Result<Vec<u8>, String> {
        let end = self.pos.checked_add(n).ok_or("Position overflow")?;

        if end > self.end {
            return Err("Unexpected end of stream".into());
        }

        let bytes = self.bytes[self.pos..end].to_vec();

        self.pos = end;

        Ok(bytes)
    }
}

pub(crate) trait ReadFrom: Sized {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String>;
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String>;
}

impl ReadFrom for u8 {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(stream.read_bytes::<1>()?[0])
    }
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(stream.read_bytes::<1>()?[0])
    }
}

impl ReadFrom for u16 {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u16::from_le_bytes(stream.read_bytes::<2>()?))
    }
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u16::from_be_bytes(stream.read_bytes::<2>()?))
    }
}

impl ReadFrom for u32 {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u32::from_le_bytes(stream.read_bytes::<4>()?))
    }
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u32::from_be_bytes(stream.read_bytes::<4>()?))
    }
}

impl ReadFrom for u64 {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u64::from_le_bytes(stream.read_bytes::<8>()?))
    }
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        Ok(u64::from_be_bytes(stream.read_bytes::<8>()?))
    }
}

impl<const N: usize> ReadFrom for [u8; N] {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, String> {
        stream.read_bytes::<N>()
    }
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        stream.read_bytes::<N>()
    }
}

/// Display a value as Hex
pub(crate) trait DisplayHex {
    /// Display as hex
    fn display_hex(&self) -> String;
}

impl DisplayHex for u8 {
    fn display_hex(&self) -> String {
        format!("0x{self:02X}")
    }
}

impl DisplayHex for u16 {
    fn display_hex(&self) -> String {
        format!("0x{self:04X}")
    }
}

impl DisplayHex for u32 {
    fn display_hex(&self) -> String {
        format!("0x{self:08X}")
    }
}

impl DisplayHex for u64 {
    fn display_hex(&self) -> String {
        format!("0x{self:016X}")
    }
}

impl<const N: usize> DisplayHex for [u8; N] {
    fn display_hex(&self) -> String {
        self.iter().map(|b| format!("{b:02X}")).collect()
    }
}

/// Position and length
#[derive(Debug)]
pub(crate) struct StartAndSize {
    /// position
    pub(crate) pos: usize,
    /// length
    pub(crate) len: usize,
}

impl StartAndSize {
    /// New
    pub(crate) fn new(pos: usize, len: usize) -> Self {
        Self { pos, len }
    }
    /// Show ui
    pub(crate) fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        self.ui_with_offset(ui, 0)
    }
    /// Show ui with offset
    pub(crate) fn ui_with_offset(
        &self,
        ui: &mut egui::Ui,
        offset: usize,
    ) -> Option<RangeInclusive<usize>> {
        if ui.button("Show").clicked() {
            let start = self.pos.saturating_add(offset);
            let end = self.pos.saturating_add(self.len).saturating_sub(1);
            return Some(start..=end);
        }
        None
    }
}

/// Position and length
#[derive(Debug)]
pub(crate) struct StartAndValue<T> {
    /// position
    pub(crate) pos: usize,
    /// value
    pub(crate) value: T,
}

impl<T: ReadFrom> StartAndValue<T> {
    /// New
    pub(crate) fn try_parse(stream: &mut Stream<'_>) -> Result<Self, String> {
        let pos = stream.pos;
        let value = stream.read::<T>()?;
        Ok(Self { pos, value })
    }

    pub(crate) fn try_parse_be(stream: &mut Stream<'_>) -> Result<Self, String> {
        let pos = stream.pos;
        let value = stream.read_be::<T>()?;
        Ok(Self { pos, value })
    }
}

impl<T: Display> StartAndValue<T> {
    /// Show ui numeric
    pub(crate) fn ui_numeric(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        ui.label(self.value.to_string());
        if ui.button("Show").clicked() {
            let start = self.pos;
            let end = self
                .pos
                .saturating_add(std::mem::size_of::<T>())
                .saturating_sub(1);
            return Some(start..=end);
        }
        None
    }
}

impl<T: DisplayHex> StartAndValue<T> {
    /// Show ui as hex
    pub(crate) fn ui_hex(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        ui.label(self.value.display_hex());
        if ui.button("Show").clicked() {
            let start = self.pos;
            let end = self
                .pos
                .saturating_add(std::mem::size_of::<T>())
                .saturating_sub(1);
            return Some(start..=end);
        }
        None
    }
}

/// with inner
macro_rules! __with_inner {
    ($_ty:ty, $($tt:tt)*) => { $($tt)* };
}

pub(crate) use __with_inner;

/// Define a type and the methods
macro_rules! define_type {
    (
        $type_name:ident : $repr:ty {
            $(
                $value:literal = $variant:ident {
                    name = $name:literal
                    $(, inner = $inner:ty)?
                }
            )*
        }
    ) => {
        #[derive(Debug)]
        pub enum InnerType {
            $(
                $variant $(($inner))?,
            )*
        }

        paste::paste! {
            #[derive(Debug)]
            pub struct [<$type_name Value>] {
                pos: StartAndSize,
                pub value: $repr,
            }

            impl [<$type_name Value>] {
                pub fn name(&self) -> &'static str {
                    match self.value {
                        $(
                             $value => $name,
                        )*
                        _ => "Unkown"
                    }
                }

                pub fn try_parse_from_code(
                    code: $repr,
                    pl: StartAndSize,
                ) -> Result<Self, String> {
                    match code {
                        $(
                            $value => {
                                Ok(Self {
                                    pos: pl,
                                    value: code,
                                })
                            }
                        )*
                        _ => Err("Unknown type code".into()),
                    }
                }
                fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
                    let mut range = None;
                    ui.horizontal(|ui| {
                        ui.label(format!("0x{:02x} - ", self.value));
                        ui.label(self.name());
                        if let Some(r) = self.pos.ui(ui) {
                            range = Some(r);
                        }
                    });
                    range
                }
            }
        }

        #[derive(Debug)]
        pub struct $type_name {
            pub pos: StartAndSize,
            pub inner: InnerType,
        }

        impl $type_name {
            pub fn name(&self) -> &'static str {
                match &self.inner {
                    $(
                         define_type!(@pattern $variant $(, $inner)? ) => $name,
                    )*
                }
            }

            pub fn try_parse_from_code(
                reader: &mut Stream<'_>,
                code: $repr,
                pl: StartAndSize,
            ) -> Result<Self, String> {
                match code {
                    $(
                        $value => {
                            Ok(Self {
                                pos: pl,
                                inner: InnerType::$variant $(
                                    (<$inner>::try_parse(reader)?)
                                )?,
                            })
                        }
                    )*
                    _ => Err("Unknown type code".into()),
                }
            }

            // pub fn try_parse(
            //     reader: &mut Stream<'_>,
            // ) -> Result<Self, Box<dyn std::error::Error>> {
            //     let (pos, code) = reader.read::<$repr>()?;
            //
            //     match code {
            //         $(
            //             $value => {
            //                 Ok(Self {
            //                     pos,
            //                     inner: InnerType::$variant $(
            //                         (<$inner>::try_parse(reader)?)
            //                     )?,
            //                 })
            //             }
            //         )*
            //         _ => Err("Unknown type code".into()),
            //     }
            // }
            //
            pub fn repr(&self) -> $repr {
                match &self.inner {
                    $(
                         define_type!(@pattern $variant $(, $inner)? ) => $value,
                    )*
                }
            }

            /// Show ui title
            fn ui_title(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
                let mut range = None;
                ui.horizontal(|ui| {
                    ui.label(format!("0x{:02x} - ", self.repr()));
                    ui.label(self.name());
                    if let Some(r) = self.pos.ui(ui) {
                        range = Some(r);
                    }
                });
                range
            }
            /// Show ui
            fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
                use crate::windows::parsing::utils::__with_inner;
                let mut range = None;
                match &self.inner {
                    $(
                        InnerType::$variant $( (__with_inner!($inner, inner)) )? => {
                            // Only emitted when `inner = ...` was given
                            $( if let Some(r) = __with_inner!($inner, inner).ui(ui) {
                                range = Some(r);
                            })?
                        }
                    )*
                }
                range
            }
        }
    };

   (@pattern $variant:ident, $inner:ty) => {
        InnerType::$variant(_)
    };

    (@pattern $variant:ident) => {
        InnerType::$variant
    };
}
use bladvak::eframe::egui;
pub(crate) use define_type;
