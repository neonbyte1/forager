//! GameMaker's `ds_list_write` and `ds_map_write`: a magic number, a count and
//! typed values, spelt as hex digits. The original keeps its options this way.

use std::fmt::Write;

use crate::error::Error;

const LIST: u32 = 302;
const MAP: u32 = 402;
const REAL: u32 = 0;
const TEXT: u32 = 1;
const UNDEFINED: u32 = 5;
const INT32: u32 = 7;
const INT64: u32 = 10;
const BOOL: u32 = 13;

/// A value of a list or map. The kind is kept, so that it is written back.
#[derive(Clone, Debug, PartialEq)]
pub enum Datum {
    Real(f64),
    Text(String),
    Int32(i32),
    Int64(i64),
    Bool(f64),
    Undefined,
}

impl Datum {
    /// The number held; texts and undefined have none.
    pub const fn number(&self) -> Option<f64> {
        match *self {
            Self::Real(value) | Self::Bool(value) => Some(value),
            Self::Int32(value) => Some(value as f64),
            Self::Int64(value) => Some(value as f64),
            Self::Text(_) | Self::Undefined => None,
        }
    }

    pub fn text(&self) -> Option<&str> {
        match self {
            Self::Text(text) => Some(text),
            _ => None,
        }
    }
}

struct Bytes<'a>(&'a [u8]);

impl<'a> Bytes<'a> {
    fn take<const N: usize>(&mut self) -> Result<[u8; N], Error> {
        let (head, rest) = self.0.split_first_chunk::<N>().ok_or(Error::Truncated)?;

        self.0 = rest;

        Ok(*head)
    }

    fn word(&mut self) -> Result<u32, Error> {
        Ok(u32::from_le_bytes(self.take()?))
    }

    fn slice(&mut self, length: usize) -> Result<&'a [u8], Error> {
        let (head, rest) = self.0.split_at_checked(length).ok_or(Error::Truncated)?;

        self.0 = rest;

        Ok(head)
    }

    fn datum(&mut self) -> Result<Datum, Error> {
        Ok(match self.word()? {
            REAL => Datum::Real(f64::from_le_bytes(self.take()?)),
            TEXT => {
                let length = usize::try_from(self.word()?).map_err(|_| Error::Truncated)?;
                let text = std::str::from_utf8(self.slice(length)?)
                    .map_err(|_| Error::Malformed("a text is not UTF-8"))?;

                Datum::Text(text.to_owned())
            }
            UNDEFINED => Datum::Undefined,
            INT32 => Datum::Int32(i32::from_le_bytes(self.take()?)),
            INT64 => Datum::Int64(i64::from_le_bytes(self.take()?)),
            BOOL => Datum::Bool(f64::from_le_bytes(self.take()?)),
            _ => return Err(Error::Malformed("a value of an unknown kind")),
        })
    }
}

fn put(bytes: &mut Vec<u8>, datum: &Datum) {
    let mut word = |kind: u32, body: &[u8]| {
        bytes.extend(kind.to_le_bytes());
        bytes.extend(body);
    };

    match datum {
        Datum::Real(value) => word(REAL, &value.to_le_bytes()),
        Datum::Text(text) => {
            word(TEXT, &(text.len() as u32).to_le_bytes());
            bytes.extend(text.as_bytes());
        }
        Datum::Undefined => word(UNDEFINED, &[]),
        Datum::Int32(value) => word(INT32, &value.to_le_bytes()),
        Datum::Int64(value) => word(INT64, &value.to_le_bytes()),
        Datum::Bool(value) => word(BOOL, &value.to_le_bytes()),
    }
}

fn unhex(hex: &str) -> Result<Vec<u8>, Error> {
    let (pairs, odd) = hex.as_bytes().as_chunks::<2>();
    let digit = |digit: u8| char::from(digit).to_digit(16);

    if !odd.is_empty() {
        return Err(Error::Truncated);
    }

    pairs
        .iter()
        .map(|&[high, low]| {
            digit(high)
                .zip(digit(low))
                .map(|(high, low)| (high * 16 + low) as u8)
                .ok_or(Error::Malformed("not hex digits"))
        })
        .collect()
}

fn hex(bytes: &[u8]) -> String {
    bytes
        .iter()
        .fold(String::with_capacity(bytes.len() * 2), |mut text, byte| {
            // Writing to a string cannot fail.
            let _ = write!(text, "{byte:02X}");

            text
        })
}

/// The values of a `ds_list_write`.
pub fn read_list(text: &str) -> Result<Vec<Datum>, Error> {
    let data = unhex(text)?;
    let mut bytes = Bytes(&data);

    if bytes.word()? != LIST {
        return Err(Error::Malformed("not a list"));
    }

    // Every value takes at least its kind, so a forged count fails before long.
    (0..bytes.word()?).map(|_| bytes.datum()).collect()
}

pub fn write_list(values: &[Datum]) -> String {
    let mut bytes = Vec::new();

    bytes.extend(LIST.to_le_bytes());
    bytes.extend((values.len() as u32).to_le_bytes());

    for value in values {
        put(&mut bytes, value);
    }

    hex(&bytes)
}

/// The keys and values of a `ds_map_write`, in the order written.
pub fn read_map(text: &str) -> Result<Vec<(Datum, Datum)>, Error> {
    let data = unhex(text)?;
    let mut bytes = Bytes(&data);

    if bytes.word()? != MAP {
        return Err(Error::Malformed("not a map"));
    }

    (0..bytes.word()?)
        .map(|_| Ok((bytes.datum()?, bytes.datum()?)))
        .collect()
}

pub fn write_map(entries: &[(Datum, Datum)]) -> String {
    let mut bytes = Vec::new();

    bytes.extend(MAP.to_le_bytes());
    bytes.extend((entries.len() as u32).to_le_bytes());

    for (key, value) in entries {
        put(&mut bytes, key);
        put(&mut bytes, value);
    }

    hex(&bytes)
}
