use crate::model::{Item, Kind, demo};
use anyhow::{Context, Result, ensure};
use iced::widget::image::Handle;
use rodio::{ChannelCount, Decoder, Player, SampleRate, Source, buffer::SamplesBuffer};
use rustfft::{FftPlanner, num_complex::Complex};
use std::{
    fs::File,
    path::PathBuf,
    process::Stdio,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, AtomicU32, Ordering},
    },
    time::{Duration, Instant},
};
use tokio::{io::AsyncReadExt, process::Command, sync::mpsc};

const RATE: u32 = 24000;
const FPS: f32 = 30.;
const BEATS: [f32; 6] = [72., 88., 65., 106., 112., 78.];
pub fn length(i: usize) -> f32 {
    60. * 96. / BEATS[i]
}

// Six short, deterministic arrangements. No sample files or network requests.
pub fn synth(i: usize) -> Synth {
    use std::f32::consts::TAU;
    let roots = [
        [0, -5, -3, -7],
        [0, 3, -2, -5],
        [0, 5, 7, 3],
        [0, -2, -5, -2],
        [0, -3, -7, -5],
        [0, -5, 2, -3],
    ];
    let patterns = [
        [0, 2, 1, 3, 2, 4, 3, 2],
        [0, 1, 3, 2, 4, 3, 1, 2],
        [4, 2, 3, 1, 2, 0, 1, 2],
        [0, 2, 0, 1, 0, 3, 1, 4],
        [0, 1, 2, 1, 3, 4, 2, 1],
        [0, 2, 3, 2, 4, 2, 1, 2],
    ];
    let beat = 60. / BEATS[i];
    let notes = [0., 3., 7., 10., 14.];
    let base = [146.83, 123.47, 164.81, 130.81, 110., 196.][i];
    let hz = |z: f32| TAU * base * 2f32.powf(z / 12.);
    let n = (length(i) * RATE as f32) as usize;
    let mut notes_out = Vec::with_capacity(192);
    for step in 0..192 {
        let start = step as f32 * beat / 2.;
        let root = roots[i][step / 8 % 4] as f32;
        let key = patterns[i][step % 8];
        let f = hz(root + notes[key] + if step % 32 >= 24 { 12. } else { 0. });
        let bass = hz(root - 12.);
        let high = hz(root + 7.);
        let hit = if step % 4 == 0 { 1. } else { 0.61 };
        let pluck = [2.5, 6., 3.8, 11., 7., 5.][i];
        notes_out.push(Note {
            start: (start * RATE as f32) as usize,
            f,
            bass,
            high,
            hit,
            pluck,
        });
    }
    let delay = (beat * 0.75 * RATE as f32) as usize;
    Synth {
        notes: notes_out,
        beat,
        percussion: matches!(i, 1 | 3 | 4),
        next: 0,
        first: 0,
        until: 0,
        len: n,
        echo: vec![0.; delay],
    }
}

