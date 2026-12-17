use aero_player::{
    jobs::{Job, Progress, run},
    tools,
};
use anyhow::{Result, ensure};

#[tokio::test]
#[ignore = "explicitly installs verified official tools for the current AERO user"]
async fn prepare_tools() -> Result<()> {
    println!("{}", tools::prepare().await?);
    Ok(())
}

// Opt-in only. Supply a public test fixture you are allowed to download.
#[tokio::test]
#[ignore = "needs yt-dlp, FFmpeg and a permitted test URL"]
async fn download_formats() -> Result<()> {
    let url = std::env::var("AERO_TEST_URL")?;
    let formats = std::env::var("AERO_TEST_FORMATS")
        .unwrap_or_else(|_| "MP4 MKV WEBM MP3 WAV FLAC M4A OGG OPUS".into());
    let dir = tempfile::tempdir()?;
    for fmt in formats.split_whitespace() {
        let path = run(
            Job::Download(url.clone(), fmt.into(), 240),
            dir.path().to_owned(),
            Progress::default(),
        )
        .await?;
        let info = aero_player::audio::process("ffprobe")
            .args([
                "-v",
                "error",
                "-show_entries",
                "stream=codec_type",
                "-of",
                "csv=p=0",
            ])
            .arg(&path)
            .output()
            .await?;
        let streams = String::from_utf8_lossy(&info.stdout);
        ensure!(
            info.status.success()
                && path.extension().unwrap() == fmt.to_lowercase().as_str()
                && streams.contains("audio")
                && (streams.contains("video") == matches!(fmt, "MP4" | "MKV" | "WEBM")),
            "{fmt}: {streams}"
        );
        println!(
            "{fmt} OK | {} bytes | {}",
            path.metadata()?.len(),
            streams.trim().replace('\n', ", ")
        );
    }
    Ok(())
}
