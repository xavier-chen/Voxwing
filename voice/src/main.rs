#[path = "../../common/components.rs"]
mod components;
use anyhow::{Context, Result, ensure};
use std::{env, path::Path};
use voxwing_voice::{Recognizer, audio::Mono};

fn main() -> Result<()> {
    let mut args = env::args_os().skip(1).collect::<Vec<_>>();
    let mut lang = env::var("VOXWING_LANG").unwrap_or_else(|_| "zh".into());
    if let Some(i) = args.iter().position(|v| v == "--lang") {
        args.remove(i);
        ensure!(i < args.len(), "--lang requires en or zh");
        lang = args
            .remove(i)
            .into_string()
            .map_err(|_| anyhow::anyhow!("Expected en or zh"))?;
    }
    ensure!(
        matches!(lang.as_str(), "zh" | "en"),
        "Expected --lang en or --lang zh"
    );
    let Some(input) = args.first() else {
        println!(
            "voxwing-voice [--lang en|zh] <file.wav | --mic | --pcm> [--stream]\nvoxwing-voice [--lang en|zh] --wake <phrase> | --wake-file <phrase> <file.wav>\nVOXWING_MODEL = directory with the selected ONNX model and tokens.txt\nVOXWING_ORT = path to ONNX Runtime library"
        );
        return Ok(());
    };
    let model = components::model(&lang);
    let library = components::library();
    let has_english = model
        .join("encoder-epoch-99-avg-1-chunk-16-left-128.int8.onnx")
        .is_file();
    ensure!(
        (lang == "en") == has_english && (has_english || model.join("model.int8.onnx").is_file()),
        "Missing or mismatched {lang} model. Check the models folder or VOXWING_MODEL."
    );

    if input == "--wake" || input == "--wake-file" {
        let word = args
            .get(1)
            .and_then(|s| s.to_str())
            .context("请提供唤醒词")?;
        ensure!(
            word.is_ascii() == (lang == "en"),
            "Wake language mismatch. Select --lang en or --lang zh."
        );
        let mut listener = voxwing_voice::wake::Listener::new(word, library, model)?;
        let (_control, inbox) = std::sync::mpsc::channel::<String>();
        let mut feed = |pcm: &[f32]| {
            for event in inbox.try_iter() {
                match event.as_str() {
                    "next" => listener.renew(false),
                    "confirm" => listener.renew(true),
                    "reset" => listener.reset(),
                    _ => {}
                }
            }
            listener.push(pcm, |s| println!("{s}"))
        };
        if input == "--wake-file" {
            let file = args.get(2).context("缺少录音")?;
            wav(file.as_ref(), &mut feed)?;
            return feed(&[0.; 16000]);
        }
        #[cfg(feature = "mic")]
        return mic::record(&mut feed, true, Some(_control));
        #[cfg(not(feature = "mic"))]
        anyhow::bail!("未启用 mic 功能");
    }
    // Start the microphone before loading the graph so that cold starts
    // do not discard the beginning of the command.
    let mut engine: Option<Recognizer> = None;
    let stream = args.iter().skip(1).any(|s| s == "--stream");
    let mut accept = |pcm: &[f32]| -> Result<()> {
        if pcm.is_empty() {
            return Ok(());
        }
        let recognizer = match &mut engine {
            Some(r) => r,
            None => engine.insert(Recognizer::open(&library, &model)?),
        };
        if let Some(t) = recognizer.push(pcm)?
            && stream
        {
            println!("partial\t{t}");
        }
        Ok(())
    };
    if input == "--mic" {
        #[cfg(feature = "mic")]
        mic::record(&mut accept, stream, None)?;
        #[cfg(not(feature = "mic"))]
        anyhow::bail!("未启用 mic 功能");
    } else if input == "--pcm" {
        use std::io::Read;
        let mut block = Vec::with_capacity(1600);
        let mut bytes = std::io::stdin().lock().bytes();
        while let Some(lo) = bytes.next() {
            let hi = bytes.next().context("截断的 PCM")??;
            block.push(i16::from_le_bytes([lo?, hi]) as f32 / 32768.);
            if block.len() == 1600 {
                accept(&block)?;
                block.clear();
            }
        }
        accept(&block)?;
    } else {
        wav(input.as_ref(), &mut accept)?;
    }
    let text = if let Some(recognizer) = engine {
        recognizer.finish()?
    } else {
        String::new()
    };
    if stream {
        println!("final\t{text}");
    } else {
        println!("{text}");
    }
    Ok(())
}

