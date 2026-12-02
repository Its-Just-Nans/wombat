//! PGP

use std::ops::RangeInclusive;

use bladvak::{
    ErrorManager,
    eframe::egui::{self, CursorIcon, Id, collapsing_header::CollapsingState},
};
use time::OffsetDateTime;

use crate::windows::parsing::utils::{
    ParsingError, StartAndSize, StartAndValue, U16Be, define_type,
};
use crate::{document::Document, windows::parsing::utils::Stream};

/// PGP Raw data
#[derive(Debug)]
pub(crate) struct PgpRawData {
    /// packets
    inner: Vec<Packet>,
}

impl PgpRawData {
    /// Parse PGP packets
    pub(crate) fn try_parse(binary_file: &[u8]) -> Result<Self, ParsingError> {
        let mut stream = Stream::from_buffer(binary_file);

        let mut packets = Vec::new();

        while stream.pos < stream.end {
            packets.push(Packet::new(&mut stream)?);
        }
        Ok(Self { inner: packets })
    }

    /// show ui
    pub(crate) fn ui(
        &self,
        ui: &mut egui::Ui,
        _binary_file: &[u8],
        _error_manager: &mut ErrorManager,
    ) -> (Option<RangeInclusive<usize>>, Option<Document>) {
        let mut new_range = None;
        for (idx, p) in self.inner.iter().enumerate() {
            let Packet {
                start,
                end,
                tag,
                length,
                length_size,
                inner,
            } = p;
            let state = CollapsingState::load_with_default_open(
                ui.ctx(),
                Id::unique(("details packet", idx)),
                false,
            );
            let mut should_toggle = false;
            let mut resp = state.show_header(ui, |ui| {
                if ui
                    .label(inner.name())
                    .on_hover_cursor(CursorIcon::Default)
                    .clicked()
                {
                    should_toggle = true;
                }
                if ui.button("Show").clicked() {
                    new_range = Some(*start..=*end);
                }
            });
            if should_toggle {
                resp.toggle();
            }
            resp.body(|ui| {
                ui.horizontal(|ui| {
                    ui.label(format!("Tag: {tag}"));
                    if ui.button("Show").clicked() {
                        new_range = Some(*start..=*start);
                    }
                });
                ui.horizontal(|ui| {
                    ui.label(format!("Length: {length}"));
                    if ui.button("Show").clicked() {
                        let rstart = start.saturating_add(1);
                        let end = start.saturating_add(*length_size);
                        new_range = Some(rstart..=end);
                    }
                });
                if let Some(r) = inner.ui(ui) {
                    new_range = Some(r);
                }
            });
            ui.separator();
        }
        (new_range, None)
    }
}

/// Timestamp
#[derive(Debug)]
pub struct Timestamp {
    /// position
    pos: StartAndSize,
    /// date
    date: Option<u32>,
}

impl Timestamp {
    /// Try to parse
    fn try_parse(stream: &mut Stream<'_>) -> Result<Timestamp, ParsingError> {
        let pos = stream.pos;
        let timestamp = stream.read_be::<u32>()?;

        let date = if timestamp > 0 { Some(timestamp) } else { None };
        Ok(Self {
            pos: StartAndSize::new(pos, 4),
            date,
        })
    }

    /// Show
    fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        ui.horizontal(|ui| {
            if let Some(d) = self.date {
                if let Ok(date) = OffsetDateTime::from_unix_timestamp(i64::from(d)) {
                    ui.label(date.to_string());
                } else {
                    ui.label("Date: Cannot convert unix timestamp");
                }
            } else {
                ui.label("Date: Invalid date");
            }
            if let Some(r) = self.pos.ui(ui) {
                range = Some(r);
            }
        });
        range
    }
}

/// Packet
#[derive(Debug)]
pub struct Packet {
    /// start
    start: usize,
    /// end
    end: usize,
    /// tag
    tag: u8,
    /// length
    length: usize,
    /// number of bytes for the length
    length_size: usize,
    /// actual packet
    inner: InnerPacket,
}

