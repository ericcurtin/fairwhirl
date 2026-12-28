// SPDX-License-Identifier: Apache-2.0
//! Plays the sounds of the game with the engine's own player. Sea, wind, birds, people and music go on
//! all the time, so they are mixed here into one sound: six of them, each with its own way through
//! the player, took a fifth of a processor of a phone.
//!
//! The engine opens a sound in the middle of the picture in which it starts. That takes a phone 10 ms or more for
//! each, and a stroke starts several: the picture of the impact was late every time. So nothing is opened there:
//! short sounds are unpacked once at the start, and longer ones by a thread of their own.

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
    collections::VecDeque,
    io::Cursor,
    sync::{
        Arc, Mutex,
        atomic::{AtomicU32, Ordering::Relaxed},
        mpsc::{Receiver, TryRecvError, sync_channel},
    },
    time::Duration,
};

pub struct SpeakerPlugin;

impl Plugin for SpeakerPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Bed>()
            .add_audio_source::<Short>()
            .add_audio_source::<Long>()
            .init_resource::<Files>()
            .init_resource::<Unpacked>()
            .init_resource::<New>()
            .add_systems(Startup, load)
            .add_systems(Update, unpack)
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

fn once(
    mut commands: Commands,
    (files, sources): (Res<Files>, Res<Assets<AudioSource>>),
    unpacked: Res<Unpacked>,
    mut long: ResMut<Assets<Long>>,
    mut news: MessageReader<Sound>,
) {
    for s in news.read() {
        let how = PlaybackSettings { volume: Volume::Linear(s.volume), speed: s.speed, ..PlaybackSettings::DESPAWN };
        if let Some(h) = unpacked.all.get(&s.file) {
            commands.spawn((AudioPlayer(h.clone()), how));
        } else if let Some(source) = files.0.get(&s.file).and_then(|h| sources.get(h)) {
            commands.spawn((AudioPlayer(long.add(Long(source.clone()))), how));
        }
    }
}

/// Files up to this many seconds are unpacked at the start. All of them together take 8 MB.
const SHORT: f32 = 1.25;

/// As the engine unpacks them, so that every sample is the same.
type Samples = InterleavedSamples<f32>;

/// Channels, samples a second and seconds, as the first and the last page of the file have them.
fn shape(file: &[u8]) -> Option<(ChannelCount, SampleRate, f32)> {
    let first = file.windows(7).take(256).position(|w| w == b"\x01vorbis")?;
    let channels = ChannelCount::new(*file.get(first + 11)? as u16)?;
    let rate = u32::from_le_bytes(file.get(first + 12..first + 16)?.try_into().ok()?);
    let last = file.windows(4).rposition(|w| w == b"OggS")?;
    let samples = u64::from_le_bytes(file.get(last + 6..last + 14)?.try_into().ok()?);
    Some((channels, SampleRate::new(rate)?, samples as f32 / rate as f32))
}

/// A sound that is ready.
#[derive(Asset, TypePath, Clone)]
struct Short {
    samples: Arc<[f32]>,
    channels: ChannelCount,
    rate: SampleRate,
}

impl Short {
    fn new(source: AudioSource) -> Option<Self> {
        let (channels, rate, _) = shape(&source.bytes)?;
        let (mut file, mut all) = (OggStreamReader::new(Cursor::new(source)).ok()?, vec![]);
        while let Ok(Some(p)) = file.read_dec_packet_generic::<Samples>() {
            all.extend(p.samples);
        }
        Some(Self { samples: all.into(), channels, rate })
    }
}

#[derive(Resource, Default)]
struct Unpacked {
    all: HashMap<String, Handle<Short>>,
    /// What the thread has finished. Nothing before it has begun.
    done: Option<Arc<Mutex<Vec<(String, Short)>>>>,
}

/// Unpacks the short ones beside the game, once all files are there.
fn unpack(files: Res<Files>, sources: Res<Assets<AudioSource>>, mut to: ResMut<Unpacked>, mut shorts: ResMut<Assets<Short>>) {
    if let Some(done) = &to.done {
        if Arc::strong_count(done) == 1 && done.lock().is_ok_and(|d| d.is_empty()) {
            return;
        }
        let new = std::mem::take(&mut *done.lock().unwrap_or_else(|e| e.into_inner()));
        to.all.extend(new.into_iter().map(|(name, s)| (name, shorts.add(s))));
        return;
    }
    let all: Option<Vec<_>> = files.0.iter().map(|(name, h)| Some((name.clone(), sources.get(h)?.clone()))).collect();
    let Some(mut all) = all else { return };
    all.retain(|(_, s)| shape(&s.bytes).is_some_and(|s| s.2 <= SHORT));
    let done = Arc::new(Mutex::new(vec![]));
    to.done = Some(done.clone());
    let work = move || {
        for (name, source) in all {
            if let Some(s) = Short::new(source) {
                done.lock().unwrap_or_else(|e| e.into_inner()).push((name, s));
            }
        }
    };
    if let Err(e) = std::thread::Builder::new().name("unpack".into()).spawn(work) {
        error!("no thread for the short sounds: {e}");
    }
}

