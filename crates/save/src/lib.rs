//! The original game's `.cin` save files, read and written without losing anything.
//!
//! A file is `cndr`, a `u16` version, a chunk count and a directory of name, length
//! and offset. The top bit of a name's last letter marks a zlib chunk. The `KEYS`
//! chunk names and types every field used by the other chunks.
//!
//! An unchanged chunk is written back with its original bytes, so only what was
//! edited is encoded again.

use std::borrow::Cow;
use std::io::{Read, Write};

use flate2::Compression;
use flate2::read::ZlibDecoder;
use flate2::write::ZlibEncoder;

pub use crate::error::Error;
pub use crate::value::{Field, Key, Value};

use crate::reader::Reader;

pub mod config;
pub mod gm;

mod error;
mod reader;
mod value;

const MAGIC: &[u8] = b"cndr";
const VERSION: u16 = 3;
const COMPRESSED: u8 = 0x80;
const KEYS: [u8; NAME_LEN] = *b"KEYS";
const NAME_LEN: usize = 4;
/// The letter of a name whose top bit is the [`COMPRESSED`] flag.
const FLAG_LETTER: usize = NAME_LEN - 1;
/// Magic, `u16` version and `u32` chunk count.
const HEADER_LEN: usize = MAGIC.len() + size_of::<u16>() + size_of::<u32>();
/// Name, `u32` length and `u32` offset.
const DIRECTORY_ENTRY: usize = NAME_LEN + 2 * size_of::<u32>();
/// Far above any real chunk; stops a crafted file from filling the memory.
const MAX_CHUNK: u64 = 64 << 20;

#[derive(Clone)]
pub struct Chunk {
    name: [u8; NAME_LEN],
    compressed: bool,
    /// The bytes as read, until the fields are borrowed mutably.
    original: Option<Vec<u8>>,
    fields: Vec<Field>,
}

impl Chunk {
    pub const fn name(&self) -> [u8; NAME_LEN] {
        self.name
    }

    pub fn fields(&self) -> &[Field] {
        &self.fields
    }

    /// The chunk is encoded again when written.
    pub fn fields_mut(&mut self) -> &mut Vec<Field> {
        self.original = None;

        &mut self.fields
    }
}

#[derive(Clone)]
pub struct SaveFile {
    keys: Vec<Key>,
    keys_position: usize,
    keys_compressed: bool,
    /// The bytes as read, until a name is added.
    keys_original: Option<Vec<u8>>,
    chunks: Vec<Chunk>,
}

impl SaveFile {
    pub fn parse(bytes: &[u8]) -> Result<Self, Error> {
        let mut entries = directory(bytes)?;
        let keys_position = entries
            .iter()
            .position(|entry| entry.name == KEYS)
            .ok_or(Error::Malformed("no KEYS chunk"))?;
        let keys_entry = entries.remove(keys_position);
        let keys = value::decode_keys(&inflate(keys_entry.stored, keys_entry.compressed)?)?;
        let chunks = entries
            .into_iter()
            .map(|entry| {
                let payload = inflate(entry.stored, entry.compressed)?;

                Ok(Chunk {
                    name: entry.name,
                    compressed: entry.compressed,
                    original: Some(entry.stored.to_vec()),
                    fields: value::decode_fields(&payload, &keys)?,
                })
            })
            .collect::<Result<_, Error>>()?;

        Ok(Self {
            keys,
            keys_position,
            keys_compressed: keys_entry.compressed,
            keys_original: Some(keys_entry.stored.to_vec()),
            chunks,
        })
    }

    /// A file with these chunks, by name and whether they are compressed, and
    /// nothing in them. `KEYS` comes first and is not named.
    pub fn new(chunks: &[([u8; NAME_LEN], bool)]) -> Self {
        Self {
            keys: Vec::new(),
            keys_position: 0,
            keys_compressed: true,
            keys_original: None,
            chunks: chunks
                .iter()
                .map(|&(name, compressed)| Chunk {
                    name,
                    compressed,
                    original: None,
                    fields: Vec::new(),
                })
                .collect(),
        }
    }