impl Packet {
    /// New packet
    pub fn new(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let start = stream.pos;
        let octet = stream
            .octet()
            .ok_or_else(|| ParsingError::new("Cannot get packet type", stream.pos))?;
        if (octet & 0x80) != 0x80 {
            return Err(ParsingError::new("Invalid packet format", stream.pos));
        }
        let (tag, length, length_size) = if octet & 0x40 == 0x40 {
            // new header
            let (length, length_size) = stream
                .variable_length_length(true, false)
                .ok_or_else(|| ParsingError::new("Cannot get len", stream.pos))?;
            (octet & 0x3f, length, length_size)
        } else {
            // old header
            let size = octet & 0x3;
            let tag = (octet & 0x3c) >> 2;
            let (length, length_size) = match size {
                2 => (stream.read_be::<u32>()? as usize, 4),
                1 => (stream.read_be::<u16>()? as usize, 2),
                0 => (
                    stream
                        .octet()
                        .ok_or_else(|| ParsingError::new("Cannot get len", stream.pos))?
                        as usize,
                    1,
                ),
                _ => (0, 0),
            };
            (tag, length, length_size)
        };
        let inner = InnerPacket::parse_from_tag(stream, tag, length)?;
        let end = start + length_size + length; //stream.pos;
        stream.pos = end + 1;
        Ok(Self {
            start,
            end,
            tag,
            length,
            length_size,
            inner,
        })
    }
}

macro_rules! lookup_fn {
    ($name:ident, $ty:ty, {$($id:expr => $text:expr,)*}) => {
        pub fn $name(id: $ty) -> &'static str {
            match id {
                $($id => $text,)*
                _ => "Unknown",
            }
        }
    };
}

lookup_fn!(public_key_algorithm_to_text, u8, {});

lookup_fn!(symmetric_key_algorithm_to_text, u8, {
    0 => "Plaintext or unencrypted data",
    1 => "IDEA",
    2 => "TripleDES (or DES-EDE) with 168-bit key derived from 192",
    3 => "CAST5 with 128-bit key",
    4 => "Blowfish with 128-bit key, 16 rounds",
    5 => "Reserved",
    6 => "Reserved",
    7 => "AES with 128-bit key",
    8 => "AES with 192-bit key",
    9 => "AES with 256-bit key",
    10 => "Twofish with 256-bit key",
    11 => "Camellia with 128-bit key",
    12 => "Camellia with 192-bit key",
    13 => "Camellia with 256-bit key",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
    253 => "Reserved to avoid collision with Secret Key Encryption",
    254 => "Reserved to avoid collision with Secret Key Encryption",
    255 => "Reserved to avoid collision with Secret Key Encryption",
});

lookup_fn!(secret_key_algorithm_block_size, u8, {
    1 => "8",
    2 => "8",
    3 => "8",
    4 => "8",
    7 => "16",
    8 => "16",
    9 => "16",
    10 => "16",
    11 => "16",
    12 => "16",
    13 => "16",
});

lookup_fn!(aead_algorithm_to_text, u8, {
    0 => "Reserved",
    1 => "EAX",
    2 => "OCB",
    3 => "GCM",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
});

lookup_fn!(aead_iv_length, u8, {
    1 => "16",
    2 => "15",
    3 => "12",
});

lookup_fn!(aead_authentication_tag_length, u8, {
    1 => "16",
    2 => "16",
    3 => "16",
});

lookup_fn!(compression_algorithm_to_text, u8, {
    0 => "Uncompressed",
    1 => "ZIP",
    2 => "ZLIB",
    3 => "BZip2",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
});

lookup_fn!(hash_salt_size, u8, {
    8 => "16",
    9 => "24",
    10 => "32",
    11 => "16",
    12 => "16",
    14 => "32",
    100 => "-1",
    101 => "-1",
    102 => "-1",
    103 => "-1",
    104 => "-1",
    105 => "-1",
    106 => "-1",
    107 => "-1",
    108 => "-1",
    109 => "-1",
    110 => "-1",
});

