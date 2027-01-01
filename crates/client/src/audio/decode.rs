//! The two formats of the game's recordings: 16 bit PCM in WAV files, which are
//! unpacked once, and Ogg Vorbis, which is unpacked while it plays so that the
//! music does not have to lie in memory twice over.

use std::io::Cursor;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use lewton::inside_ogg::OggStreamReader;

const PCM: u16 = 1;
const PCM_BITS: u16 = 16;
const MOST_CHANNELS: u16 = 2;
/// What a full 16 bit sample is divided by.
const FULL_SCALE: f32 = 32_768.0;

/// One moment of both speakers.
pub type Frame = [f32; 2];

/// A recording ready to be played.
#[derive(Clone)]
pub enum Recording {
    Pcm {
        /// Frames a second.
        rate: u32,
        frames: Arc<[[i16; 2]]>,
    },
    /// A whole Ogg Vorbis file.
    Vorbis(Arc<[u8]>),
}

/// Where a voice is reading from.
pub enum Source {
    Pcm { rate: u32, frames: Arc<[[i16; 2]]> },
    Vorbis(Box<Vorbis>),
}

pub struct Vorbis {
    reader: OggStreamReader<Cursor<Arc<[u8]>>>,
    /// Decoded frames that may still be needed, the first of which is number `start`.
    held: Vec<Frame>,
    start: usize,
    ended: bool,
}

impl Recording {
    pub fn read(data: Vec<u8>) -> Result<Self> {
        if data.starts_with(b"OggS") {
            let data: Arc<[u8]> = data.into();

            Vorbis::open(data.clone())?;

            return Ok(Self::Vorbis(data));
        }

        wave(&data)
    }

    pub fn source(&self) -> Result<Source> {
        Ok(match self {
            Self::Pcm { rate, frames } => Source::Pcm {
                rate: *rate,
                frames: frames.clone(),
            },
            Self::Vorbis(data) => Source::Vorbis(Box::new(Vorbis::open(data.clone())?)),
        })
    }
}

impl Source {
    pub fn rate(&self) -> u32 {
        match self {
            Self::Pcm { rate, .. } => *rate,
            Self::Vorbis(vorbis) => vorbis.reader.ident_hdr.audio_sample_rate,
        }
    }

    /// The frame of this number, or `None` past the end. Numbers must not go back
    /// by more than one from the last asked.
    pub fn frame(&mut self, number: usize) -> Option<Frame> {
        match self {
            Self::Pcm { frames, .. } => frames
                .get(number)
                .map(|frame| frame.map(|sample| f32::from(sample) / FULL_SCALE)),
            Self::Vorbis(vorbis) => vorbis.frame(number),
        }
    }
}

impl Vorbis {
    fn open(data: Arc<[u8]>) -> Result<Self> {
        let reader = OggStreamReader::new(Cursor::new(data)).context("reading an Ogg file")?;

        ensure!(
            (1..=MOST_CHANNELS).contains(&u16::from(reader.ident_hdr.audio_channels)),
            "an Ogg file with more than two channels"
        );

        Ok(Self {
            reader,
            held: Vec::new(),
            start: 0,
            ended: false,
        })
    }

    /// Unpacks the next packet; a damaged one ends the recording.
    fn unpack(&mut self) {
        match self.reader.read_dec_packet_itl() {
            Ok(Some(samples)) => {
                let channels = usize::from(self.reader.ident_hdr.audio_channels);

                self.held
                    .extend(samples.chunks_exact(channels).map(|frame| {
                        let left = f32::from(frame[0]) / FULL_SCALE;
                        let right = f32::from(frame[channels - 1]) / FULL_SCALE;

                        [left, right]
                    }));
            }
            Ok(None) | Err(_) => self.ended = true,
        }
    }

    fn frame(&mut self, number: usize) -> Option<Frame> {
        while !self.ended && number >= self.start + self.held.len() {
            // All but the frame before the asked one is done with.
            let done = number.saturating_sub(self.start + 1).min(self.held.len());

            self.held.drain(..done);
            self.start += done;
            self.unpack();
        }

        self.held.get(number.checked_sub(self.start)?).copied()
    }
}

fn wave(data: &[u8]) -> Result<Recording> {
    ensure!(
        data.get(..4) == Some(b"RIFF") && data.get(8..12) == Some(b"WAVE"),
        "neither a WAV nor an Ogg file"
    );

    let mut rest = &data[12..];
    let mut format = None;

    while let Some((header, body)) = rest.split_first_chunk::<8>() {
        let length = u32::from_le_bytes([header[4], header[5], header[6], header[7]]) as usize;
        let chunk = body.get(..length).context("a WAV chunk ends early")?;

        match &header[..4] {
            b"fmt " => {
                let number = |at: usize| {
                    chunk
                        .get(at..)
                        .and_then(|rest| rest.first_chunk::<2>())
                        .map(|&bytes| u16::from_le_bytes(bytes))
                        .context("a short WAV format")
                };
                let (kind, channels, bits) = (number(0)?, number(2)?, number(14)?);
                let rate = u32::from(number(4)?) | u32::from(number(6)?) << 16;

                ensure!(
                    kind == PCM
                        && bits == PCM_BITS
                        && (1..=MOST_CHANNELS).contains(&channels)
                        && rate > 0,
                    "not a 16 bit PCM WAV file"
                );

                format = Some((usize::from(channels), rate));
            }
            b"data" => {
                let (channels, rate) = format.context("WAV samples before their format")?;
                let (samples, _) = chunk.as_chunks::<2>();
                let frames = samples
                    .chunks_exact(channels)
                    .map(|frame| {
                        [
                            i16::from_le_bytes(frame[0]),
                            i16::from_le_bytes(frame[channels - 1]),
                        ]
                    })
                    .collect();

                return Ok(Recording::Pcm { rate, frames });
            }
            _ => {}
        }

        // Chunks start on even places.
        rest = body.get(length + length % 2..).unwrap_or_default();
    }

    anyhow::bail!("a WAV file without samples")
}

#[cfg(test)]
mod tests;
