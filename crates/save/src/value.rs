use crate::error::Error;
use crate::reader::{NUL, Reader};

/// Deeper than any real save; bounds the recursion on crafted files.
const MAX_DEPTH: u8 = 16;
const BITS_PER_BYTE: u16 = 8;

/// The type codes of the key table.
mod code {
    pub(super) const U8: u8 = 0x01;
    pub(super) const I8: u8 = 0x02;
    pub(super) const U16: u8 = 0x03;
    pub(super) const I16: u8 = 0x04;
    // GameMaker's `buffer_u32` and `buffer_s32`.
    pub(super) const U32: u8 = 0x05;
    pub(super) const I32: u8 = 0x06;
    pub(super) const F32: u8 = 0x08;
    pub(super) const BOOL: u8 = 0x0a;
    pub(super) const TEXT: u8 = 0x0b;
    pub(super) const ARRAY: u8 = 0x10;
    pub(super) const RECORDS: u8 = 0x11;
    pub(super) const ID: u8 = 0x12;
    pub(super) const BITS: u8 = 0x13;
}

/// A field name and the type of every value stored under it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Key {
    pub name: Vec<u8>,
    pub kind: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Field {
    /// Index into the key table of the file.
    pub key: u16,
    pub value: Value,
}

/// One variant per type code. Text stays as bytes, so nothing is lost to decoding.
#[derive(Clone, Debug, PartialEq)]
pub enum Value {
    U8(u8),
    I8(i8),
    U16(u16),
    I16(i16),
    I32(i32),
    U32(u32),
    F32(f32),
    /// The stored byte, not narrowed to `bool`.
    Bool(u8),
    Text(Vec<u8>),
    /// A content id such as `Forager.bottle`.
    Id(Vec<u8>),
    Array {
        kind: u8,
        items: Vec<Self>,
    },
    Records(Vec<Vec<Field>>),
    Bits {
        len: u16,
        bytes: Vec<u8>,
    },
}

impl Value {
    pub const fn kind(&self) -> u8 {
        match self {
            Self::U8(_) => code::U8,
            Self::I8(_) => code::I8,
            Self::U16(_) => code::U16,
            Self::I16(_) => code::I16,
            Self::I32(_) => code::I32,
            Self::U32(_) => code::U32,
            Self::F32(_) => code::F32,
            Self::Bool(_) => code::BOOL,
            Self::Text(_) => code::TEXT,
            Self::Array { .. } => code::ARRAY,
            Self::Records(_) => code::RECORDS,
            Self::Id(_) => code::ID,
            Self::Bits { .. } => code::BITS,
        }
    }

    fn decode(reader: &mut Reader<'_>, kind: u8, keys: &[Key], depth: u8) -> Result<Self, Error> {
        if depth > MAX_DEPTH {
            return Err(Error::Malformed("nested too deeply"));
        }

        Ok(match kind {
            code::U8 => Self::U8(reader.u8()?),
            code::I8 => Self::I8(i8::from_le_bytes(reader.array()?)),
            code::U16 => Self::U16(reader.u16()?),
            code::I16 => Self::I16(i16::from_le_bytes(reader.array()?)),
            code::I32 => Self::I32(i32::from_le_bytes(reader.array()?)),
            code::U32 => Self::U32(reader.u32()?),
            code::F32 => Self::F32(f32::from_le_bytes(reader.array()?)),
            code::BOOL => Self::Bool(reader.u8()?),
            code::TEXT => Self::Text(reader.c_string()?.to_vec()),
            code::ID => Self::Id(reader.c_string()?.to_vec()),
            code::ARRAY => {
                let kind = reader.u8()?;
                let items = (0..reader.u16()?)
                    .map(|_| Self::decode(reader, kind, keys, depth + 1))
                    .collect::<Result<_, _>>()?;

                Self::Array { kind, items }
            }
            code::RECORDS => {
                let records = (0..reader.u16()?)
                    .map(|_| {
                        (0..reader.u8()?)
                            .map(|_| Field::decode(reader, keys, depth + 1))
                            .collect()
                    })
                    .collect::<Result<_, Error>>()?;

                Self::Records(records)
            }
            code::BITS => {
                let len = reader.u16()?;
                let bytes = reader
                    .take(usize::from(len.div_ceil(BITS_PER_BYTE)))?
                    .to_vec();

                Self::Bits { len, bytes }
            }
            other => return Err(Error::UnknownType(other)),
        })
    }

