// SPDX-License-Identifier: Apache-2.0
//! Plays the sounds of the game with the engine's own player. Sea, wind, birds, people and music go on
//! all the time, so they are mixed here into one sound: six of them, each with its own way through
//! the player, took a fifth of a processor of a phone.

use crate::{
    audio::{self, Hush, Loop, Sound},
    away, bundle,
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source, Volume},
    platform::collections::HashMap,
    prelude::*,
};
use lewton::{inside_ogg::OggStreamReader, samples::InterleavedSamples};
use std::{
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc::{Receiver, sync_channel},
    },
    time::Duration,
};

pub struct SpeakerPlugin;

impl Plugin for SpeakerPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Bed>()
            .init_resource::<Files>()
            .init_resource::<New>()
            .add_systems(Startup, load)
            .add_systems(PreUpdate, hush.after(away::turn).run_if(resource_changed::<Hush>))
            // The engine starts sounds after the transforms. What is faded out must be gone by then.
            .add_systems(PostUpdate, (once, begin, follow).chain().after(audio::fade).before(TransformSystems::Propagate));
    }
}

#[derive(Resource, Default)]
struct Files(HashMap<String, Handle<AudioSource>>);

fn load(
    mut commands: Commands,
    mut files: ResMut<Files>,
    server: Res<AssetServer>,
    new: Res<New>,
    mut beds: ResMut<Assets<Bed>>,
) {
    files.0 = bundle::list("sound", ".ogg").into_iter().map(|f| (f.clone(), server.load(f))).collect();
    commands.spawn(AudioPlayer(beds.add(Bed(new.clone()))));
}

fn once(mut commands: Commands, files: Res<Files>, mut news: MessageReader<Sound>) {
    for s in news.read() {
        let Some(h) = files.0.get(&s.file) else { continue };
        let volume = Volume::Linear(s.volume);
        commands.spawn((AudioPlayer(h.clone()), PlaybackSettings { volume, speed: s.speed, ..PlaybackSettings::DESPAWN }));
    }
}

/// The loudness of a sound that goes on, as the mixer hears it. The sound ends with this.
#[derive(Component)]
struct Loud(Arc<AtomicU32>);

fn begin(
    mut commands: Commands,
    files: Res<Files>,
    sources: Res<Assets<AudioSource>>,
    new: Res<New>,
    waiting: Query<(Entity, &Loop), Without<Loud>>,
) {
    for (e, l) in &waiting {
        let Some(source) = files.0.get(&l.file).and_then(|h| sources.get(h)) else { continue };
        let loud = Arc::new(AtomicU32::new(l.volume.to_bits()));
        match Track::new(source.clone(), loud.clone()) {
            Some(t) => new.0.lock().unwrap_or_else(|e| e.into_inner()).push(t),
            None => warn!("{} does not play, it needs two channels at {RATE} Hz", l.file),
        }
        commands.entity(e).insert(Loud(loud));
        // To open one takes a phone half a picture.
        break;
    }
}

fn follow(all: Query<(&Loop, &Loud)>) {
    all.iter().for_each(|(l, loud)| loud.0.store(l.volume.to_bits(), Relaxed));
}

fn hush(hush: Res<Hush>, all: Query<&AudioSink>) {
    all.iter().for_each(|s| if hush.0 { s.pause() } else { s.play() });
}

/// All files that go on have this many samples a second, and two channels.
const RATE: u32 = 44100;

/// Tracks on their way to the mixer.
#[derive(Resource, Clone, Default)]
struct New(Arc<Mutex<Vec<Track>>>);

/// All sounds that go on, as one.
#[derive(Asset, TypePath, Clone)]
struct Bed(New);

impl Decodable for Bed {
    type Decoder = Mixer;

    fn decoder(&self) -> Mixer {
        let (send, blocks) = sync_channel(AHEAD);
        let new = self.0.clone();
        // The card asks for sound and waits for no more than a few milliseconds, and to unpack six
        // sounds at the same time can take a phone longer. It ends when nobody takes the blocks any more.
        let work = move || {
            let mut all = vec![];
            while send.send(mixed(&new, &mut all)).is_ok() {}
        };
        if let Err(e) = std::thread::Builder::new().name("sound".into()).spawn(work) {
            error!("no thread for the lasting sounds: {e}");
        }
        Mixer { blocks, out: vec![], at: 0 }
    }
}

/// Samples that are mixed in one go, about a hundredth of a second.
const BLOCK: usize = 1024;
/// Blocks that are ready before the card asks for them, about a tenth of a second.
const AHEAD: usize = 8;
/// Nobody hears less than this.
const SILENT: f32 = 0.0005;

