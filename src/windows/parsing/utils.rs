//! Utils functions for parsing

#![allow(unused)]

use bladvak::eframe::egui;
use std::{fmt::Display, ops::RangeInclusive};

/// Parsing error
#[derive(Debug)]
pub(crate) struct ParsingError {
    /// text of error
    pub(crate) text: &'static str,
    /// position of error
    pub(crate) pos: usize,
}

impl ParsingError {
    /// new
    pub(crate) fn new(text: &'static str, pos: usize) -> Self {
        Self { text, pos }
    }
}

impl Display for ParsingError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "Parsing error {}: (pos: {})", self.text, self.pos)
    }
}

/// Stream of data
#[derive(Debug)]
pub(crate) struct Stream<'a> {
    /// all bytes
    pub bytes: &'a [u8],
    /// end index
    pub end: usize,
    /// TODO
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

    /// Get a u8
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

    /// TODO
    pub fn uint(&mut self, n: usize) -> Option<u32> {
        let mut ret = 0u32;

        for _ in 0..n {
            ret = (ret << 8) | u32::from(self.octet()?);
        }

        Some(ret)
    }

    /// Advance stream
    pub fn advance_by(&mut self, len: usize) -> Result<(), ParsingError> {
        if self.pos >= self.end {
            return Err(ParsingError::new(
                "Cannot advance_by - no long enough",
                self.pos,
            ));
        }
        self.pos += len;
        Ok(())
    }

    /// Get a string from the bytes
    pub fn utf8(&mut self, n: usize) -> Option<String> {
        let mut bytes = Vec::with_capacity(n);

        for _ in 0..n {
            bytes.push(self.octet()?);
        }

        String::from_utf8(bytes).ok()
    }

    /// RFC 4880 4.2.2, 5.2.3.1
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
    pub fn read<T: ReadFrom>(&mut self) -> Result<T, ParsingError> {
        T::read_from(self)
    }

    /// Read from le
    pub fn read_le<T: ReadFromLe>(&mut self) -> Result<T, ParsingError> {
        T::read_from_le(self)
    }
    /// Read from be
    pub fn read_be<T: ReadFromBe>(&mut self) -> Result<T, ParsingError> {
        T::read_from_be(self)
    }

    /// Read bytes
    pub fn read_bytes<const N: usize>(&mut self) -> Result<[u8; N], ParsingError> {
        let end = self
            .pos
            .checked_add(N)
            .ok_or_else(|| ParsingError::new("Position overflow", self.pos))?;

        if end > self.end {
            return Err(ParsingError::new("Unexpected end of stream", self.pos));
        }

        let bytes = self.bytes[self.pos..end]
            .try_into()
            .map_err(|_| ParsingError::new("Invalid byte length", self.pos))?;

        self.pos = end;

        Ok(bytes)
    }

    /// read n bytes
    pub fn read_bytes_dyn(&mut self, n: usize) -> Result<Vec<u8>, ParsingError> {
        let end = self
            .pos
            .checked_add(n)
            .ok_or_else(|| ParsingError::new("Position overflow", self.pos))?;

        if end > self.end {
            return Err(ParsingError::new("Unexpected end of stream", self.pos));
        }

        let bytes = self.bytes[self.pos..end].to_vec();

        self.pos = end;

        Ok(bytes)
    }

    /// Read bytes until delimiter
    pub fn read_bytes_until_byte(&mut self, delimiter: u8) -> Result<Vec<u8>, ParsingError> {
        let remaining = &self.bytes[self.pos..self.end];

        let len = remaining
            .iter()
            .position(|&b| b == delimiter)
            .ok_or_else(|| ParsingError::new("Delimiter not found", self.pos))?;

        let bytes = remaining[..len].to_vec();

        self.pos += len + 1; // Also consume delimiter

        Ok(bytes)
    }
}

/// Define a new type
macro_rules! define_newtypes {
    ($($name:ident($inner:ty)),* $(,)?) => {
        $(
            #[derive(Debug, Clone, Copy, PartialEq, Eq)]
            #[repr(transparent)]
            pub(crate) struct $name(pub(crate) $inner);

            impl Display for $name {
                fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                    write!(f, "{}", self.0)
                }
            }

            impl LengthOf for $name {
                const SIZE: usize = std::mem::size_of::<$inner>();
            }

        )*
    };
}

