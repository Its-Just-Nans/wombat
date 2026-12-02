//! Utils

use std::path::PathBuf;

use crate::document::Document;

/// decode zlib
pub(crate) fn decode_zlib(buffer: &[u8]) -> Result<Document, String> {
    use flate2::read::ZlibDecoder;
    use std::io::Read;
    let mut d = ZlibDecoder::new(buffer);
    let mut buff = Vec::new();
    match d.read_to_end(&mut buff) {
        Ok(_res) => Ok(Document::new(buff, PathBuf::from("selected_unzlib.bin"))),
        Err(err) => Err(format!("Failed to Zlib selection: {err}")),
    }
}

/// decode gzip
pub(crate) fn decode_gzip(buffer: &[u8]) -> Result<Document, String> {
    use flate2::read::GzDecoder;
    use std::io::Read;
    let mut d = GzDecoder::new(buffer);
    let mut buff = Vec::new();
    match d.read_to_end(&mut buff) {
        Ok(_res) => Ok(Document::new(buff, PathBuf::from("selected_ungzip.bin"))),
        Err(err) => Err(format!("Failed to Gzip selection: {err}")),
    }
}

/// decode bzip2
pub(crate) fn decode_bzip2(buffer: &[u8]) -> Result<Document, String> {
    use bzip2::read::BzDecoder;
    use std::io::Read;
    let mut d = BzDecoder::new(buffer);
    let mut buff = Vec::new();
    match d.read_to_end(&mut buff) {
        Ok(_res) => Ok(Document::new(buff, PathBuf::from("selected_unbzip2.bin"))),
        Err(err) => Err(format!("Failed to bzip2 selection: {err}")),
    }
}
