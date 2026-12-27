//! The audio output with cpal: the synthesiser runs in the audio thread and receives the cues from
//! a channel, without blocking or allocating.

use core::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hirahira_garden::Sound;

use crate::cue::Cue;
use crate::synth::{Place, Synth};

/// The audio does not start.
#[derive(Debug)]
pub enum Error {
    /// There is no audio output.
    NoDevice,
    /// The output does not accept floating-point samples.
    Unsupported,
    /// The audio system refused.
    Backend(cpal::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => formatter.write_str("no audio output"),
            Self::Unsupported => formatter.write_str("unsupported audio format"),
            Self::Backend(error) => write!(formatter, "audio: {error}"),
        }
    }
}

impl std::error::Error for Error {}

enum Command {
    Restart(Box<Synth>),
    Cue(Cue),
    Volume(f32),
    Ambience(bool),
}

/// Plays the game's music and effects.
pub struct Speaker {
    _stream: cpal::Stream,
    commands: Sender<Command>,
    sample_rate: u32,
}

impl fmt::Debug for Speaker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Speaker").finish_non_exhaustive()
    }
}

impl Speaker {
    /// Opens the default audio output and starts playing in `place`: the pond of the title screen
    /// or the garden of the game, in season `season`.
    ///
    /// # Errors
    ///
    /// See [`Error`].
    pub fn start(seed: u32, season: Sound, place: Place) -> Result<Self, Error> {
        let device = cpal::default_host().default_output_device().ok_or(Error::NoDevice)?;
        let supported = device.default_output_config().map_err(Error::Backend)?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return Err(Error::Unsupported);
        }
        let config = supported.config();
        let channels = usize::from(config.channels);
        let sample_rate = config.sample_rate;
        let mut synth = Synth::new(sample_rate, seed, season).at(place);
        let (commands, received): (Sender<Command>, Receiver<Command>) = channel();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for command in received.try_iter() {
                        match command {
                            Command::Restart(new) => synth = *new,
                            Command::Cue(cue) => synth.cue(cue),
                            Command::Volume(volume) => synth.set_volume(volume),
                            Command::Ambience(on) => synth.set_ambience(on),
                        }
                    }
                    synth.render(out, channels);
                },
                |error| eprintln!("HiraHira, audio: {error}"),
                None,
            )
            .map_err(Error::Backend)?;
        stream.play().map_err(Error::Backend)?;
        Ok(Self { _stream: stream, commands, sample_rate })
    }

    /// Starts again in `place`, in season `season`, on the same output: a browser may keep a new one
    /// silent until the next gesture of the player. The volume and the ambience have to be set again.
    pub fn restart(&self, seed: u32, season: Sound, place: Place) {
        let synth = Synth::new(self.sample_rate, seed, season).at(place);
        let _ = self.commands.send(Command::Restart(Box::new(synth)));
    }

    /// Plays a cue.
    pub fn cue(&self, cue: Cue) {
        // If the audio thread has stopped there is nothing to do: the game goes on silent.
        let _ = self.commands.send(Command::Cue(cue));
    }

    /// The master volume, from 0 to 1.
    pub fn set_volume(&self, volume: f32) {
        let _ = self.commands.send(Command::Volume(volume));
    }

    /// Turns the season's ambient sounds on or off.
    pub fn set_ambience(&self, on: bool) {
        let _ = self.commands.send(Command::Ambience(on));
    }
}