struct Track {
    file: OggStreamReader<Cursor<AudioSource>>,
    loud: Arc<AtomicU32>,
    /// Loudness at the end of the last block.
    was: f32,
    ready: Vec<f32>,
    at: usize,
}

impl Track {
    fn new(source: AudioSource, loud: Arc<AtomicU32>) -> Option<Self> {
        let file = OggStreamReader::new(Cursor::new(source)).ok()?;
        let fits = file.ident_hdr.audio_channels == 2 && file.ident_hdr.audio_sample_rate == RATE;
        fits.then_some(Self { file, loud, was: 0.0, ready: vec![], at: 0 })
    }

    /// The next samples, from the beginning again after the last one.
    fn more(&mut self) -> bool {
        let (mut ends, mut bad) = (0, 0);
        while ends < 2 && bad < 9 {
            match self.file.read_dec_packet_generic::<InterleavedSamples<f32>>() {
                Ok(Some(p)) if p.samples.is_empty() => {}
                Ok(Some(p)) => {
                    (self.ready, self.at) = (p.samples, 0);
                    return true;
                }
                Ok(None) => {
                    ends += 1;
                    if self.file.seek_absgp_pg(0).is_err() {
                        return false;
                    }
                }
                // From the beginning on there are three packets without sound.
                Err(_) => bad += 1,
            }
        }
        false
    }

    /// Adds itself to `out`. False when it is over.
    fn mix(&mut self, out: &mut [f32]) -> bool {
        if Arc::strong_count(&self.loud) == 1 {
            return false;
        }
        let (from, to) = (self.was, f32::from_bits(self.loud.load(Relaxed)));
        self.was = to;
        // It stands still while nobody hears it.
        if from.max(to) < SILENT {
            return true;
        }
        let (all, mut done) = (out.len(), 0);
        while done < all {
            if self.at == self.ready.len() && !self.more() {
                return false;
            }
            let n = (all - done).min(self.ready.len() - self.at);
            for (i, (o, s)) in out[done..done + n].iter_mut().zip(&self.ready[self.at..]).enumerate() {
                *o += s * (from + (to - from) * (done + i) as f32 / all as f32);
            }
            (done, self.at) = (done + n, self.at + n);
        }
        true
    }
}

/// The next block of all tracks together. Those that are over leave.
fn mixed(new: &New, all: &mut Vec<Track>) -> Vec<f32> {
    all.append(&mut new.0.lock().unwrap_or_else(|e| e.into_inner()));
    let mut out = vec![0.0; BLOCK];
    all.retain_mut(|t| t.mix(&mut out));
    out
}

struct Mixer {
    blocks: Receiver<Vec<f32>>,
    out: Vec<f32>,
    at: usize,
}

impl Iterator for Mixer {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        if self.at == self.out.len() {
            // Silence is better than a card that waits.
            self.out = self.blocks.try_recv().unwrap_or_else(|_| vec![0.0; BLOCK]);
            self.at = 0;
        }
        self.at += 1;
        Some(self.out[self.at - 1])
    }
}

impl Source for Mixer {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        const { ChannelCount::new(2).unwrap() }
    }
    fn sample_rate(&self) -> SampleRate {
        const { SampleRate::new(RATE).unwrap() }
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sounds_go_round_without_a_gap_and_stop_when_let_go() {
        let file = std::path::Path::new(&bundle::folder()).join("sound/crowd_murmur.ogg");
        // Only where the bundle is there.
        let Ok(bytes) = std::fs::read(file) else { return };
        let (loud, new) = (Arc::new(AtomicU32::new(1f32.to_bits())), New::default());
        new.0.lock().unwrap().push(Track::new(AudioSource { bytes: bytes.into() }, loud.clone()).unwrap());
        let mut all = vec![];
        let mut next = |n: usize| (0..n).flat_map(|_| mixed(&new, &mut all)).collect::<Vec<_>>();
        // It lasts 24 seconds.
        let minute = next(RATE as usize * 2 * 60 / BLOCK);
        let still = |tenth: &[f32]| tenth.iter().all(|s| s.abs() < 1e-4);
        assert!(!minute.chunks_exact(RATE as usize / 5).skip(1).any(still));
        loud.store(0, Relaxed);
        next(1);
        assert!(next(1).iter().all(|s| *s == 0.0));
        drop(loud);
        next(1);
        assert!(all.is_empty());
    }
}
