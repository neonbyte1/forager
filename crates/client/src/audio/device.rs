//! The speakers: a `cpal` stream that asks the mixer for what is next.

use std::io::Write;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result, bail};
use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SampleFormat, SizedSample, Stream, StreamConfig};

use super::mixer::Mixer;

/// The speakers that are to be played to, before anything is mixed for them.
pub struct Device {
    device: cpal::Device,
    format: SampleFormat,
    config: StreamConfig,
}

impl Device {
    pub fn default_output() -> Result<Self> {
        let device = cpal::default_host()
            .default_output_device()
            .context("no audio output device")?;
        let supported = device.default_output_config()?;

        Ok(Self {
            format: supported.sample_format(),
            config: supported.config(),
            device,
        })
    }

    /// Frames a second it plays.
    pub fn rate(&self) -> u32 {
        self.config.sample_rate
    }

    /// Plays what the mixer holds until the stream is dropped.
    pub fn start(&self, mixer: Arc<Mutex<Mixer>>) -> Result<Stream> {
        let stream = match self.format {
            SampleFormat::F32 => self.stream::<f32>(mixer)?,
            SampleFormat::I16 => self.stream::<i16>(mixer)?,
            SampleFormat::I32 => self.stream::<i32>(mixer)?,
            SampleFormat::U16 => self.stream::<u16>(mixer)?,
            other => bail!("unsupported sample format {other}"),
        };

        stream.play()?;

        Ok(stream)
    }

    fn stream<T>(&self, mixer: Arc<Mutex<Mixer>>) -> Result<Stream>
    where
        T: SizedSample + FromSample<f32>,
    {
        let channels = usize::from(self.config.channels);
        // Kept between calls, so that the audio thread hardly ever allocates.
        let mut mixed = Vec::new();

        Ok(self.device.build_output_stream(
            self.config,
            move |out: &mut [T], _: &cpal::OutputCallbackInfo| {
                mixed.resize(out.len(), 0.0);
                mixer
                    .lock()
                    .unwrap_or_else(PoisonError::into_inner)
                    .render(&mut mixed, channels);

                for (sample, &from) in out.iter_mut().zip(&mixed) {
                    *sample = T::from_sample(from);
                }
            },
            // `eprintln!` panics on a closed pipe, and a panic here aborts the game.
            |error| {
                let _ = writeln!(std::io::stderr(), "Audio: {error}");
            },
            None,
        )?)
    }
}
