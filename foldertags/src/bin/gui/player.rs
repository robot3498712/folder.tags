//! Plays one track. A thread of its own reads the file a few seconds ahead: a read from a network drive
//! can take a tenth of a second now and then, which would be heard otherwise.

use rodio::source::SeekError;
use rodio::{ChannelCount, Decoder, DeviceSinkBuilder, MixerDeviceSink, SampleRate, Source};
use std::io::BufReader;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, TryRecvError, channel, sync_channel};
use std::time::Duration;

const CHUNK: usize = 4096; // samples
const AHEAD: usize = 3; // seconds

type Chunks = SyncSender<Vec<f32>>;

#[derive(Clone, Copy)]
struct Info {
    channels: ChannelCount,
    rate: SampleRate,
    len: Option<Duration>,
}

impl Info {
    fn per_second(&self) -> f64 {
        self.channels.get() as f64 * self.rate.get() as f64
    }
}

/// from where to read, and where to
type Order = (Duration, Chunks);

/// Opens the file and decodes it in the background. Sends what it is, or why it can't be played.
fn read(path: PathBuf, info: impl FnOnce(Result<Info, String>) + Send + 'static) -> Sender<Order> {
    let (orders, inbox) = channel::<Order>();
    std::thread::spawn(move || {
        let mut d = match open(&path) {
            Ok(d) => d,
            Err(e) => return info(Err(e)),
        };
        info(Ok(Info { channels: d.channels(), rate: d.sample_rate(), len: d.total_duration() }));
        let mut order = inbox.recv();
        let mut started = false;
        while let Ok((from, out)) = order {
            if (started || !from.is_zero()) && d.try_seek(from).is_err() {
                // some files can't be rewound: start again and skip
                match open(&path) {
                    Ok(n) => d = n,
                    Err(_) => return,
                }
                let channels = d.channels().get() as usize;
                let skip = (from.as_secs_f64() * d.sample_rate().get() as f64) as usize * channels;
                d.by_ref().take(skip).for_each(drop);
            }
            started = true;
            loop {
                let chunk: Vec<f32> = d.by_ref().take(CHUNK).collect();
                // waits while enough is ready; fails when nobody listens any more
                if chunk.is_empty() || out.send(chunk).is_err() {
                    break;
                }
            }
            drop(out);
            order = inbox.recv();
        }
    });
    orders
}

fn open(path: &Path) -> Result<Decoder<BufReader<std::fs::File>>, String> {
    let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
    let len = file.metadata().map_err(|e| e.to_string())?.len();
    Decoder::builder()
        .with_data(BufReader::with_capacity(256 * 1024, file))
        .with_byte_len(len)
        .with_seekable(true)
        .build()
        .map_err(|_| "this format can't be played".into())
}

#[derive(Default)]
struct Progress {
    samples: AtomicU64,
    done: AtomicBool,
}

/// What the sound card gets. Never waits: silence until the next chunk is there.
struct Ahead {
    info: Info,
    chunks: Receiver<Vec<f32>>,
    now: std::vec::IntoIter<f32>,
    silence: usize,
    progress: Arc<Progress>,
}

impl Iterator for Ahead {
    type Item = f32;

    fn next(&mut self) -> Option<f32> {
        loop {
            if self.silence > 0 {
                self.silence -= 1;
                return Some(0.0);
            }
            if let Some(s) = self.now.next() {
                self.progress.samples.fetch_add(1, Ordering::Relaxed);
                return Some(s);
            }
            match self.chunks.try_recv() {
                Ok(c) => self.now = c.into_iter(),
                Err(TryRecvError::Empty) => self.silence = 64 * self.info.channels.get() as usize,
                Err(TryRecvError::Disconnected) => {
                    self.progress.done.store(true, Ordering::Relaxed);
                    return None;
                }
            }
        }
    }
}

impl Source for Ahead {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        self.info.channels
    }
    fn sample_rate(&self) -> SampleRate {
        self.info.rate
    }
    fn total_duration(&self) -> Option<Duration> {
        None
    }
    fn try_seek(&mut self, _: Duration) -> Result<(), SeekError> {
        Ok(()) // done by a new order instead
    }
}