    /// A field of this file, adding its name to the key table if it is new.
    pub fn intern(&mut self, name: &str, value: Value) -> Result<Field, Error> {
        let key = match self.key(name, value.kind()) {
            Some(key) => key,
            None => {
                let key = u16::try_from(self.keys.len())
                    .map_err(|_| Error::Unencodable("over 65535 keys"))?;

                self.keys.push(Key {
                    name: name.as_bytes().to_vec(),
                    kind: value.kind(),
                });
                self.keys_original = None;

                key
            }
        };

        Ok(Field { key, value })
    }

    /// Appends a field to a chunk of the file.
    pub fn push(&mut self, chunk: [u8; NAME_LEN], name: &str, value: Value) -> Result<(), Error> {
        let field = self.intern(name, value)?;

        self.chunk_mut(chunk)
            .ok_or(Error::Malformed("no such chunk"))?
            .fields_mut()
            .push(field);

        Ok(())
    }

    pub fn keys(&self) -> &[Key] {
        &self.keys
    }

    /// Every chunk except `KEYS`.
    pub fn chunks(&self) -> &[Chunk] {
        &self.chunks
    }

    pub fn chunk(&self, name: [u8; NAME_LEN]) -> Option<&Chunk> {
        self.chunks.iter().find(|chunk| chunk.name == name)
    }

    /// The value stored under `name` among `fields` of this file.
    pub fn value<'a>(&self, fields: &'a [Field], name: &str) -> Option<&'a Value> {
        fields
            .iter()
            .find(|field| {
                self.keys
                    .get(usize::from(field.key))
                    .is_some_and(|key| key.name == name.as_bytes())
            })
            .map(|field| &field.value)
    }

    /// The index of the key with this name and type.
    pub fn key(&self, name: &str, kind: u8) -> Option<u16> {
        self.keys
            .iter()
            .position(|key| key.name == name.as_bytes() && key.kind == kind)
            .and_then(|index| u16::try_from(index).ok())
    }

    /// A new field of this file, if its key table has the name with that type.
    pub fn field(&self, name: &str, value: Value) -> Option<Field> {
        Some(Field {
            key: self.key(name, value.kind())?,
            value,
        })
    }

    pub fn chunk_mut(&mut self, name: [u8; NAME_LEN]) -> Option<&mut Chunk> {
        self.chunks.iter_mut().find(|chunk| chunk.name == name)
    }

    pub fn to_bytes(&self) -> Result<Vec<u8>, Error> {
        let mut stored: Vec<([u8; NAME_LEN], bool, Cow<'_, [u8]>)> =
            Vec::with_capacity(self.chunks.len() + 1);

        for chunk in &self.chunks {
            let bytes = match &chunk.original {
                Some(original) => Cow::Borrowed(original.as_slice()),
                None => {
                    let payload = value::encode_fields(&chunk.fields, &self.keys)?;

                    Cow::Owned(deflate(payload, chunk.compressed)?)
                }
            };

            stored.push((chunk.name, chunk.compressed, bytes));
        }

        let keys = match &self.keys_original {
            Some(original) => Cow::Borrowed(original.as_slice()),
            None => {
                let payload = value::encode_keys(&self.keys)?;

                Cow::Owned(deflate(payload, self.keys_compressed)?)
            }
        };

        stored.insert(self.keys_position, (KEYS, self.keys_compressed, keys));

        let mut offset = HEADER_LEN + stored.len() * DIRECTORY_ENTRY;
        let mut out = Vec::new();

        out.extend_from_slice(MAGIC);
        out.extend_from_slice(&VERSION.to_le_bytes());
        out.extend_from_slice(&length(stored.len())?);

        for (mut name, compressed, bytes) in stored.iter().map(|(n, c, b)| (*n, *c, b)) {
            if compressed {
                name[FLAG_LETTER] |= COMPRESSED;
            }

            out.extend_from_slice(&name);
            out.extend_from_slice(&length(bytes.len())?);
            out.extend_from_slice(&length(offset)?);
            offset += bytes.len();
        }

        for (_, _, bytes) in &stored {
            out.extend_from_slice(bytes);
        }

        Ok(out)
    }
}