fn wav(path: &Path, mut accept: impl FnMut(&[f32]) -> Result<()>) -> Result<()> {
    let mut file = hound::WavReader::open(path)?;
    let spec = file.spec();
    let mut converter = Mono::new(spec.sample_rate, spec.channels)?;
    let channels = spec.channels as usize;
    ensure!(
        spec.bits_per_sample > 0 && spec.bits_per_sample <= 32,
        "无效位深"
    );
    let mut block = Vec::with_capacity(channels * 2048);
    let mut pcm = Vec::with_capacity(4096);
    let scale = 2f32.powi(spec.bits_per_sample as i32 - 1);
    let samples: Box<dyn Iterator<Item = hound::Result<f32>>> = match spec.sample_format {
        hound::SampleFormat::Int => {
            Box::new(file.samples::<i32>().map(|x| x.map(|v| v as f32 / scale)))
        }
        hound::SampleFormat::Float => Box::new(file.samples::<f32>()),
    };
    for value in samples {
        block.push(value?);
        if block.len() == channels * 2048 {
            converter.convert(&block, &mut pcm);
            accept(&pcm)?;
            block.clear();
            pcm.clear();
        }
    }
    converter.convert(&block, &mut pcm);
    accept(&pcm)
}

#[cfg(feature = "mic")]
mod mic {
    use super::*;
    use cpal::{
        Device, FromSample, SampleFormat, SizedSample, Stream, StreamConfig,
        traits::{DeviceTrait, HostTrait, StreamTrait},
    };
    use std::{
        sync::{
            Arc,
            atomic::{AtomicBool, Ordering},
            mpsc::{self, SyncSender},
        },
        time::{Duration, Instant},
    };
    use voxwing_voice::audio::Endpoint;
    fn start<T: SizedSample>(
        d: &Device,
        c: &StreamConfig,
        s: SyncSender<Result<Vec<f32>>>,
        overrun: Arc<AtomicBool>,
    ) -> Result<Stream>
    where
        f32: FromSample<T>,
    {
        let err = s.clone();
        Ok(d.build_input_stream(
            c,
            move |b: &[T], _| {
                let samples = b.iter().map(|x| x.to_sample::<f32>()).collect();
                if s.try_send(Ok(samples)).is_err() {
                    overrun.store(true, Ordering::Release);
                }
            },
            move |e| {
                let _ = err.try_send(Err(e.into()));
            },
            None,
        )?)
    }

    pub fn record(
        mut accept: impl FnMut(&[f32]) -> Result<()>,
        events: bool,
        control: Option<mpsc::Sender<String>>,
    ) -> Result<()> {
        let device = cpal::default_host()
            .default_input_device()
            .context("找不到麦克风")?;
        let default = device.default_input_config()?;
        // Request mono 16 kHz on ALSA when advertised, avoiding two resampling passes.
        #[cfg(target_os = "linux")]
        let default = device
            .supported_input_configs()
            .ok()
            .and_then(|mut ranges| {
                ranges.find(|r| {
                    r.channels() == 1
                        && r.sample_format() == SampleFormat::I16
                        && r.min_sample_rate().0 <= voxwing_voice::RATE
                        && r.max_sample_rate().0 >= voxwing_voice::RATE
                })
            })
            .map(|r| r.with_sample_rate(cpal::SampleRate(voxwing_voice::RATE)))
            .unwrap_or(default);
        let config = default.config();
        let mut resample = Mono::new(config.sample_rate.0, config.channels)?;
        let (tx, rx) = mpsc::sync_channel(384);
        let overrun = Arc::new(AtomicBool::new(false));
        let stream = match default.sample_format() {
            SampleFormat::I16 => start::<i16>(&device, &config, tx, overrun.clone())?,
            SampleFormat::U16 => start::<u16>(&device, &config, tx, overrun.clone())?,
            SampleFormat::F32 => start::<f32>(&device, &config, tx, overrun.clone())?,
            SampleFormat::I32 => start::<i32>(&device, &config, tx, overrun.clone())?,
            _ => anyhow::bail!("不支持的麦克风格式"),
        };
        let (stop, stopped) = mpsc::channel();
        let continuous = control.is_some();
        std::thread::spawn(move || {
            use std::io::BufRead;
            for msg in std::io::stdin().lock().lines().map_while(Result::ok) {
                if let Some(tx) = &control {
                    if tx.send(msg).is_err() {
                        return;
                    }
                } else {
                    let _ = stop.send(());
                    return;
                }
            }
            if continuous {
                let _ = stop.send(());
            }
        });
        stream.play()?;
        if events {
            println!("{}", if continuous { "armed" } else { "listening" });
        }
        let started = Instant::now();
        let mut vad = Endpoint::default();
        let mut pcm = Vec::with_capacity(4096);
        while (continuous || started.elapsed() < Duration::from_secs(20))
            && stopped.try_recv().is_err()
        {
            let data = rx
                .recv_timeout(Duration::from_secs(2))
                .context("麦克风未返回音频")??;
            ensure!(
                !overrun.load(Ordering::Acquire),
                "录音缓冲已满，请关闭其他高负载应用后重试"
            );
            resample.convert(&data, &mut pcm);
            let n = pcm.len() / 320 * 320;
            for block in pcm[..n].as_chunks::<320>().0 {
                accept(block)?;
                if !continuous && vad.feed(block) {
                    return Ok(());
                }
            }
            pcm.drain(..n);
        }
        accept(&pcm)
    }
}