    fn encode(&self, out: &mut Vec<u8>, keys: &[Key]) -> Result<(), Error> {
        match self {
            Self::U8(v) | Self::Bool(v) => out.push(*v),
            Self::I8(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::U16(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::I16(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::I32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::U32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::F32(v) => out.extend_from_slice(&v.to_le_bytes()),
            Self::Text(text) | Self::Id(text) => {
                if text.contains(&NUL) {
                    return Err(Error::Unencodable("text contains a NUL byte"));
                }

                out.extend_from_slice(text);
                out.push(NUL);
            }
            Self::Array { kind, items } => {
                out.push(*kind);
                out.extend_from_slice(&count(items.len())?);

                for item in items {
                    if item.kind() != *kind {
                        return Err(Error::Unencodable("array item of another type"));
                    }

                    item.encode(out, keys)?;
                }
            }
            Self::Records(records) => {
                out.extend_from_slice(&count(records.len())?);

                for record in records {
                    let fields = u8::try_from(record.len())
                        .map_err(|_| Error::Unencodable("record has over 255 fields"))?;

                    out.push(fields);

                    for field in record {
                        field.encode(out, keys)?;
                    }
                }
            }
            Self::Bits { len, bytes } => {
                if bytes.len() != usize::from(len.div_ceil(BITS_PER_BYTE)) {
                    return Err(Error::Unencodable("bit set length does not match"));
                }

                out.extend_from_slice(&len.to_le_bytes());
                out.extend_from_slice(bytes);
            }
        }

        Ok(())
    }
}

impl Field {
    fn decode(reader: &mut Reader<'_>, keys: &[Key], depth: u8) -> Result<Self, Error> {
        let key = reader.u16()?;
        let kind = keys
            .get(usize::from(key))
            .ok_or(Error::UnknownKey(key))?
            .kind;

        Ok(Self {
            key,
            value: Value::decode(reader, kind, keys, depth)?,
        })
    }

    fn encode(&self, out: &mut Vec<u8>, keys: &[Key]) -> Result<(), Error> {
        let known = keys
            .get(usize::from(self.key))
            .ok_or(Error::UnknownKey(self.key))?;

        // The reader takes the type from the key table, so a mismatch corrupts the file.
        if known.kind != self.value.kind() {
            return Err(Error::Unencodable(
                "value does not match the type of its key",
            ));
        }

        out.extend_from_slice(&self.key.to_le_bytes());

        self.value.encode(out, keys)
    }
}

pub(crate) fn decode_keys(payload: &[u8]) -> Result<Vec<Key>, Error> {
    let mut reader = Reader::new(payload);
    let keys = (0..reader.u32()?)
        .map(|_| {
            Ok(Key {
                name: reader.c_string()?.to_vec(),
                kind: reader.u8()?,
            })
        })
        .collect::<Result<_, Error>>()?;

    if !reader.is_empty() {
        return Err(Error::Malformed("bytes after the last key"));
    }

    Ok(keys)
}

pub(crate) fn encode_keys(keys: &[Key]) -> Result<Vec<u8>, Error> {
    let count = u32::try_from(keys.len()).map_err(|_| Error::Unencodable("too many keys"))?;
    let mut out = count.to_le_bytes().to_vec();

    for key in keys {
        if key.name.contains(&NUL) {
            return Err(Error::Unencodable("key name contains a NUL byte"));
        }

        out.extend_from_slice(&key.name);
        out.push(NUL);
        out.push(key.kind);
    }

    Ok(out)
}

pub(crate) fn decode_fields(payload: &[u8], keys: &[Key]) -> Result<Vec<Field>, Error> {
    let mut reader = Reader::new(payload);
    let mut fields = Vec::new();

    while !reader.is_empty() {
        fields.push(Field::decode(&mut reader, keys, 0)?);
    }

    Ok(fields)
}

pub(crate) fn encode_fields(fields: &[Field], keys: &[Key]) -> Result<Vec<u8>, Error> {
    let mut out = Vec::new();

    for field in fields {
        field.encode(&mut out, keys)?;
    }

    Ok(out)
}

fn count(len: usize) -> Result<[u8; 2], Error> {
    u16::try_from(len)
        .map(u16::to_le_bytes)
        .map_err(|_| Error::Unencodable("over 65535 entries"))
}