struct Note {
    start: usize,
    f: f32,
    bass: f32,
    high: f32,
    hit: f32,
    pluck: f32,
}
/// Only active notes and the short echo line need to stay resident.
pub struct Synth {
    notes: Vec<Note>,
    beat: f32,
    percussion: bool,
    next: usize,
    first: usize,
    until: usize,
    len: usize,
    echo: Vec<f32>,
}
impl Iterator for Synth {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        if self.next >= self.len {
            return None;
        }
        let index = self.next;
        self.next += 1;
        while self.until < self.notes.len() && self.notes[self.until].start <= index {
            self.until += 1;
        }
        let sustain = (RATE as f32 * self.beat * 4.) as usize;
        while self.first < self.until && index - self.notes[self.first].start >= sustain {
            self.first += 1;
        }
        let mut sample = 0.;
        for step in self.first..self.until {
            let Note {
                start,
                f,
                bass,
                high,
                hit,
                pluck,
            } = self.notes[step];
            let t = (index - start) as f32 / RATE as f32;
            let env = (1. - (-100. * t).exp()) * (-t * pluck).exp();
            sample += 0.14
                * hit
                * env
                * ((f * t).sin() + 0.28 * (f * t * 2.002).sin() + 0.09 * (f * t * 3.).sin());
            if step % 8 == 0 {
                let swell = (t * std::f32::consts::PI / (self.beat * 4.)).sin();
                sample += swell
                    * (0.14 * (t * bass).sin()
                        + 0.06 * (t * high).sin()
                        + 0.055 * (t * high * 1.003).sin());
            }
            if self.percussion && step % 2 == 0 {
                sample +=
                    0.18 * (-11. * t).exp() * (t * 300. + 22. * (1. - (-28. * t).exp())).sin();
            }
        }
        let slot = index % self.echo.len();
        let value = (sample + 0.24 * self.echo[slot])
            * ((self.len - index) as f32 / (RATE * 2) as f32).min(1.);
        self.echo[slot] = value;
        Some(value)
    }
    fn size_hint(&self) -> (usize, Option<usize>) {
        let n = self.len - self.next;
        (n, Some(n))
    }
}
impl Source for Synth {
    fn current_span_len(&self) -> Option<usize> {
        None
    }
    fn channels(&self) -> ChannelCount {
        ChannelCount::MIN
    }
    fn sample_rate(&self) -> SampleRate {
        SampleRate::new(RATE).unwrap_or(SampleRate::MIN)
    }
    fn total_duration(&self) -> Option<Duration> {
        Some(Duration::from_secs_f64(self.len as f64 / RATE as f64))
    }
    fn try_seek(&mut self, time: Duration) -> Result<(), rodio::source::SeekError> {
        let target = ((time.as_secs_f64() * RATE as f64).round() as usize).min(self.len);
        // Earlier feedback is below float precision after 14 echoes. Rebuild
        // only that tail, never the entire track, when seeking backwards.
        if self.next > target || target - self.next > self.echo.len() * 14 {
            self.next = target.saturating_sub(self.echo.len() * 14);
            self.first = 0;
            self.until = 0;
            self.echo.fill(0.);
        }
        while self.next < target {
            let _ = self.next();
        }
        Ok(())
    }
}