define_newtypes! {
    U16Le(u16),
    U16Be(u16),
    U32Le(u32),
    U32Be(u32),
    U64Le(u64),
    U64Be(u64),
}

/// Length of trait
pub(crate) trait LengthOf: Sized {
    /// Size of a the struct
    const SIZE: usize;
}

/// Read from trait
pub(crate) trait ReadFrom: Sized {
    /// Read from
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError>;
}

/// Read from le trait
pub(crate) trait ReadFromLe: Sized {
    /// Read from le
    fn read_from_le(stream: &mut Stream<'_>) -> Result<Self, ParsingError>;
}

/// Read from be trait
pub(crate) trait ReadFromBe: Sized {
    /// Read from be
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, ParsingError>;
}

impl ReadFrom for u8 {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(stream.read_bytes::<1>()?[0])
    }
}

impl LengthOf for u8 {
    const SIZE: usize = std::mem::size_of::<u8>();
}

impl ReadFromLe for u16 {
    fn read_from_le(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u16::from_le_bytes(stream.read_bytes::<2>()?))
    }
}
impl ReadFrom for U16Le {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u16::from_le_bytes(stream.read_bytes::<2>()?)))
    }
}
impl ReadFromBe for u16 {
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u16::from_be_bytes(stream.read_bytes::<2>()?))
    }
}
impl ReadFrom for U16Be {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u16::from_be_bytes(stream.read_bytes::<2>()?)))
    }
}

impl ReadFromLe for u32 {
    fn read_from_le(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u32::from_le_bytes(stream.read_bytes::<4>()?))
    }
}
impl ReadFrom for U32Le {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u32::from_le_bytes(stream.read_bytes::<4>()?)))
    }
}
impl ReadFromBe for u32 {
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u32::from_be_bytes(stream.read_bytes::<4>()?))
    }
}

impl ReadFrom for U32Be {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u32::from_be_bytes(stream.read_bytes::<4>()?)))
    }
}

impl ReadFromLe for u64 {
    fn read_from_le(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u64::from_le_bytes(stream.read_bytes::<8>()?))
    }
}
impl ReadFrom for U64Le {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u64::from_le_bytes(stream.read_bytes::<8>()?)))
    }
}

impl ReadFromBe for u64 {
    fn read_from_be(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(u64::from_be_bytes(stream.read_bytes::<8>()?))
    }
}
impl ReadFrom for U64Be {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        Ok(Self(u64::from_be_bytes(stream.read_bytes::<8>()?)))
    }
}

impl<const N: usize> ReadFrom for [u8; N] {
    fn read_from(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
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
        use std::fmt::Write;

        self.iter().fold(String::new(), |mut s, b| {
            let _ = write!(&mut s, "{b:02X}"); // ignore unwrap because writing to string
            s
        })
    }
}

impl<const N: usize> LengthOf for [u8; N] {
    const SIZE: usize = std::mem::size_of::<[u8; N]>();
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

impl<T: LengthOf> StartAndValue<T> {
    /// Show the button
    #[inline]
    fn show_button(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        if ui.button("Show").clicked() {
            let start = self.pos;
            let end = self.pos.saturating_add(T::SIZE).saturating_sub(1);
            return Some(start..=end);
        }
        None
    }
}

impl<T: ReadFrom> StartAndValue<T> {
    /// New
    pub(crate) fn try_parse(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let pos = stream.pos;
        let value = stream.read::<T>()?;
        Ok(Self { pos, value })
    }
}

impl<T: Display + LengthOf> StartAndValue<T> {
    /// Show ui numeric
    pub(crate) fn ui_numeric(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        ui.label(self.value.to_string());
        self.show_button(ui)
    }
}

impl<T: DisplayHex + LengthOf> StartAndValue<T> {
    /// Show ui as hex
    pub(crate) fn ui_hex(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        ui.label(self.value.display_hex());
        self.show_button(ui)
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
                        _ => "Unknown"
                    }
                }