fn order(orders: &Sender<Order>, info: Info, from: Duration) -> Ahead {
    let (tx, chunks) = sync_channel((info.per_second() as usize * AHEAD / CHUNK).max(2));
    _ = orders.send((from, tx));
    Ahead { info, chunks, now: Vec::new().into_iter(), silence: 0, progress: Default::default() }
}

struct Track {
    path: PathBuf,
    orders: Sender<Order>,
    opened: Receiver<Result<Info, String>>,
    info: Option<Info>,
    from: Duration,
    progress: Arc<Progress>,
    paused: bool,
    // the order matters: the track goes before the device
    sound: Option<rodio::Player>,
    device: Option<MixerDeviceSink>,
}

#[derive(Default)]
pub struct Player(Option<Track>);

impl Player {
    pub fn play(&mut self, path: PathBuf, wake: impl Fn() + Send + 'static) {
        let (tx, opened) = channel();
        let orders = read(path.clone(), move |i| {
            _ = tx.send(i);
            wake();
        });
        self.0 = Some(Track { path, orders, opened, info: None, from: Duration::ZERO, progress: Default::default(), paused: false, sound: None, device: None });
    }

    pub fn stop(&mut self) {
        self.0 = None;
    }

    pub fn path(&self) -> Option<&Path> {
        self.0.as_ref().map(|t| t.path.as_path())
    }

    pub fn paused(&self) -> bool {
        self.0.as_ref().is_some_and(|t| t.paused)
    }

    pub fn toggle(&mut self) {
        if let Some(t) = &mut self.0 {
            t.paused = !t.paused;
            if let Some(s) = &t.sound {
                if t.paused { s.pause() } else { s.play() }
            }
        }
    }

    pub fn len(&self) -> Option<Duration> {
        self.0.as_ref()?.info?.len
    }

    pub fn pos(&self) -> Duration {
        let Some(t) = &self.0 else { return Duration::ZERO };
        let Some(i) = t.info else { return t.from };
        t.from + Duration::from_secs_f64(t.progress.samples.load(Ordering::Relaxed) as f64 / i.per_second())
    }

    pub fn seek(&mut self, to: Duration) {
        if let Some(t) = &mut self.0 {
            t.from = to;
            t.start();
        }
    }

    /// Call once per frame. Starts the track when it is open, closes it at the end; returns an error to show.
    pub fn update(&mut self) -> Option<String> {
        let t = self.0.as_mut()?;
        if t.info.is_none() {
            let r = match t.opened.try_recv() {
                Err(_) => return None,
                Ok(Err(e)) => Err(e),
                Ok(Ok(i)) => DeviceSinkBuilder::open_default_sink().map(|d| (i, d)).map_err(|_| "no sound device".to_string()),
            };
            match r {
                Ok((i, mut d)) => {
                    d.log_on_drop(false);
                    t.info = Some(i);
                    t.device = Some(d);
                    t.start();
                }
                Err(e) => {
                    let name = t.path.file_name().unwrap_or_default().to_string_lossy().into_owned();
                    self.0 = None;
                    return Some(format!("{name}: {e}"));
                }
            }
        } else if t.progress.done.load(Ordering::Relaxed) {
            self.0 = None; // also closes the file
        }
        None
    }
}

