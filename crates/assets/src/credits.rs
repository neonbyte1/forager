//! Texts that are literals of the original's program, read from the player's own
//! `Forager.exe`: the supporters its credits name, which are loaded one after
//! another into `global.v6dd`, and words no language file holds.

/// `mov dword ptr [esp + 4], imm32`, which hands each literal on.
const LOAD: [u8; 4] = [0xC7, 0x44, 0x24, 0x04];
/// The length and FNV-1a hash of the name the list starts with.
const FIRST_LENGTH: usize = 14;
const FIRST_HASH: u64 = 0x5f09_f6e2_00f9_b0dd;
const FNV_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;
/// Far above how many there are and how long a name is.
const MOST_NAMES: usize = 4096;
const LONGEST: usize = 128;
const SECTION_HEADER: usize = 40;

struct Section {
    address: u32,
    offset: u32,
    size: u32,
    code: bool,
}

fn word(bytes: &[u8], at: usize) -> Option<u32> {
    Some(u32::from_le_bytes(bytes.get(at..at + 4)?.try_into().ok()?))
}

fn half(bytes: &[u8], at: usize) -> Option<u16> {
    Some(u16::from_le_bytes(bytes.get(at..at + 2)?.try_into().ok()?))
}

fn sections(program: &[u8]) -> Option<(u32, Vec<Section>)> {
    let header = word(program, 0x3c)? as usize;

    if program.get(header..header + 4)? != b"PE\0\0" {
        return None;
    }

    let count = usize::from(half(program, header + 6)?);
    let optional = usize::from(half(program, header + 20)?);
    // The image base of a 32-bit program.
    let base = word(program, header + 24 + 28)?;
    let sections = (0..count)
        .map(|index| {
            let at = header + 24 + optional + index * SECTION_HEADER;

            Some(Section {
                code: program.get(at..at + 5)? == b".text",
                address: base.wrapping_add(word(program, at + 12)?),
                size: word(program, at + 16)?,
                offset: word(program, at + 20)?,
            })
        })
        .collect::<Option<_>>()?;

    Some((base, sections))
}

/// The text ending in a zero that a program loads from `address`.
fn literal<'a>(program: &'a [u8], sections: &[Section], address: u32) -> Option<&'a str> {
    let section = sections.iter().find(|section| {
        !section.code && address >= section.address && address - section.address < section.size
    })?;
    let start = (section.offset + (address - section.address)) as usize;
    let tail = program.get(start..)?;
    let end = tail.iter().take(LONGEST).position(|&byte| byte == 0)?;

    std::str::from_utf8(&tail[..end]).ok()
}

fn hash(text: &str) -> u64 {
    text.bytes().fold(FNV_BASIS, |hash, byte| {
        (hash ^ u64::from(byte)).wrapping_mul(FNV_PRIME)
    })
}

/// The one text of a program's data with this length and FNV-1a hash.
pub(crate) fn text_of(program: &[u8], length: usize, wanted: u64) -> Option<String> {
    let (_, sections) = sections(program)?;

    sections
        .iter()
        .filter(|section| !section.code)
        .filter_map(|section| {
            program.get(section.offset as usize..(section.offset + section.size) as usize)
        })
        .flat_map(|data| data.split(|&byte| byte == 0))
        .filter(|text| text.len() == length)
        .filter_map(|text| std::str::from_utf8(text).ok())
        .find(|text| hash(text) == wanted)
        .map(str::to_owned)
}

/// `count` texts of a program's data, starting with the one of this length and
/// FNV-1a hash and going on as they follow it. `None` without all of them.
pub(crate) fn run_of(
    program: &[u8],
    length: usize,
    wanted: u64,
    count: usize,
) -> Option<Vec<String>> {
    let (_, sections) = sections(program)?;

    sections
        .iter()
        .filter(|section| !section.code)
        .find_map(|section| {
            let data =
                program.get(section.offset as usize..(section.offset + section.size) as usize)?;
            // The texts are padded apart by zeros.
            let mut texts = data
                .split(|&byte| byte == 0)
                .filter(|text| !text.is_empty());
            let first = texts.find(|text| {
                text.len() == length
                    && std::str::from_utf8(text).is_ok_and(|text| hash(text) == wanted)
            })?;
            let found: Vec<String> = std::iter::once(first)
                .chain(texts)
                .take(count)
                .map(|text| String::from_utf8(text.to_vec()).ok())
                .collect::<Option<_>>()?;

            (found.len() == count).then_some(found)
        })
}

/// The names in their order, up to the empty text that follows them. `None` if
/// this is not the program that names them.
pub(crate) fn supporters(program: &[u8]) -> Option<Vec<String>> {
    let (_, sections) = sections(program)?;
    let text = sections.iter().find(|section| section.code)?;
    let code = program.get(text.offset as usize..(text.offset + text.size) as usize)?;
    let mut names = Vec::new();

    for at in 0..code.len().saturating_sub(LOAD.len() + 3) {
        if code[at..at + LOAD.len()] != LOAD {
            continue;
        }

        let Some(found) =
            word(code, at + LOAD.len()).and_then(|address| literal(program, &sections, address))
        else {
            continue;
        };

        if names.is_empty() && !(found.len() == FIRST_LENGTH && hash(found) == FIRST_HASH) {
            continue;
        }

        if found.is_empty() || names.len() >= MOST_NAMES {
            return Some(names);
        }

        names.push(found.to_owned());
    }

    None
}

#[cfg(test)]
mod tests;