impl Decodable for Short {
    type Decoder = Ready;

    fn decoder(&self) -> Ready {
        Ready { sound: self.clone(), at: 0 }
    }
}

struct Ready {
    sound: Short,
    at: usize,
}

impl Iterator for Ready {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        self.at += 1;
        self.sound.samples.get(self.at - 1).copied()
    }
}

impl Source for Ready {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.sound.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.sound.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
}

/// A sound that a thread of its own unpacks while it plays.
#[derive(Asset, TypePath, Clone)]
struct Long(AudioSource);

impl Decodable for Long {
    type Decoder = Coming;

    fn decoder(&self) -> Coming {
        let (send, parts) = sync_channel(16);
        let source = self.0.clone();
        let (channels, rate, _) =
            shape(&source.bytes).unwrap_or(const { (ChannelCount::new(2).unwrap(), SampleRate::new(RATE).unwrap(), 0.0) });
        let work = move || {
            let Ok(mut file) = OggStreamReader::new(Cursor::new(source)) else { return };
            while let Ok(Some(p)) = file.read_dec_packet_generic::<Samples>() {
                if send.send(p.samples).is_err() {
                    return;
                }
            }
        };
        if let Err(e) = std::thread::Builder::new().name("sound once".into()).spawn(work) {
            error!("no thread for a sound: {e}");
        }
        Coming { parts, part: vec![], at: 0, channels, rate }
    }
}

struct Coming {
    parts: Receiver<Vec<f32>>,
    part: Vec<f32>,
    at: usize,
    channels: ChannelCount,
    rate: SampleRate,
}

impl Iterator for Coming {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        while self.at == self.part.len() {
            self.part = match self.parts.try_recv() {
                Ok(p) => p,
                // Until the thread has opened the file, a millisecond or so of silence at a time.
                Err(TryRecvError::Empty) => vec![0.0; 64 * self.channels.get() as usize],
                Err(TryRecvError::Disconnected) => return None,
            };
            self.at = 0;
        }
        self.at += 1;
        Some(self.part[self.at - 1])
    }
}

impl Source for Coming {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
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
        new.0.lock().unwrap_or_else(|e| e.into_inner()).push_back((source.clone(), loud.clone()));
        commands.entity(e).insert(Loud(loud));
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

/// Files on their way to the mixer, and how loud they are.
#[derive(Resource, Clone, Default)]
struct New(Arc<Mutex<VecDeque<(AudioSource, Arc<AtomicU32>)>>>);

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
    // One for each block: to open it takes a phone 10 ms, and there are only so many blocks ahead.
    let next = new.0.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
    if let Some((source, loud)) = next {
        match Track::new(source, loud) {
            Some(t) => all.push(t),
            None => warn!("a lasting sound does not play, it needs two channels at {RATE} Hz"),
        }
    }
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
        new.0.lock().unwrap().push_back((AudioSource { bytes: bytes.into() }, loud.clone()));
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

    #[test]
    fn a_sound_is_the_same_whoever_unpacks_it() {
        for file in bundle::list("sound", ".ogg") {
            let Ok(bytes) = std::fs::read(std::path::Path::new(&bundle::folder()).join(&file)) else { continue };
            let source = AudioSource { bytes: bytes.into() };
            let Some((channels, rate, seconds)) = shape(&source.bytes) else { panic!("{file} has no shape") };
            if seconds > 10.0 {
                continue;
            }
            let engine = source.decoder();
            assert_eq!((engine.channels(), engine.sample_rate()), (channels, rate), "{file}");
            let engine: Vec<f32> = engine.collect();
            let short: Vec<f32> = Short::new(source.clone()).unwrap().decoder().collect();
            assert!((short.len() as f32 / rate.get() as f32 / channels.get() as f32 - seconds).abs() < 0.05, "{file}");
            assert!(short == engine, "{file}: {} and {} samples", short.len(), engine.len());
            // Silence comes first, as long as the thread needs.
            let long = Long(source).decoder();
            let mut at = 0;
            for s in long {
                if at < engine.len() && s == engine[at] {
                    at += 1;
                } else {
                    assert!(s == 0.0, "{file} at {at}");
                    std::thread::sleep(Duration::from_micros(20));
                }
            }
            assert_eq!(at, engine.len(), "{file}");
        }
    }
}
