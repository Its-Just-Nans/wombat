//! utils functions for parsing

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

macro_rules! __with_inner {
    ($_ty:ty, $($tt:tt)*) => { $($tt)* };
}
pub(crate) use __with_inner;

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

        #[derive(Debug)]
        pub struct $type_name {
            pub pos: usize,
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
                pos: usize,
            ) -> Result<Self, String> {
                match code {
                    $(
                        $value => {
                            Ok(Self {
                                pos,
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

            /// Show ui
            fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
                use crate::windows::parsing::utils::__with_inner;
                let mut range = None;
                ui.horizontal(|ui| {
                    ui.label(self.name());
                    ui.label(format!("(0x{:02x})", self.repr()));
                    if ui.button("Show").clicked() {
                        let start = self.pos;
                        let size = std::mem::size_of::<$repr>();
                        let end = (start + size).saturating_sub(1);
                        range = Some(start..=end)
                    }
                });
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