lookup_fn!(signature_type_to_text, u8, {
    0 => "Signature of a binary document.",
    1 => "Signature of a canonical text document.",
    2 => "Standalone signature.",
    16 => "Generic certification of a User ID and Public-Key packet.",
    17 => "Persona certification of a User ID and Public-Key packet.",
    18 => "Casual certification of a User ID and Public-Key packet.",
    19 => "Positive certification of a User ID and Public-Key packet.",
    24 => "Subkey Binding Signature",
    25 => "Primary Key Binding Signature",
    31 => "Direct Key Signature",
    32 => "Key revocation signature",
    40 => "Subkey revocation signature",
    48 => "Certification revocation signature",
    64 => "Timestamp signature.",
    80 => "Third-Party Confirmation signature.",
    255 => "Reserved",
});

lookup_fn!(signature_subpacket_type_to_text, u8, {
    0 => "Reserved",
    1 => "Reserved",
    2 => "Signature Creation Time",
    3 => "Signature Expiration Time",
    4 => "Exportable Certification",
    5 => "Trust Signature",
    6 => "Regular Expression",
    7 => "Revocable",
    8 => "Reserved",
    9 => "Key Expiration Time",
    10 => "Placeholder for backward compatibility",
    11 => "Preferred Symmetric Ciphers for v1 SEIPD",
    12 => "Revocation Key (deprecated)",
    13 => "Reserved",
    14 => "Reserved",
    15 => "Reserved",
    16 => "Issuer",
    17 => "Reserved",
    18 => "Reserved",
    19 => "Reserved",
    20 => "Notation Data",
    21 => "Preferred Hash Algorithms",
    22 => "Preferred Compression Algorithms",
    23 => "Key Server Preferences",
    24 => "Preferred Key Server",
    25 => "Primary User ID",
    26 => "Policy URI",
    27 => "Key Flags",
    28 => "Signer's User ID",
    29 => "Reason for Revocation",
    30 => "Features",
    31 => "Signature Target",
    32 => "Embedded Signature",
    33 => "Issuer Fingerprint",
    34 => "Reserved (Formerly Preferred AEAD Algorithms)",
    35 => "Intended Recipient Fingerprint",
    37 => "Reserved (Attested Certifications)",
    38 => "Reserved (Key Block)",
    39 => "Preferred AEAD Ciphersuites",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
});

lookup_fn!(keyserver_preference_to_text, u8, {
    128 => "No-modify",
});

lookup_fn!(key_flag_to_text, u16, {
    0x0001 => "certify",
    0x0002 => "sign",
    0x0004 => "encrypt communications",
    0x0008 => "encrypt storage",
    0x0010 => "split key",
    0x0020 => "authentication",
    0x0080 => "shared key",
    0x4000 => "reserved (ASDK)",
    0x8000 => "reserved (timestamping)",
});

lookup_fn!(key_feature_to_text, u8, {
    1 => "Modification detection v1",
    2 => "Reserved",
    4 => "Reserved",
    8 => "Modification detection v2",
});

lookup_fn!(string_to_key_usage_to_text, u8, {
    0 => "Plaintext or unencrypted data",
    1 => "IDEA",
    2 => "TripleDES (or DES-EDE) with 168-bit key derived from 192",
    3 => "CAST5 with 128-bit key",
    4 => "Blowfish with 128-bit key, 16 rounds",
    5 => "Reserved",
    6 => "Reserved",
    7 => "AES with 128-bit key",
    8 => "AES with 192-bit key",
    9 => "AES with 256-bit key",
    10 => "Twofish with 256-bit key",
    11 => "Camellia with 128-bit key",
    12 => "Camellia with 192-bit key",
    13 => "Camellia with 256-bit key",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
    253 => "AEAD",
    254 => "CFB",
    255 => "MalleableCFB",
});

lookup_fn!(string_to_key_specifier_to_text, u8, {
    0 => "Simple S2K",
    1 => "Salted S2K",
    2 => "Reserved value",
    3 => "Iterated and Salted S2K",
    4 => "Argon2",
    100 => "Private or Experimental Use",
    101 => "Private or Experimental Use",
    102 => "Private or Experimental Use",
    103 => "Private or Experimental Use",
    104 => "Private or Experimental Use",
    105 => "Private or Experimental Use",
    106 => "Private or Experimental Use",
    107 => "Private or Experimental Use",
    108 => "Private or Experimental Use",
    109 => "Private or Experimental Use",
    110 => "Private or Experimental Use",
});

