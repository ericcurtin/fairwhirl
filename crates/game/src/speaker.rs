// SPDX-License-Identifier: Apache-2.0
//! Plays the sounds of the game with the engine's own player. Sea, wind, birds, people and music go on
//! all the time, so they are mixed here into one sound: six of them, each with its own way through
//! the player, took a fifth of a processor of a phone. What sounds once joins them there, because only who
//! has everything in hand can see to it that together it is not too loud: see [`Limit`].
//!
//! The engine opens a sound in the middle of the picture in which it starts. That takes a phone 10 ms or more for
//! each, and a stroke starts several: the picture of the impact was late every time. So nothing is opened there:
//! short sounds are unpacked once at the start, and longer ones by a thread of their own.

use crate::{
    audio::{self, Hush, Loop, Sound},
    away, bundle,
};
use bevy::{
    audio::{AddAudioSource, ChannelCount, Decodable, SampleRate, Source},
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
        mpsc::{Receiver, Sender, TryRecvError, channel, sync_channel},
    },
    time::Duration,
};

pub struct SpeakerPlugin;

impl Plugin for SpeakerPlugin {
    fn build(&self, app: &mut App) {
        app.add_audio_source::<Bed>()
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
    (files, sources): (Res<Files>, Res<Assets<AudioSource>>),
    unpacked: Res<Unpacked>,
    (new, hush): (Res<New>, Res<Hush>),
    mut news: MessageReader<Sound>,
) {
    let mut to = new.once.lock().unwrap_or_else(|e| e.into_inner());
    for s in news.read() {
        // Without a sound card nobody takes them.
        let Some(way) = &*to else { continue };
        if hush.0 {
            continue;
        }
        let voice = if let Some(short) = unpacked.0.get(&s.file) {
            Voice::new(short.decoder(), s)
        } else if let Some(source) = files.0.get(&s.file).and_then(|h| sources.get(h)) {
            Voice::new(coming(source.clone()), s)
        } else {
            continue;
        };
        if way.send(voice).is_err() {
            *to = None;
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
#[derive(Clone)]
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

    fn decoder(&self) -> Ready {
        Ready { sound: self.clone(), at: 0 }
    }
}

/// The sounds that are ready, and what the thread has finished since. Nothing before it has begun.
#[derive(Resource, Default)]
struct Unpacked(HashMap<String, Short>, Option<Arc<Mutex<Vec<(String, Short)>>>>);

/// Unpacks the short ones beside the game, once all files are there.
fn unpack(files: Res<Files>, sources: Res<Assets<AudioSource>>, mut to: ResMut<Unpacked>) {
    if let Some(done) = &to.1 {
        if Arc::strong_count(done) == 1 && done.lock().is_ok_and(|d| d.is_empty()) {
            return;
        }
        let new = std::mem::take(&mut *done.lock().unwrap_or_else(|e| e.into_inner()));
        to.0.extend(new);
        return;
    }
    let all: Option<Vec<_>> = files.0.iter().map(|(name, h)| Some((name.clone(), sources.get(h)?.clone()))).collect();
    let Some(mut all) = all else { return };
    all.retain(|(_, s)| shape(&s.bytes).is_some_and(|s| s.2 <= SHORT));
    let done = Arc::new(Mutex::new(vec![]));
    to.1 = Some(done.clone());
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
fn coming(source: AudioSource) -> Coming {
    let (send, parts) = sync_channel(16);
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
        new.lasting.lock().unwrap_or_else(|e| e.into_inner()).push_back((source.clone(), loud.clone()));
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

/// What is on its way to the mixer.
#[derive(Resource, Clone, Default)]
struct New {
    /// Files that go on, and how loud they are.
    lasting: Arc<Mutex<VecDeque<(AudioSource, Arc<AtomicU32>)>>>,
    /// The way for what sounds once. There is none before the card asks for sound.
    once: Arc<Mutex<Option<Sender<Voice>>>>,
}

/// All sounds, as one.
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
        let (to, once) = channel();
        *self.0.once.lock().unwrap_or_else(|e| e.into_inner()) = Some(to);
        Mixer { blocks, out: vec![], at: 0, once, voices: vec![], limit: Limit::default(), right: None }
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
    let next = new.lasting.lock().unwrap_or_else(|e| e.into_inner()).pop_front();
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

/// Left and right.
type Pair = [f32; 2];

/// A sound that sounds once.
struct Voice {
    from: Box<dyn Iterator<Item = f32> + Send>,
    mono: bool,
    loud: f32,
    /// Its own samples for each of the mixer.
    step: f32,
    /// How far between these two.
    at: f32,
    two: [Pair; 2],
}

impl Voice {
    fn new(from: impl Source<Item = f32> + Send + 'static, s: &Sound) -> Self {
        let step = s.speed * from.sample_rate().get() as f32 / RATE as f32;
        let mono = from.channels().get() == 1;
        // The first two are still to come.
        Self { from: Box::new(from), mono, loud: s.volume, step, at: 2.0, two: [[0.0; 2]; 2] }
    }

    fn next(&mut self) -> Option<Pair> {
        while self.at >= 1.0 {
            let left = self.from.next()?;
            let right = if self.mono { left } else { self.from.next()? };
            self.two = [self.two[1], [left, right]];
            self.at -= 1.0;
        }
        let [a, b] = self.two;
        let now = [0, 1].map(|i| (a[i] + (b[i] - a[i]) * self.at) * self.loud);
        self.at += self.step;
        Some(now)
    }
}

/// As loud as it may get, 2 dB below full. The wave between two samples is only told roughly, and with it all
/// stays 1 dB below.
const MOST: f32 = 0.8;
/// How many samples the limiter looks ahead, 2 ms.
const LOOK: usize = 88;
/// Samples on either side from which the wave between two samples is told.
const SIDE: usize = 4;

/// Keeps the sum of all sounds below [`MOST`]. A strike, its crowd and the music are each as loud as they
/// should be, but together they went far beyond full, and the card cut them off with a crackle. It sees a peak
/// coming, turns everything down smoothly until then, and up again within a tenth of a second. What stays
/// below goes through untouched, only later.
struct Limit {
    /// The last samples, in a ring.
    past: [Pair; LOOK + 2 * SIDE],
    /// Gains that the peaks ahead ask for, with the time of each, rising.
    need: VecDeque<(usize, f32)>,
    /// The last gains, in a ring, and their sum.
    gains: [f32; LOOK],
    sum: f64,
    now: f32,
    time: usize,
    /// The wave at 1, 2 and 3 quarters of the way between two samples.
    between: [[f32; 2 * SIDE]; 3],
}

impl Default for Limit {
    fn default() -> Self {
        use std::f32::consts::PI;
        let between = [0.25, 0.5, 0.75].map(|part: f32| {
            std::array::from_fn(|i| {
                let x = i as f32 - (SIDE as f32 - 1.0) - part;
                (PI * x).sin() / (PI * x) * (0.5 + 0.5 * (PI * x / (SIDE as f32 + 0.5)).cos())
            })
        });
        let past = [[0.0; 2]; LOOK + 2 * SIDE];
        Self { past, need: VecDeque::with_capacity(LOOK + 1), gains: [1.0; LOOK], sum: LOOK as f64, now: 1.0, time: 0, between }
    }
}

impl Limit {
    fn next(&mut self, new: Pair) -> Pair {
        let (t, all) = (self.time, self.past.len());
        self.time += 1;
        self.past[t % all] = new;
        // The peak in the middle of the last few samples.
        let last: [Pair; 2 * SIDE] = std::array::from_fn(|i| self.past[(t + all + 1 + i - 2 * SIDE) % all]);
        let mut peak = 0f32;
        for side in 0..2 {
            peak = peak.max(last[SIDE - 1][side].abs()).max(last[SIDE][side].abs());
            for w in &self.between {
                peak = peak.max(last.iter().zip(w).map(|(s, w)| s[side] * w).sum::<f32>().abs());
            }
        }
        let gain = if peak > MOST { MOST / peak } else { 1.0 };
        while self.need.back().is_some_and(|n| n.1 >= gain) {
            self.need.pop_back();
        }
        self.need.push_back((t, gain));
        while self.need[0].0 + LOOK <= t {
            self.need.pop_front();
        }
        // Up again slowly, down at once: the mean over the time ahead makes a slope of it.
        const UP: f32 = 1.0 / (0.05 * RATE as f32);
        self.now = (self.now + (1.0 - self.now) * UP).min(self.need[0].1);
        if self.now > 0.9999 && self.need[0].1 == 1.0 {
            self.now = 1.0;
        }
        self.sum += self.now as f64 - std::mem::replace(&mut self.gains[t % LOOK], self.now) as f64;
        let gain = (self.sum / LOOK as f64) as f32;
        self.past[(t + all + 1 - LOOK - SIDE) % all].map(|s| s * gain)
    }
}

struct Mixer {
    /// What goes on.
    blocks: Receiver<Vec<f32>>,
    out: Vec<f32>,
    at: usize,
    /// What sounds once comes in here and not in the blocks: those are ready a tenth of a second before they
    /// are heard, and a strike cannot wait.
    once: Receiver<Voice>,
    voices: Vec<Voice>,
    limit: Limit,
    right: Option<f32>,
}

impl Mixer {
    fn pair(&mut self) -> Pair {
        if self.at == self.out.len() {
            // Silence is better than a card that waits.
            self.out = self.blocks.try_recv().unwrap_or_else(|_| vec![0.0; BLOCK]);
            self.at = 0;
        }
        // A millisecond or so is soon enough.
        if self.at.is_multiple_of(128) {
            self.voices.extend(self.once.try_iter());
        }
        let mut sum = [self.out[self.at], self.out[self.at + 1]];
        self.at += 2;
        self.voices.retain_mut(|v| {
            let Some(now) = v.next() else { return false };
            sum = [sum[0] + now[0], sum[1] + now[1]];
            true
        });
        self.limit.next(sum)
    }
}

impl Iterator for Mixer {
    type Item = f32;

    #[inline]
    fn next(&mut self) -> Option<f32> {
        Some(self.right.take().unwrap_or_else(|| {
            let [left, right] = self.pair();
            self.right = Some(right);
            left
        }))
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
        new.lasting.lock().unwrap().push_back((AudioSource { bytes: bytes.into() }, loud.clone()));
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
            let long = coming(source);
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

    fn through(all: impl Iterator<Item = Pair>) -> Vec<Pair> {
        let mut limit = Limit::default();
        let out: Vec<_> = all.chain(std::iter::repeat_n([0.0; 2], LOOK + SIDE - 1)).map(|s| limit.next(s)).collect();
        out[LOOK + SIDE - 1..].to_vec()
    }

    #[test]
    fn only_what_is_too_loud_is_turned_down() {
        let wave = |loud: f32, from: usize| {
            (0..RATE as usize).map(move |i| {
                let burst = if (from..from + 3000).contains(&i) { loud } else { 0.3 };
                [(i as f32 * 0.13).sin() * burst, ((i % 4) as f32 * 1.570_796_4 + 0.785).sin() * burst]
            })
        };
        let quiet: Vec<_> = wave(0.3, 0).collect();
        assert!(through(wave(0.3, 0)) == quiet, "changed though it is not too loud");
        for loud in [0.9, 1.5, 3.0] {
            let out = through(wave(loud, 20000));
            // Between the samples too: the right side has its peaks there.
            assert!(out.iter().all(|s| s[0].abs() <= MOST + 1e-4 && s[1].abs() <= MOST * 0.7072 + 0.01), "{loud}");
            assert!(out[..20000 - LOOK - SIDE] == quiet[..20000 - LOOK - SIDE], "{loud}: turned down too early");
            assert!((out[35000][0] - quiet[35000][0]).abs() < 0.01, "{loud}: stays turned down");
        }
    }

    #[test]
    fn a_sound_keeps_its_pitch_and_its_samples() {
        let sound = |speed| Sound { file: String::new(), volume: 0.5, speed };
        let short = Short {
            samples: (0..1000).map(|i| i as f32).collect(),
            channels: ChannelCount::new(1).unwrap(),
            rate: SampleRate::new(RATE).unwrap(),
        };
        let all = |speed| {
            let mut v = Voice::new(short.decoder(), &sound(speed));
            std::iter::from_fn(move || v.next()).collect::<Vec<_>>()
        };
        assert!(all(1.0).iter().enumerate().all(|(i, s)| *s == [i as f32 / 2.0; 2]));
        assert!(all(1.25).iter().enumerate().all(|(i, s)| (s[0] - i as f32 * 0.625).abs() < 0.01));
        assert!((all(1.25).len() as i32 - 800).abs() < 3);
    }

    /// What a film's log tells of (`heard` and `lasts`), as the card gets it: HEARD=log WAV=out.wav, with
    /// RAW=1 without the limiter and FULL=1 with all volumes at full instead of as they were.
    #[test]
    #[ignore = "makes the sound of a film"]
    fn sound_of_a_film() {
        let (log, wav) = (std::env::var("HEARD").unwrap(), std::env::var("WAV").unwrap());
        let (raw, full) = (std::env::var("RAW").is_ok(), std::env::var("FULL").is_ok());
        let file =
            |name: &str| AudioSource { bytes: std::fs::read(std::path::Path::new(&bundle::folder()).join(name)).unwrap().into() };
        let set = crate::app::Settings::default();
        let more = |set: f32| if full { set.powf(-1.8) } else { 1.0 };
        let (mut ones, mut changes) = (vec![], vec![]);
        for line in std::fs::read_to_string(log).unwrap().lines() {
            let words: Vec<_> = line.split_whitespace().collect();
            let Some(at) = words.iter().position(|w| *w == "heard" || *w == "lasts") else { continue };
            let n = |i: usize| words[at + i].parse::<f32>().unwrap();
            let (name, when) = (words[at + 2].to_string(), (n(1) * RATE as f32) as usize);
            if words[at] == "lasts" {
                let set = if name.contains("music") { set.music } else { set.ambience };
                changes.push((when, name, n(3) * more(set)));
            } else {
                let s = Sound { file: name, volume: n(3) * more(set.effects), speed: n(4) };
                ones.push((when, Voice::new(Short::new(file(&s.file)).unwrap().decoder(), &s)));
            }
        }
        let length = ones.iter().map(|o| o.0).max().unwrap_or(0) + 7 * RATE as usize;
        let (new, mut tracks, mut louds) = (New::default(), vec![], HashMap::<String, Arc<AtomicU32>>::default());
        let (mut voices, mut limit, mut out) = (vec![], Limit::default(), Vec::<u8>::new());
        for t in (0..length).step_by(BLOCK / 2) {
            for (_, name, volume) in changes.extract_if(.., |c| c.0 <= t) {
                let loud = louds.entry(name.clone()).or_insert_with(|| {
                    let loud = Arc::new(AtomicU32::new(0));
                    new.lasting.lock().unwrap().push_back((file(&name), loud.clone()));
                    loud
                });
                loud.store(volume.to_bits(), Relaxed);
            }
            for (i, s) in mixed(&new, &mut tracks).chunks_exact(2).enumerate() {
                voices.extend(ones.extract_if(.., |o| o.0 <= t + i).map(|o| o.1));
                let mut sum = [s[0], s[1]];
                voices.retain_mut(|v: &mut Voice| v.next().map(|now| sum = [sum[0] + now[0], sum[1] + now[1]]).is_some());
                let sum = if raw { sum } else { limit.next(sum) };
                out.extend(sum.iter().flat_map(|s| s.to_le_bytes()));
            }
        }
        // Samples as the card gets them, 32 bits with a point.
        let mut head = b"RIFF".to_vec();
        head.extend((36 + out.len() as u32).to_le_bytes());
        head.extend(b"WAVEfmt \x10\0\0\0\x03\0\x02\0");
        head.extend([RATE, RATE * 8].iter().flat_map(|n| n.to_le_bytes()));
        head.extend(b"\x08\0\x20\0data");
        head.extend((out.len() as u32).to_le_bytes());
        std::fs::write(wav, [head, out].concat()).unwrap();
    }
}
