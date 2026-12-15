//! L'uscita audio con cpal: il sintetizzatore gira nel thread dell'audio e riceve i segnali da
//! un canale, senza bloccare né allocare.

use core::fmt;
use std::sync::mpsc::{Receiver, Sender, channel};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use hirahira_garden::Sound;

use crate::cue::Cue;
use crate::synth::Synth;

/// L'audio non parte.
#[derive(Debug)]
pub enum Error {
    /// Non c'è un'uscita audio.
    NoDevice,
    /// L'uscita non accetta campioni in virgola mobile.
    Unsupported,
    /// Il sistema audio ha rifiutato.
    Backend(cpal::Error),
}

impl fmt::Display for Error {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::NoDevice => formatter.write_str("nessuna uscita audio"),
            Self::Unsupported => formatter.write_str("formato audio non supportato"),
            Self::Backend(error) => write!(formatter, "audio: {error}"),
        }
    }
}

impl std::error::Error for Error {}

enum Command {
    Cue(Cue),
    Volume(f32),
    Ambience(bool),
}

/// Suona la musica e gli effetti del gioco.
pub struct Speaker {
    _stream: cpal::Stream,
    commands: Sender<Command>,
}

impl fmt::Debug for Speaker {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.debug_struct("Speaker").finish_non_exhaustive()
    }
}

impl Speaker {
    /// Apre l'uscita audio predefinita e comincia a suonare la musica della stagione `season`.
    ///
    /// # Errors
    ///
    /// Vedi [`Error`].
    pub fn start(seed: u32, season: Sound) -> Result<Self, Error> {
        let device = cpal::default_host().default_output_device().ok_or(Error::NoDevice)?;
        let supported = device.default_output_config().map_err(Error::Backend)?;
        if supported.sample_format() != cpal::SampleFormat::F32 {
            return Err(Error::Unsupported);
        }
        let config = supported.config();
        let channels = usize::from(config.channels);
        let mut synth = Synth::new(config.sample_rate, seed, season);
        let (commands, received): (Sender<Command>, Receiver<Command>) = channel();
        let stream = device
            .build_output_stream(
                config,
                move |out: &mut [f32], _: &cpal::OutputCallbackInfo| {
                    for command in received.try_iter() {
                        match command {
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
        Ok(Self { _stream: stream, commands })
    }

    /// Suona un segnale.
    pub fn cue(&self, cue: Cue) {
        // Se il thread dell'audio si è fermato non c'è niente da fare: il gioco continua muto.
        let _ = self.commands.send(Command::Cue(cue));
    }

    /// Il volume generale, da 0 a 1.
    pub fn set_volume(&self, volume: f32) {
        let _ = self.commands.send(Command::Volume(volume));
    }

    /// Accende o spegne i suoni d'ambiente della stagione.
    pub fn set_ambience(&self, on: bool) {
        let _ = self.commands.send(Command::Ambience(on));
    }
}