lookup_fn!(literal_data_format_to_text, u8, {
    0x01 => "local",
    0x31 => "local",
    0x62 => "binary",
    0x74 => "text",
    0x75 => "utf8",
});

lookup_fn!(notation_data_flag_to_text, u32, {
    0x8000_0000 => "human-readable",
});

lookup_fn!(revocation_reason_to_text, u8, {
    0 => "No reason specified",
    1 => "Key is superseded",
    2 => "Key material has been compromised",
    3 => "Key is retired and no longer used",
    32 => "User ID information is no longer valid",
    100 => "Private Use",
    101 => "Private Use",
    102 => "Private Use",
    103 => "Private Use",
    104 => "Private Use",
    105 => "Private Use",
    106 => "Private Use",
    107 => "Private Use",
    108 => "Private Use",
    109 => "Private Use",
    110 => "Private Use",
});

define_type! {
    PublicKey: u8 {
        0 = Reserved {
            name = "Reserved"
        }
        1 = RsaEncryptOrSign {
            name = "RSA (Encrypt or Sign)",
            inner = RsaKey
        }

        2 = RsaEncryptOnly {
            name = "RSA Encrypt-Only",
            inner = RsaKey
        }

        3 = RsaSignOnly {
            name = "RSA Sign-Only",
            inner = RsaKey
        }
        16 = ElGamal{
            name = "Elgamal (Encrypt-Only)"
        }
        17 = Dsa {
            name = "DSA (Digital Signature Algorithm)"
        }
        18 = Ecdh {
            name = "ECDH public key algorithm"
        }
        19 = Ecdsa {
            name = "ECDSA public key algorithm"
        }
        20 = ReservedElGamal {
            name = "Reserved (formerly Elgamal Encrypt or Sign)"
        }
        21 = ReservedDiffieHellman {
            name = "Reserved for Diffie-Hellman (X9.42, as defined for IETF/S-MIME)"
        }
        22 = EdDsaLegacy {
            name = "EdDSALegacy (deprecated)"
        }
        23 = ReservedAeDH {
            name = "Reserved (AEDH)"
        }
        24 = ReservedAeDSA {
            name = "Reserved (AEDSA)"
        }
        25  = X25519 {
            name = "X25519"
        }
        26 = X448 {
            name = "X448"
        }
        27 = Ed25519 {
            name = "Ed25519"
        }
        28 = Ed448 {
            name = "Ed448"
        }
        100 = PrivateOrExperimentalUse100 {
            name = "Private or Experimental Use"
        }
        101 = PrivateOrExperimentalUse101 {
            name = "Private or Experimental Use"
        }
        102 = PrivateOrExperimentalUse102 {
            name = "Private or Experimental Use"
        }
        103 = PrivateOrExperimentalUse103 {
            name = "Private or Experimental Use"
        }
        104 = PrivateOrExperimentalUse104 {
            name = "Private or Experimental Use"
        }
        105 = PrivateOrExperimentalUse105 {
            name = "Private or Experimental Use"
        }
        106 = PrivateOrExperimentalUse106 {
            name = "Private or Experimental Use"
        }
        107 = PrivateOrExperimentalUse107 {
            name = "Private or Experimental Use"
        }
        108 = PrivateOrExperimentalUse108 {
            name = "Private or Experimental Use"
        }
        109 = PrivateOrExperimentalUse109 {
            name = "Private or Experimental Use"
        }
        110 = PrivateOrExperimentalUse110 {
            name = "Private or Experimental Use"
        }
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) struct RsaKey {
    n: StartAndSize,
    e: StartAndSize,
}

impl RsaKey {
    /// Try to parse
    fn try_parse(s: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let n_pos = s.pos;
        let n_size = s.read_be::<u16>()?;
        let n_size = ((n_size + 7) as f32 / 8.0).floor() as usize;
        s.advance_by(n_size)?;
        let e_pos = s.pos;
        let e_size = s.read_be::<u16>()?;
        let e_size = ((e_size + 7) as f32 / 8.0).floor() as usize;
        s.advance_by(n_size)?;
        Ok(Self {
            n: StartAndSize::new(n_pos, n_size + 2),
            e: StartAndSize::new(e_pos, e_size + 2),
        })
    }

    /// Show ui
    fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        ui.horizontal(|ui| {
            ui.label("n");
            if ui.button("Show length").clicked() {
                let start = self.n.pos;
                let end = start + 1;
                range = Some(start..=end);
            }
            if let Some(r) = self.n.ui_with_offset(ui, 2) {
                range = Some(r);
            }
        });
        ui.horizontal(|ui| {
            ui.label("e");
            if ui.button("Show length").clicked() {
                let start = self.e.pos;
                let end = start + 1;
                range = Some(start..=end);
            }
            if let Some(r) = self.e.ui_with_offset(ui, 2) {
                range = Some(r);
            }
        });
        range
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) struct PublicKeyPacket {
    version: StartAndValue<u8>,
    created_at: Timestamp,
    valid_days: Option<u16>,
    octet_count: Option<u32>,
    key: PublicKey,
}

impl PublicKeyPacket {
    /// try to parse
    fn try_parse(stream: &mut Stream<'_>, _len: usize) -> Result<Self, ParsingError> {
        let version = StartAndValue::try_parse(stream)?;
        if version.value == 6 || version.value == 4 || version.value == 3 {
            let created_at = Timestamp::try_parse(stream)?;
            let valid_days = if version.value == 3 {
                Some(stream.read_be::<u16>()?)
            } else {
                None
            };
            let pos = stream.pos;
            let algorithm = stream
                .octet()
                .ok_or_else(|| ParsingError::new("Cannot get algo", stream.pos))?;
            let octet_count = if version.value == 6 {
                Some(stream.read_be::<u32>()?)
            } else {
                None
            };
            let key = PublicKey::try_parse_from_code(stream, algorithm, StartAndSize::new(pos, 1))?;
            let public_key_packet = PublicKeyPacket {
                version,
                created_at,
                valid_days,
                octet_count,
                key,
            };
            Ok(public_key_packet)
        } else {
            Err(ParsingError::new("Unsupported version", stream.pos))
        }
    }
    /// Show ui
    fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        let PublicKeyPacket {
            created_at,
            valid_days,
            octet_count,
            key,
            ..
        } = self;
        ui.horizontal(|ui| {
            ui.label("Version:");
            if let Some(r) = self.version.ui_hex(ui) {
                range = Some(r);
            }
        });
        if let Some(r) = created_at.ui(ui) {
            range = Some(r);
        }
        if let Some(v) = valid_days {
            ui.label(format!("Valid days: {v:?}"));
        }
        if let Some(oc) = octet_count {
            ui.label(format!("Octed count: {oc:?}"));
        }
        ui.horizontal(|ui| {
            ui.label("Algorithm:");
            if let Some(r) = key.ui_title(ui) {
                range = Some(r);
            }
        });
        if let Some(r) = key.ui(ui) {
            range = Some(r);
        }
        range
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) struct PublicKeyEncryptedSessionKey {
    version: StartAndValue<u8>,
    recipient_field_length: Option<u8>,
    recipient_key_version: Option<u8>,
    recipient_key_fingerprint: Option<StartAndSize>,
    recipient_anonymous: Option<bool>,
    public_key_algorithm: PublicKeyValue,
    encrypted_session_key: (StartAndValue<U16Be>, StartAndSize),
    key_id: Option<StartAndValue<[u8; 8]>>,
}

impl PublicKeyEncryptedSessionKey {
    /// try to parse
    fn try_parse(stream: &mut Stream<'_>) -> Result<Self, ParsingError> {
        let version = StartAndValue::try_parse(stream)?;
        let (
            recipient_field_length,
            recipient_key_version,
            recipient_key_fingerprint,
            recipient_anonymous,
            key_id,
        ) = if version.value == 6 {
            let recipient_field_length = stream
                .octet()
                .ok_or_else(|| ParsingError::new("Cannot get recipient field len", stream.pos))?;
            let (recipient_key_version, recipient_key_fingerprint, recipient_anonymous) =
                if recipient_field_length > 0 {
                    let recipient_key_version = stream.octet();
                    let recipient_key_fingerprint = Some(StartAndSize::new(stream.pos, 1));
                    (recipient_key_version, recipient_key_fingerprint, None)
                } else {
                    (None, None, Some(true))
                };
            (
                Some(recipient_field_length),
                recipient_key_version,
                recipient_key_fingerprint,
                recipient_anonymous,
                None,
            )
        } else if version.value == 3 {
            let key_id = StartAndValue::try_parse(stream)?;
            (None, None, None, None, Some(key_id))
        } else {
            return Err(ParsingError::new("Unsupported version", stream.pos));
        };
        let pos = stream.pos;
        let public_key_algorithm = stream
            .octet()
            .ok_or_else(|| ParsingError::new("Cannot get public key algorithm", stream.pos))?;
        let public_key_algorithm =
            PublicKeyValue::try_parse_from_code(public_key_algorithm, StartAndSize::new(pos, 1))?;
        let mut length: StartAndValue<U16Be> = StartAndValue::try_parse(stream)?;
        let l_size = ((length.value.0 + 7) as f32 / 8.0).floor() as usize;
        length.value = U16Be(l_size as u16);
        let encrypted_session_key = (length, StartAndSize::new(stream.pos, l_size));
        stream.advance_by(l_size)?;
        Ok(Self {
            version,
            recipient_field_length,
            recipient_key_version,
            recipient_key_fingerprint,
            recipient_anonymous,
            public_key_algorithm,
            encrypted_session_key,
            key_id,
        })
    }

    /// show ui
    fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        ui.horizontal(|ui| {
            ui.label("Version:");
            if let Some(r) = self.version.ui_hex(ui) {
                range = Some(r);
            }
        });
        if self.version.value == 6 {
            if let Some(len) = self.recipient_field_length {
                ui.label(format!("Recipient Field length {len}"));
            }
            if let Some(kv) = self.recipient_key_version {
                ui.label(format!("Recipient key version 0x{kv:02X}"));
            }
            if let Some(kf) = &self.recipient_key_fingerprint {
                ui.label("Recipient Key fingerprint ");
                kf.ui(ui);
            }
            if let Some(ano) = self.recipient_anonymous {
                ui.label(if ano {
                    "Anonymous: true"
                } else {
                    "Anonymous: false"
                });
            }
            ui.horizontal(|ui| {
                ui.label("Public Key algorithm:");
                if let Some(r) = self.public_key_algorithm.ui(ui) {
                    range = Some(r);
                }
            });
        } else if self.version.value == 3 {
            if let Some(key) = &self.key_id {
                ui.horizontal(|ui| {
                    ui.label("Key Id:");
                    if let Some(r) = key.ui_hex(ui) {
                        range = Some(r);
                    }
                });
            }
            ui.horizontal(|ui| {
                ui.label("Public Key algorithm:");
                if let Some(r) = self.public_key_algorithm.ui(ui) {
                    range = Some(r);
                }
            });
        }
        ui.horizontal(|ui| {
            ui.label("Encrypted Session key: (length");
            if let Some(e) = self.encrypted_session_key.0.ui_numeric(ui) {
                range = Some(e);
            }
            ui.label(")");
            if let Some(e) = self.encrypted_session_key.1.ui(ui) {
                range = Some(e);
            }
        });
        range
    }
}