const N: usize = 2048;
#[derive(Clone)]
struct Tap(Arc<[AtomicU32; N]>);
struct Monitor<S> {
    inner: S,
    tap: Tap,
    cursor: usize,
}
impl<S: Source> Iterator for Monitor<S> {
    type Item = f32;
    fn next(&mut self) -> Option<f32> {
        let s = self.inner.next()?;
        if self.cursor.is_multiple_of(self.channels().get() as usize) {
            self.tap.0[(self.cursor / self.channels().get() as usize) % N]
                .store(s.to_bits(), Ordering::Relaxed);
        }
        self.cursor = self.cursor.wrapping_add(1);
        Some(s)
    }
}
impl<S: Source> Source for Monitor<S> {
    fn current_span_len(&self) -> Option<usize> {
        self.inner.current_span_len()
    }
    fn channels(&self) -> ChannelCount {
        self.inner.channels()
    }
    fn sample_rate(&self) -> SampleRate {
        self.inner.sample_rate()
    }
    fn total_duration(&self) -> Option<Duration> {
        self.inner.total_duration()
    }
    fn try_seek(&mut self, d: Duration) -> Result<(), rodio::source::SeekError> {
        self.inner.try_seek(d)
    }
}
#[derive(Debug, Clone)]
pub enum Control {
    Pause(bool),
    Level(f32),
    Speed(f32),
}
#[derive(Clone, Debug, Default)]
pub struct Frame {
    pub position: f32,
    pub bars: [f32; 32],
    pub video: Option<Handle>,
}
pub struct Engine {
    pub spectrum: Arc<AtomicBool>,
    pub control: mpsc::UnboundedSender<Control>,
    pub state: Arc<Mutex<Frame>>,
    pub events: std::sync::mpsc::Receiver<Status>,
}
#[derive(Debug)]
pub enum Status {
    Ready(Box<Item>, Vec<(f32, String)>, Option<Handle>),
    End,
    Failed(String),
}
pub fn process(bin: &str) -> Command {
    let mut c = Command::new(crate::tools::locate(bin).unwrap_or_else(|| bin.into()));
    #[cfg(windows)]
    c.creation_flags(0x08000000);
    c.stdin(Stdio::null()).kill_on_drop(true);
    c
}
pub fn parse_lines(raw: &str) -> Vec<(f32, String)> {
    let mut lyrics = vec![];
    for line in raw.lines() {
        let Some((tags, text)) = line.rsplit_once(']') else {
            continue;
        };
        for tag in tags.split("][") {
            if let Some((m, s)) = tag.trim_start_matches('[').split_once(':')
                && let (Ok(m), Ok(s)) = (m.parse::<u32>(), s.parse::<f32>())
                && (0.0..60.).contains(&s)
            {
                lyrics.push((m as f32 * 60. + s, text.trim().to_owned()))
            }
        }
    }
    lyrics.sort_by(|a, b| a.0.total_cmp(&b.0));
    lyrics
}
pub fn start(path: PathBuf, from: f32, volume: f32, speed: f32, paused: bool) -> Engine {
    let (tx, rx) = mpsc::unbounded_channel();
    let (events, out) = std::sync::mpsc::channel();
    let state = Arc::new(Mutex::new(Frame {
        position: from,
        ..Default::default()
    }));
    let shared = state.clone();
    let spectrum = Arc::new(AtomicBool::new(false));
    let visible = spectrum.clone();
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(play(
                Playback {
                    path,
                    spectrum: visible,
                    from,
                    volume,
                    speed,
                    paused,
                },
                rx,
                shared,
                &events,
            ))
        };
        let _ = events.send(match run() {
            Ok(()) => Status::End,
            Err(e) => Status::Failed(format!("{e:#}")),
        });
    });
    Engine {
        spectrum,
        control: tx,
        state,
        events: out,
    }
}
struct Playback {
    spectrum: Arc<AtomicBool>,
    path: PathBuf,
    from: f32,
    volume: f32,
    speed: f32,
    paused: bool,
}
async fn play(
    config: Playback,
    mut rx: mpsc::UnboundedReceiver<Control>,
    state: Arc<Mutex<Frame>>,
    events: &std::sync::mpsc::Sender<Status>,
) -> Result<()> {
    let Playback {
        spectrum,
        path,
        from,
        volume,
        mut speed,
        mut paused,
    } = config;
    let mut item = Item::read(&path, true);
    let video = item.kind == Kind::Video;
    let mut sink = rodio::DeviceSinkBuilder::open_default_sink().ok();
    if let Some(s) = &mut sink {
        s.log_on_drop(false)
    }
    let player = sink.as_ref().map(|s| Player::connect_new(s.mixer()));
    ensure!(
        player.is_some() || video,
        "No hay salida de sonido disponible"
    );
    let tap = Tap(Arc::new(std::array::from_fn(|_| AtomicU32::new(0))));
    let mut external = video;
    let mut cover = None;
    let mut lyrics = vec![];
    if let Some(p) = &player {
        p.set_volume(volume);
        p.set_speed(speed);
        p.pause();
        if let Some(i) = demo(&path) {
            p.append(Monitor {
                inner: synth(i),
                tap: tap.clone(),
                cursor: 0,
            });
        } else if !video {
            if let Ok(decoder) = Decoder::try_from(File::open(&path)?) {
                if let Some(d) = decoder.total_duration() {
                    item.duration = d.as_secs_f32()
                }
                p.append(Monitor {
                    inner: decoder,
                    tap: tap.clone(),
                    cursor: 0,
                });
            } else {
                external = true
            }
            use lofty::file::TaggedFileExt;
            if let Ok(f) = lofty::read_from_path(&path)
                && let Some(tag) = f.primary_tag().or_else(|| f.first_tag())
                && let Some(pic) = tag.pictures().first()
                && let Ok(im) = image::load_from_memory(pic.data())
            {
                let a = im.thumbnail(640, 640).into_rgba8();
                cover = Some(Handle::from_rgba(a.width(), a.height(), a.into_raw()));
            }
            if cover.is_none() {
                let sidecar = crate::model::cover_path(&path);
                if sidecar
                    .symlink_metadata()
                    .is_ok_and(|m| m.is_file() && m.len() <= 4 * 1024 * 1024)
                {
                    cover = Some(Handle::from_path(sidecar));
                }
            }
            if let Ok(s) = std::fs::read_to_string(path.with_extension("lrc")) {
                lyrics = parse_lines(&s)
            }
        }
        if !external && from > 0. {
            p.try_seek(Duration::from_secs_f32(from))
                .map_err(|e| anyhow::anyhow!("{e}"))?
        }
    }
    if video && let Ok(p) = File::open(path.with_extension("srt")) {
        use std::io::Read;
        let mut raw = String::new();
        if p.take(2_000_000).read_to_string(&mut raw).is_ok() {
            lyrics = parse_srt(&raw)
        }
    }
    let mut frames = None;
    let mut pcm = None;
    let mut has_audio = true;
    let mut first = None;
    if external {
        let info = process("ffprobe")
            .args([
                "-v",
                "error",
                "-protocol_whitelist",
                "file,pipe",
                "-show_entries",
                "format=duration:stream=codec_type,width,height",
                "-of",
                "json",
                "-i",
            ])
            .arg(&path)
            .output()
            .await
            .context("Instala FFmpeg y ffprobe para reproducir este archivo")?;
        ensure!(
            info.status.success(),
            "No se pudo leer el archivo multimedia"
        );
        let json: serde_json::Value = serde_json::from_slice(&info.stdout)?;
        item.duration = json["format"]["duration"]
            .as_str()
            .and_then(|s| s.parse::<f32>().ok())
            .filter(|v| v.is_finite() && *v > 0.)
            .unwrap_or(0.);
        if let Some(streams) = json["streams"].as_array() {
            has_audio = streams.iter().any(|s| s["codec_type"] == "audio")
        }
        let source = || {
            let mut cmd = process("ffmpeg");
            cmd.args([
                "-v",
                "error",
                "-nostdin",
                "-protocol_whitelist",
                "file,pipe",
                "-ss",
                &from.to_string(),
                "-i",
            ])
            .arg(&path)
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
            cmd
        };
        if video {
            let mut child=source().args(["-an","-vf","fps=30,scale=960:540:force_original_aspect_ratio=decrease,pad=960:540:(ow-iw)/2:(oh-ih)/2","-pix_fmt","rgba","-f","rawvideo","pipe:1"]).spawn()?;
            let mut raw = child
                .stdout
                .take()
                .context("Salida de vídeo no disponible")?;
            let (send, mut recv) = mpsc::channel(2);
            tokio::spawn(async move {
                while let Ok(permit) = send.reserve().await {
                    let mut buf = vec![0; 960 * 540 * 4];
                    if raw.read_exact(&mut buf).await.is_err() {
                        break;
                    }
                    permit.send(Handle::from_rgba(960, 540, buf));
                }
                let _ = child.wait().await;
            });
            first = Some(
                recv.recv()
                    .await
                    .context("No se pudo decodificar el vídeo")?,
            );
            frames = Some(recv);
        }
        if has_audio && player.is_some() {
            let mut child = source()
                .args(["-vn", "-ac", "2", "-ar", "48000", "-f", "f32le", "pipe:1"])
                .spawn()?;
            let mut raw = child
                .stdout
                .take()
                .context("Salida de audio no disponible")?;
            let (send, recv) = mpsc::channel(6);
            tokio::spawn(async move {
                loop {
                    let mut buf = vec![0; 19200];
                    let mut len = 0;
                    while len < buf.len() {
                        match raw.read(&mut buf[len..]).await {
                            Ok(0) | Err(_) => break,
                            Ok(n) => len += n,
                        }
                    }
                    if len < 8 {
                        break;
                    }
                    let samples: Vec<_> = buf[..len - len % 8]
                        .as_chunks::<4>()
                        .0
                        .iter()
                        .map(|a| f32::from_le_bytes([a[0], a[1], a[2], a[3]]))
                        .collect();
                    if send.send(samples).await.is_err() {
                        break;
                    }
                }
                let _ = child.wait().await;
            });
            pcm = Some(recv);
        }
    }
    if rx.is_closed() {
        return Ok(());
    }
    let duration = item.duration;
    let _ = events.send(Status::Ready(Box::new(item), lyrics, cover));
    let mut analyzer = None;
    let mut position = from;
    let mut last = Instant::now();
    let mut next = from + 1. / FPS;

    let mut drawn = Instant::now();
    if let Some(p) = &player
        && !paused
    {
        p.play()
    }
    loop {
        let show_spectrum = !video && spectrum.load(Ordering::Relaxed);
        let delay = if external {
            12
        } else if show_spectrum {
            30
        } else {
            90
        };
        let was_paused = paused;
        tokio::select! {
           msg=rx.recv()=>match msg{
              None=>break,
              Some(Control::Level(v))=>if let Some(p)=&player{p.set_volume(v)},
              Some(Control::Speed(v))=>{speed=v;if let Some(p)=&player{p.set_speed(v)}},
              Some(Control::Pause(v))=>{paused=v;if let Some(p)=&player{if v{p.pause()}else{p.play()}}}
           },
           _=tokio::time::sleep(Duration::from_millis(delay)), if !paused || first.is_some()=>{}
        }
        if was_paused {
            last = Instant::now();
        }
        if let (Some(q), Some(p)) = (&mut pcm, &player) {
            while p.len() < 5 {
                match q.try_recv() {
                    Ok(buf) => p.append(Monitor {
                        inner: SamplesBuffer::new(
                            ChannelCount::new(2).context("Estéreo")?,
                            SampleRate::new(48000).context("Frecuencia")?,
                            buf,
                        ),
                        tap: tap.clone(),
                        cursor: 0,
                    }),
                    Err(mpsc::error::TryRecvError::Disconnected) => {
                        pcm = None;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        if !paused {
            if !external && let Some(p) = &player {
                position = p.get_pos().as_secs_f32()
            } else {
                position += last.elapsed().as_secs_f32() * speed
            }
        }
        last = Instant::now();
        if let Some(f) = &mut frames {
            while position >= next {
                match f.try_recv() {
                    Ok(h) => {
                        first = Some(h);
                        next += 1. / FPS
                    }
                    Err(mpsc::error::TryRecvError::Disconnected) => {
                        frames = None;
                        break;
                    }
                    Err(_) => break,
                }
            }
        }
        if !paused && frames.is_none() && pcm.is_none() && player.as_ref().is_none_or(Player::empty)
        {
            break;
        }
        if let Ok(mut view) = state.try_lock() {
            view.position = position;
            if first.is_some() {
                view.video = first.take()
            }
            if !paused && show_spectrum && drawn.elapsed().as_millis() >= 29 {
                drawn = Instant::now();
                let (fft, samples, scratch) = analyzer.get_or_insert_with(|| {
                    let fft = FftPlanner::<f32>::new().plan_fft_forward(N);
                    let scratch = vec![Complex::default(); fft.get_inplace_scratch_len()];
                    (fft, vec![Complex::default(); N], scratch)
                });
                for (z, v) in samples.iter_mut().zip(tap.0.iter()) {
                    *z = Complex::new(f32::from_bits(v.load(Ordering::Relaxed)), 0.)
                }
                fft.process_with_scratch(samples, scratch);
                for (i, b) in view.bars.iter_mut().enumerate() {
                    let start = 1.21f32.powi(i as i32) as usize;
                    let end = (1.21f32.powi(i as i32 + 1) as usize + 1).min(N / 2);
                    let energy = samples[start..end]
                        .iter()
                        .map(|s| s.norm())
                        .fold(0., f32::max);
                    *b = (*b * 0.81).max((energy * 0.33).ln_1p().min(4.) / 4.);
                }
            }
        }
        if duration > 0. && position > duration + 1. {
            break;
        }
    }
    Ok(())
}

pub fn parse_srt(raw: &str) -> Vec<(f32, String)> {
    fn seconds(t: &str) -> Option<f32> {
        let mut parts = t.trim().split(':');
        let h = parts.next()?.parse::<u16>().ok()?;
        let m = parts.next()?.parse::<u8>().ok()?;
        let sec = parts.next()?.replace(',', ".").parse::<f32>().ok()?;
        if m >= 60 || !(0.0..60.).contains(&sec) {
            return None;
        }
        Some(h as f32 * 3600. + m as f32 * 60. + sec)
    }
    let mut subs = Vec::new();
    for block in raw.replace('\r', "").split("\n\n") {
        let mut lines = block.lines();
        if let Some((a, b)) = lines.find_map(|l| l.split_once("-->"))
            && let (Some(start), Some(end)) = (seconds(a), seconds(b))
            && end > start
        {
            let text = lines.collect::<Vec<_>>().join("\n");
            subs.push((start, text));
            subs.push((end, String::new()))
        }
    }
    subs.sort_by(|a, b| a.0.total_cmp(&b.0));
    subs
}
