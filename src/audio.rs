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
        atomic::{AtomicU32, Ordering},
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
pub fn synth(i: usize) -> SamplesBuffer {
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
    let mut data = vec![0.; n];
    for step in 0..192 {
        let start = step as f32 * beat / 2.;
        let root = roots[i][step / 8 % 4] as f32;
        let key = patterns[i][step % 8];
        let f = hz(root + notes[key] + if step % 32 >= 24 { 12. } else { 0. });
        let bass = hz(root - 12.);
        let high = hz(root + 7.);
        let hit = if step % 4 == 0 { 1. } else { 0.61 };
        let pluck = [2.5, 6., 3.8, 11., 7., 5.][i];
        for (j, s) in data
            .iter_mut()
            .skip((start * RATE as f32) as usize)
            .take((RATE as f32 * beat * 4.) as usize)
            .enumerate()
        {
            let t = j as f32 / RATE as f32;
            let env = (1. - (-100. * t).exp()) * (-t * pluck).exp();
            *s += 0.14
                * hit
                * env
                * ((f * t).sin() + 0.28 * (f * t * 2.002).sin() + 0.09 * (f * t * 3.).sin());
            if step % 8 == 0 {
                let swell = (t * std::f32::consts::PI / (beat * 4.)).sin();
                *s += swell
                    * (0.14 * (t * bass).sin()
                        + 0.06 * (t * high).sin()
                        + 0.055 * (t * high * 1.003).sin());
            }
            if matches!(i, 1 | 3 | 4) && step % 2 == 0 {
                *s += 0.18 * (-11. * t).exp() * (t * 300. + 22. * (1. - (-28. * t).exp())).sin();
            }
        }
    }
    let delay = (beat * 0.75 * RATE as f32) as usize;
    for j in delay..n {
        data[j] = (data[j] + 0.24 * data[j - delay]) * ((n - j) as f32 / (RATE * 2) as f32).min(1.);
    }
    SamplesBuffer::new(
        ChannelCount::MIN,
        SampleRate::new(RATE).unwrap_or(SampleRate::MIN),
        data,
    )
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
    std::thread::spawn(move || {
        let run = || -> Result<()> {
            let rt = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()?;
            rt.block_on(play(
                Playback {
                    path,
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
        control: tx,
        state,
        events: out,
    }
}
struct Playback {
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
            let (send, mut recv) = mpsc::channel(3);
            tokio::spawn(async move {
                loop {
                    let mut buf = vec![0; 960 * 540 * 4];
                    if raw.read_exact(&mut buf).await.is_err()
                        || send.send(Handle::from_rgba(960, 540, buf)).await.is_err()
                    {
                        break;
                    }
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
    let fft = FftPlanner::<f32>::new().plan_fft_forward(N);
    let mut samples = vec![Complex::default(); N];
    let mut position = from;
    let mut last = Instant::now();
    let mut next = from + 1. / FPS;
    let mut tick = tokio::time::interval(Duration::from_millis(12));
    let mut drawn = Instant::now();
    if let Some(p) = &player
        && !paused
    {
        p.play()
    }
    loop {
        tokio::select! {
           msg=rx.recv()=>match msg{
              None=>break,
              Some(Control::Level(v))=>if let Some(p)=&player{p.set_volume(v)},
              Some(Control::Speed(v))=>{speed=v;if let Some(p)=&player{p.set_speed(v)}},
              Some(Control::Pause(v))=>{paused=v;if let Some(p)=&player{if v{p.pause()}else{p.play()}}}
           },
           _=tick.tick()=>{}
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
            if !paused && drawn.elapsed().as_millis() >= 30 {
                drawn = Instant::now();
                for (z, v) in samples.iter_mut().zip(tap.0.iter()) {
                    *z = Complex::new(f32::from_bits(v.load(Ordering::Relaxed)), 0.)
                }
                fft.process(&mut samples);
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