#[derive(Debug)]
#[allow(clippy::missing_docs_in_private_items)]
pub(crate) enum InnerPacket {
    ReservedReally,
    PublicKeyEncryptedSessionKeyPacket(PublicKeyEncryptedSessionKey),
    SignaturePacket,
    SymmetricKeyEncryptedSessionKeyPacket,
    OnePassSignaturePacket,
    SecretKeyPacket,
    PublicKeyPacket(PublicKeyPacket),
    SecretSubKeyPacket,
    CompressedDataPacket,
    SymmetricallyEncryptedDataPacket,
    MarkerParket,
    LiteralDataPacket,
    TrustPacket,
    UserIdPacket((usize, String)),
    PublicSubkeyPacket(PublicKeyPacket),
    UserAttributePacket,
    SymEncryptedIntegrityProtectedDataPacket,
    ReservedModif,
    Reserved,
    PaddingPacket,
    UnknownPacket,
}

impl InnerPacket {
    /// parse from tag id
    fn parse_from_tag(
        stream: &mut Stream<'_>,
        tag: u8,
        length: usize,
    ) -> Result<Self, ParsingError> {
        let start_pos = stream.pos;
        let res = match tag {
            0 => Self::ReservedReally,
            1 => Self::PublicKeyEncryptedSessionKeyPacket(PublicKeyEncryptedSessionKey::try_parse(
                stream,
            )?),
            2 => Self::SignaturePacket,
            3 => Self::SymmetricKeyEncryptedSessionKeyPacket,
            4 => Self::OnePassSignaturePacket,
            5 => Self::SecretKeyPacket,
            6 => Self::PublicKeyPacket(PublicKeyPacket::try_parse(stream, length)?),
            7 => Self::SecretSubKeyPacket,
            8 => Self::CompressedDataPacket,
            9 => Self::SymmetricallyEncryptedDataPacket,
            10 => Self::MarkerParket,
            11 => Self::LiteralDataPacket,
            12 => Self::TrustPacket,
            13 => {
                let user_id = stream
                    .utf8(length)
                    .ok_or_else(|| ParsingError::new("Cannot get string of userId", stream.pos))?;
                Self::UserIdPacket((start_pos, user_id))
            }
            14 => Self::PublicSubkeyPacket(PublicKeyPacket::try_parse(stream, length)?),
            17 => Self::UserAttributePacket,
            18 => Self::SymEncryptedIntegrityProtectedDataPacket,
            19 => Self::ReservedModif,
            20 => Self::Reserved,
            21 => Self::PaddingPacket,
            _ => Self::UnknownPacket,
        };
        Ok(res)
    }

