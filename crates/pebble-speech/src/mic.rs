//! The microphone, open only between the two `\` presses. Copied from Odyn's mic code.
//! The sound stays in memory and is dropped after transcription.

use std::sync::{Arc, Mutex, PoisonError};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};

use crate::Take;

/// An open microphone. It closes when this is dropped.
pub struct Recording {
    _stream: Stream,
    take: Arc<Mutex<Take>>,
}

impl Recording {
    /// Opens the default input device as the system has it set and starts recording.
    pub fn start() -> Result<Recording, String> {
        let device = cpal::default_host()
            .default_input_device()
            .ok_or("no microphone found")?;
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let take = Arc::new(Mutex::new(Take::new(
            config.sample_rate(),
            config.channels(),
        )));
        let format = config.sample_format();
        let config = StreamConfig::from(config);
        let heard = take.clone();
        let stream = match format {
            SampleFormat::F32 => listen::<f32>(&device, config, heard),
            SampleFormat::I16 => listen::<i16>(&device, config, heard),
            SampleFormat::U16 => listen::<u16>(&device, config, heard),
            SampleFormat::I32 => listen::<i32>(&device, config, heard),
            SampleFormat::U8 => listen::<u8>(&device, config, heard),
            other => return Err(format!("unsupported microphone format {other:?}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Recording {
            _stream: stream,
            take,
        })
    }

    /// Closes the microphone and gives back what it heard.
    pub fn stop(self) -> Take {
        drop(self._stream);
        let take = self.take.lock().unwrap_or_else(PoisonError::into_inner);
        take.clone()
    }
}

fn listen<T>(
    device: &cpal::Device,
    config: StreamConfig,
    take: Arc<Mutex<Take>>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let hear = move |sound: &[T], _: &cpal::InputCallbackInfo| {
        let mut take = take.lock().unwrap_or_else(PoisonError::into_inner);
        take.push(sound.iter().map(|s| f32::from_sample(*s)));
    };
    let warn = |e| eprintln!("microphone problem: {e}");
    device
        .build_input_stream(config, hear, warn, None)
        .map_err(|e| e.to_string())
}
