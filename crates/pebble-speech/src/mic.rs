//! The microphone, open while listening is on. Based on Odyn's mic code.
//! Sound is handed on in memory as it arrives and is never written to disk.

use std::sync::mpsc::Sender;

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, Sample, SampleFormat, SizedSample, Stream, StreamConfig};

/// An open microphone. It closes when this is dropped.
pub struct Listener {
    _stream: Stream,
    rate: u32,
    name: String,
}

/// The Mac's own microphone. CoreAudio gives it this fixed id on every Mac that has one.
const BUILT_IN: &str = "BuiltInMicrophoneDevice";

impl Listener {
    /// Opens the Mac's own microphone, or the default input if it has none, and sends its
    /// sound, mixed to one channel, to `out`. The sender must not block: it runs on the audio thread.
    pub fn start(out: Sender<Vec<f32>>) -> Result<Listener, String> {
        let host = cpal::default_host();
        // A Bluetooth headset mic sends call-quality sound and turns its music to call quality too.
        let built_in = host.input_devices().ok().and_then(|mut all| {
            all.find(|d| d.id().is_ok_and(|id| id.to_string().ends_with(BUILT_IN)))
        });
        let device = built_in
            .or_else(|| host.default_input_device())
            .ok_or("no microphone found")?;
        let name = device
            .description()
            .map(|d| d.name().to_string())
            .unwrap_or_else(|_| "an unnamed microphone".into());
        let config = device.default_input_config().map_err(|e| e.to_string())?;
        let (rate, channels) = (config.sample_rate(), usize::from(config.channels().max(1)));
        let format = config.sample_format();
        let config = StreamConfig::from(config);
        let stream = match format {
            SampleFormat::F32 => listen::<f32>(&device, config, channels, out),
            SampleFormat::I16 => listen::<i16>(&device, config, channels, out),
            SampleFormat::U16 => listen::<u16>(&device, config, channels, out),
            SampleFormat::I32 => listen::<i32>(&device, config, channels, out),
            SampleFormat::U8 => listen::<u8>(&device, config, channels, out),
            other => return Err(format!("unsupported microphone format {other:?}")),
        }?;
        stream.play().map_err(|e| e.to_string())?;
        Ok(Listener {
            _stream: stream,
            rate,
            name,
        })
    }

    /// The sample rate of the sound it sends.
    pub fn rate(&self) -> u32 {
        self.rate
    }

    pub fn name(&self) -> &str {
        &self.name
    }
}

fn listen<T>(
    device: &cpal::Device,
    config: StreamConfig,
    channels: usize,
    out: Sender<Vec<f32>>,
) -> Result<Stream, String>
where
    T: SizedSample,
    f32: FromSample<T>,
{
    let hear = move |sound: &[T], _: &cpal::InputCallbackInfo| {
        let mono = sound
            .chunks(channels)
            .map(|c| c.iter().map(|s| f32::from_sample(*s)).sum::<f32>() / channels as f32)
            .collect();
        let _ = out.send(mono);
    };
    let warn = |e| eprintln!("microphone problem: {e}");
    device
        .build_input_stream(config, hear, warn, None)
        .map_err(|e| e.to_string())
}