    /// Get the name
    fn name(&self) -> &str {
        match self {
            Self::ReservedReally => "Reserved - a packet tag MUST NOT have this value",
            Self::PublicKeyEncryptedSessionKeyPacket(_) => {
                "Public Key Encrypted Session Key Packet"
            }
            Self::SignaturePacket => "Signature Packet",
            Self::SymmetricKeyEncryptedSessionKeyPacket => {
                "Symmetric-Key Encrypted Session Key Packet"
            }
            Self::OnePassSignaturePacket => "One-Pass Signature Packet",
            Self::SecretKeyPacket => "Secret Key Packet",
            Self::PublicKeyPacket(_) => "Public Key Packet",
            Self::SecretSubKeyPacket => "Secret Subkey Packet",
            Self::CompressedDataPacket => "Compressed Data Packet",
            Self::SymmetricallyEncryptedDataPacket => "Symmetrically Encrypted Data Packet",
            Self::MarkerParket => "Marker Packet",
            Self::LiteralDataPacket => "Literal Data Packet",
            Self::TrustPacket => "Trust Packet",
            Self::UserIdPacket(_) => "User ID Packet",
            Self::PublicSubkeyPacket(_) => "Public Subkey Packet",
            Self::UserAttributePacket => "User Attribute Packet",
            Self::SymEncryptedIntegrityProtectedDataPacket => {
                "Sym. Encrypted and Integrity Protected Data Packet"
            }
            Self::ReservedModif => "Reserved (formerly Modification Detection Code Packet)",
            Self::Reserved => "Reserved",
            Self::PaddingPacket => "Padding Packet",
            Self::UnknownPacket => "Unknown packet",
        }
    }

    /// Show ui
    fn ui(&self, ui: &mut egui::Ui) -> Option<RangeInclusive<usize>> {
        let mut range = None;
        match self {
            Self::PublicKeyPacket(public_key) | Self::PublicSubkeyPacket(public_key) => {
                if let Some(r) = public_key.ui(ui) {
                    range = Some(r);
                }
            }
            Self::UserIdPacket((pos, user_id)) => {
                ui.horizontal(|ui| {
                    ui.label("userId");
                    ui.label(user_id);
                    if ui.button("Show").clicked() {
                        let end = pos.saturating_add(user_id.len()).saturating_sub(1);
                        range = Some(*pos..=end);
                    }
                });
            }
            Self::UnknownPacket => {
                ui.label("Unknown packet");
            }
            Self::PublicKeyEncryptedSessionKeyPacket(d) => {
                if let Some(r) = d.ui(ui) {
                    range = Some(r);
                }
            }
            _ => {
                ui.label("TODO");
            }
        }
        range
    }
}