                pub fn try_parse_from_code(
                    code: $repr,
                    pl: StartAndSize,
                ) -> Result<Self, ParsingError> {
                    match code {
                        $(
                            $value => {
                                Ok(Self {
                                    pos: pl,
                                    value: code,
                                })
                            }
                        )*
                        _ => Err(ParsingError::new("Unknown type code".into(), 0)),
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
                stream: &mut Stream<'_>,
                code: $repr,
                pl: StartAndSize,
            ) -> Result<Self, ParsingError> {
                match code {
                    $(
                        $value => {
                            Ok(Self {
                                pos: pl,
                                inner: InnerType::$variant $(
                                    (<$inner>::try_parse(stream)?)
                                )?,
                            })
                        }
                    )*
                    _ => Err(ParsingError::new("Unknown type code", stream.pos)),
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
pub(crate) use define_type;

/// define a type to parse
macro_rules! parsed_struct {
    // ---- Start a new field, or finish -------------------------------------
        (@field $name:ident [$($done:tt)*] field = $f:ident : $($rest:tt)*) => {
            parsed_struct!(@ty $name [$($done)*] $f [] $($rest)*);
        };
        (@field $name:ident [$($done:tt)*]) => {
            parsed_struct!(@emit $name [$($done)*]);
        };

        // ---- Collect the type's tokens until `name`, `ui`, `check`, `field` or the end
        // Defaults: ui = ui_numeric, no check, name = stringify!(field ident).
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*] name $($rest:tt)*) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [ui_numeric] [] [stringify!($f)] name $($rest)*);
        };
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*] ui $($rest:tt)*) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [ui_numeric] [] [stringify!($f)] ui $($rest)*);
        };
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*] check $($rest:tt)*) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [ui_numeric] [] [stringify!($f)] check $($rest)*);
        };
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*] field $($rest:tt)*) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [ui_numeric] [] [stringify!($f)] field $($rest)*);
        };
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*]) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [ui_numeric] [] [stringify!($f)]);
        };
        (@ty $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*] $next:tt $($rest:tt)*) => {
            parsed_struct!(@ty $name [$($d)*] $f [$($ty)* $next] $($rest)*);
        };

        // ---- Optional `name = ...` / `ui = ...` / `check = ...` (any order) ----
        (@opts $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*]
            [$ui:ident] [$($c:ident)?] [$($n:tt)*]
            name = $nn:literal $($rest:tt)*
        ) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [$ui] [$($c)?] [$nn] $($rest)*);
        };
        (@opts $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*]
            [$ui:ident] [$($c:ident)?] [$($n:tt)*]
            ui = $nu:ident $($rest:tt)*
        ) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [$nu] [$($c)?] [$($n)*] $($rest)*);
        };
        (@opts $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*]
            [$ui:ident] [$($c:ident)?] [$($n:tt)*]
            check = $nc:ident $($rest:tt)*
        ) => {
            parsed_struct!(@opts $name [$($d)*] $f [$($ty)*] [$ui] [$nc] [$($n)*] $($rest)*);
        };
        // Nothing more for this field: store it and go to the next one.
        (@opts $name:ident [$($d:tt)*] $f:ident [$($ty:tt)*]
            [$ui:ident] [$($c:ident)?] [$($n:tt)*]
            $($rest:tt)*
        ) => {
            parsed_struct!(@field $name
                [$($d)* { $f ; [$($ty)*] ; $ui ; [$($c)?] ; [$($n)*] }]
                $($rest)*
            );
        };

        // ---- Emit everything ---------------------------------------------------
        (@emit $name:ident [$({
            $f:ident ; [$($ty:tt)*] ; $ui:ident ; [$($c:ident)?] ; [$($n:tt)*]
        })*]) => {
        #[derive(Debug)]
        pub(crate) struct $name {
            $( $f: StartAndValue<$($ty)*>, )*
        }

        impl ReadFrom for $name {
            fn read_from(s: &mut Stream<'_>) -> Result<Self, ParsingError> {
                $(
                    let $f = StartAndValue::try_parse(s)?;
                    $( $c(&$f, s)?; )?
                )*
                Ok(Self { $($f),* })
            }
        }

        impl $name {
            pub(crate) fn ui(
                &self,
                ui: &mut egui::Ui,
            ) -> Option<std::ops::RangeInclusive<usize>> {
                let mut range = None;
                $(
                    ui.horizontal(|ui| {
                        ui.label($($n)*);
                        if let Some(r) = self.$f.$ui(ui) {
                            range = Some(r);
                        }
                    });
                )*
                range
            }
        }
    };

    // ---- Entry point (keep last) -------------------------------------------
    ($name:ident { $($body:tt)* }) => {
        parsed_struct!(@field $name [] $($body)*);
    };
}
pub(crate) use parsed_struct;
