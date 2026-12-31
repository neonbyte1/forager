#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("the file ends too early")]
    Truncated,
    #[error("malformed save: {0}")]
    Malformed(&'static str),
    #[error("unsupported save version {0}")]
    Version(u16),
    #[error("unknown value type {0:#04x}")]
    UnknownType(u8),
    #[error("key {0} is not in the key table")]
    UnknownKey(u16),
    #[error("cannot encode: {0}")]
    Unencodable(&'static str),
    #[error("zlib: {0}")]
    Zlib(std::io::Error),
    #[error("writing chunk {} back changes it", String::from_utf8_lossy(.0))]
    NotLossless([u8; crate::NAME_LEN]),
}
