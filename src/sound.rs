//! Optional key press sound. The clip is compiled in and decoded once; the
//! audio device is opened only while the setting is on, and any audio failure
//! is logged once and leaves typing unaffected.

const KEY_PRESS: &[u8] = include_bytes!("../sounds/mixkit-hard-single-key-press-in-a-laptop.wav");

pub struct KeySound {
    // Playback stops when the device sink is dropped, so it lives with the clip.
    sink: rodio::MixerDeviceSink,
    clip: rodio::buffer::SamplesBuffer,
}

impl KeySound {
    pub fn open() -> Result<Self, String> {
        let clip = decode(KEY_PRESS)?;
        let mut sink = open_sink()?;
        sink.log_on_drop(false);
        Ok(Self { sink, clip })
    }

    /// Queues one overlapping copy of the clip; never blocks on the device.
    pub fn play(&self) {
        self.sink.mixer().add(self.clip.clone());
    }
}

/// Opens the default output, then on Linux the PipeWire or PulseAudio ALSA
/// plugins: without `pipewire-alsa`, ALSA's `default` targets the raw card,
/// which the sound server already holds ("Device or resource busy").
fn open_sink() -> Result<rodio::MixerDeviceSink, String> {
    let error = match rodio::DeviceSinkBuilder::open_default_sink() {
        Ok(sink) => return Ok(sink),
        Err(error) => format!("Could not open the audio device: {error}"),
    };
    #[cfg(target_os = "linux")]
    {
        use rodio::cpal::traits::{DeviceTrait, HostTrait};
        let devices: Vec<rodio::Device> = rodio::cpal::default_host()
            .output_devices()
            .map(Iterator::collect)
            .unwrap_or_default();
        for name in ["pipewire", "pulse"] {
            let Some(device) = devices
                .iter()
                .find(|d| d.id().is_ok_and(|id| id.id() == name))
            else {
                continue;
            };
            if let Ok(sink) = rodio::DeviceSinkBuilder::from_device(device.clone())
                .and_then(|builder| builder.open_sink_or_fallback())
            {
                return Ok(sink);
            }
        }
    }
    Err(error)
}

/// The key press sound setting and its device, opened on demand.
#[derive(Default)]
pub struct KeySounds {
    enabled: bool,
    player: Option<KeySound>,
    /// Set after an open failure so typing never retries the device per key.
    failed: bool,
    #[cfg(test)]
    pub(crate) plays: usize,
}

impl KeySounds {
    /// Applies the setting; turning it on (again) retries a failed device.
    pub fn set_enabled(&mut self, enabled: bool) {
        if enabled && !self.enabled {
            self.failed = false;
        }
        self.enabled = enabled;
        if !enabled {
            self.player = None;
        } else if self.player.is_none() && !self.failed {
            match KeySound::open() {
                Ok(player) => self.player = Some(player),
                Err(error) => {
                    eprintln!("{error}; key press sound disabled");
                    self.failed = true;
                }
            }
        }
    }

    /// Turns the setting on in tests without touching the real audio device.
    #[cfg(test)]
    pub(crate) fn enable_without_device(&mut self) {
        self.enabled = true;
        self.failed = true;
    }

    pub fn play(&mut self) {
        if !self.enabled {
            return;
        }
        #[cfg(test)]
        {
            self.plays += 1;
        }
        if let Some(player) = &self.player {
            player.play();
        }
    }
}

fn decode(bytes: &'static [u8]) -> Result<rodio::buffer::SamplesBuffer, String> {
    use rodio::Source;
    let decoder = rodio::Decoder::new(std::io::Cursor::new(bytes))
        .map_err(|e| format!("Could not decode the key press sound: {e}"))?;
    let (channels, sample_rate) = (decoder.channels(), decoder.sample_rate());
    let samples: Vec<rodio::Sample> = decoder.collect();
    if samples.is_empty() {
        return Err("The key press sound is empty.".into());
    }
    Ok(rodio::buffer::SamplesBuffer::new(
        channels,
        sample_rate,
        samples,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_clip_decodes_to_a_short_sound() {
        use rodio::Source;
        let clip = decode(KEY_PRESS).unwrap();
        let duration = clip.total_duration().unwrap();
        assert!(duration > std::time::Duration::ZERO);
        assert!(duration < std::time::Duration::from_secs(1));
    }
}