impl Track {
    /// from the position in `from`
    fn start(&mut self) {
        let (Some(i), Some(d)) = (self.info, &self.device) else { return };
        self.sound = None; // ends the old order
        let source = order(&self.orders, i, self.from);
        self.progress = source.progress.clone();
        let p = rodio::Player::connect_new(d.mixer());
        if self.paused {
            p.pause();
        }
        p.append(source);
        self.sound = Some(p);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// 10 s, stereo, 8000 Hz; the value tells the second: 0.00, 0.01, ... 0.09
    fn wav(name: &str) -> PathBuf {
        let data: Vec<u8> = (0..80_000u32).flat_map(|i| { let v = ((i / 8000) as i16 * 328).to_le_bytes(); [v[0], v[1], v[0], v[1]] }).collect();
        let mut f = b"RIFF".to_vec();
        f.extend((36 + data.len() as u32).to_le_bytes());
        f.extend(b"WAVEfmt \x10\0\0\0\x01\0\x02\0");
        f.extend(8000u32.to_le_bytes());
        f.extend(32000u32.to_le_bytes());
        f.extend(b"\x04\0\x10\0data");
        f.extend((data.len() as u32).to_le_bytes());
        f.extend(data);
        let p = std::env::temp_dir().join(format!("foldertags-test-{}-{name}.wav", std::process::id()));
        std::fs::write(&p, f).unwrap();
        p
    }
    fn second(s: f32) -> u32 {
        (s * 100.0).round() as u32
    }
    /// next real sample, waiting for the reader like the sound card would
    fn next(a: &mut Ahead) -> Option<f32> {
        let before = a.progress.samples.load(Ordering::Relaxed);
        loop {
            let s = a.next()?;
            if a.progress.samples.load(Ordering::Relaxed) > before {
                return Some(s);
            }
            std::thread::yield_now();
        }
    }

    #[test]
    fn plays_seeks_and_ends() {
        let p = wav("play");
        let (tx, rx) = channel();
        let orders = read(p.clone(), move |i| _ = tx.send(i));
        let info = rx.recv().unwrap().unwrap();
        assert_eq!(info.len.unwrap().as_secs(), 10);
        let mut a = order(&orders, info, Duration::ZERO);
        assert_eq!(second(next(&mut a).unwrap()), 0);
        for to in [7, 2, 9, 0] {
            drop(a); // seeking while the reader waits with a full queue
            a = order(&orders, info, Duration::from_millis(to * 1000 + 500));
            assert_eq!(second(next(&mut a).unwrap()), to as u32);
        }
        let mut n = 1;
        while next(&mut a).is_some() {
            n += 1;
        }
        assert!((n as i32 - 152_000).abs() < 200, "9.5 s left, got {n} samples");
        assert!(a.progress.done.load(Ordering::Relaxed));
        // after the end it can still go back
        a = order(&orders, info, Duration::from_millis(3500));
        assert_eq!(second(next(&mut a).unwrap()), 3);
        drop((a, orders));
        std::fs::remove_file(p).unwrap();
    }

    #[test]
    fn says_what_cannot_be_played() {
        let p = std::env::temp_dir().join(format!("foldertags-test-{}-no.mpc", std::process::id()));
        std::fs::write(&p, b"MPCKnothing").unwrap();
        let (tx, rx) = channel();
        let _orders = read(p.clone(), move |i| _ = tx.send(i));
        assert!(rx.recv().unwrap().is_err());
        std::fs::remove_file(p).unwrap();
    }

    /// Needs a sound device, but nothing is heard. `cargo test -- --ignored`, FILE= to test another file
    #[test]
    #[ignore]
    fn real_device() {
        let p = std::env::var("FILE").map(PathBuf::from).unwrap_or_else(|_| {
            let p = wav("device");
            let quiet: Vec<u8> = std::fs::read(&p).unwrap().into_iter().enumerate().map(|(i, b)| if i < 44 { b } else { 0 }).collect();
            std::fs::write(&p, quiet).unwrap();
            p
        });
        let mut pl = Player::default();
        let start = std::time::Instant::now();
        pl.play(p, || {});
        let wait = |pl: &mut Player, ms| for _ in 0..ms / 10 {
            std::thread::sleep(Duration::from_millis(10));
            assert_eq!(pl.update(), None);
        };
        wait(&mut pl, 1500);
        let a = pl.pos().as_secs_f64();
        assert!(a > 0.5 && a <= start.elapsed().as_secs_f64() + 0.1, "{a}");
        pl.toggle();
        wait(&mut pl, 200);
        let b = pl.pos();
        wait(&mut pl, 400);
        assert!((pl.pos() - b).as_millis() < 50, "paused");
        let len = pl.len().unwrap();
        pl.seek(len - Duration::from_secs(3)); // while paused: stays paused
        wait(&mut pl, 400);
        assert_eq!(len - pl.pos(), Duration::from_secs(3));
        pl.toggle();
        wait(&mut pl, 1500);
        assert!(len - pl.pos() < Duration::from_millis(2200), "{:?}", len - pl.pos());
        wait(&mut pl, 2500);
        assert!(pl.path().is_none(), "closed at the end");
    }
}