/// Proves that a real file is fully understood: it is written back byte for byte,
/// and encoding every chunk from its decoded fields gives the same content.
pub fn verify_lossless(bytes: &[u8]) -> Result<(), Error> {
    let save = SaveFile::parse(bytes)?;

    if save.to_bytes()? != bytes {
        return Err(Error::NotLossless(*b"file"));
    }

    for chunk in &save.chunks {
        let Some(original) = &chunk.original else {
            continue;
        };

        if value::encode_fields(&chunk.fields, &save.keys)? != inflate(original, chunk.compressed)?
        {
            return Err(Error::NotLossless(chunk.name));
        }
    }

    Ok(())
}

struct Entry<'a> {
    name: [u8; NAME_LEN],
    compressed: bool,
    stored: &'a [u8],
}

/// Chunks must follow the directory in order, without gaps or trailing bytes,
/// because that is the only layout [`SaveFile::to_bytes`] reproduces.
fn directory(bytes: &[u8]) -> Result<Vec<Entry<'_>>, Error> {
    let mut reader = Reader::new(bytes);

    if reader.take(MAGIC.len())? != MAGIC {
        return Err(Error::Malformed("not a save file"));
    }

    let version = reader.u16()?;

    if version != VERSION {
        return Err(Error::Version(version));
    }

    let count = reader.u32()? as usize;
    let mut end = count
        .checked_mul(DIRECTORY_ENTRY)
        .and_then(|size| size.checked_add(reader.position()))
        .filter(|&end| end <= bytes.len())
        .ok_or(Error::Truncated)?;
    let mut entries = Vec::with_capacity(count);

    for _ in 0..count {
        let mut name = [0; NAME_LEN];

        name.copy_from_slice(reader.take(NAME_LEN)?);

        let compressed = name[FLAG_LETTER] & COMPRESSED != 0;
        let size = reader.u32()? as usize;
        let offset = reader.u32()? as usize;

        name[FLAG_LETTER] &= !COMPRESSED;

        if offset != end {
            return Err(Error::Malformed("chunks are not contiguous"));
        }

        end = offset.checked_add(size).ok_or(Error::Truncated)?;
        entries.push(Entry {
            name,
            compressed,
            stored: bytes.get(offset..end).ok_or(Error::Truncated)?,
        });
    }

    if end != bytes.len() {
        return Err(Error::Malformed("bytes after the last chunk"));
    }

    Ok(entries)
}

/// The game stores an empty chunk as nothing at all, not as an empty zlib stream.
fn inflate(stored: &[u8], compressed: bool) -> Result<Cow<'_, [u8]>, Error> {
    if !compressed || stored.is_empty() {
        return Ok(Cow::Borrowed(stored));
    }

    let mut payload = Vec::new();

    ZlibDecoder::new(stored)
        .take(MAX_CHUNK + 1)
        .read_to_end(&mut payload)
        .map_err(Error::Zlib)?;

    if payload.len() as u64 > MAX_CHUNK {
        return Err(Error::Malformed("chunk too large"));
    }

    Ok(Cow::Owned(payload))
}

fn deflate(payload: Vec<u8>, compressed: bool) -> Result<Vec<u8>, Error> {
    if !compressed || payload.is_empty() {
        return Ok(payload);
    }

    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());

    encoder.write_all(&payload).map_err(Error::Zlib)?;

    encoder.finish().map_err(Error::Zlib)
}

fn length(value: usize) -> Result<[u8; NAME_LEN], Error> {
    u32::try_from(value)
        .map(u32::to_le_bytes)
        .map_err(|_| Error::Unencodable("longer than the format allows"))
}
