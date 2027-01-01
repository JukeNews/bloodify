use bloodify_rs::audio::{decode_file_info, AudioBackend, LiveAudioBackend, NullAudioBackend};
use bloodify_rs::model::{Library, SortColumn, SortDirection};
use bloodify_rs::player::Player;
use std::env;
use std::path::PathBuf;

fn main() {
    let args: Vec<String> = env::args().skip(1).collect();
    if args.is_empty() {
        print_usage();
        return;
    }

    match args[0].as_str() {
        "scan" => {
            let Some(dir) = args.get(1) else {
                eprintln!("usage: bloodify-rs scan <directory> [search]");
                std::process::exit(1);
            };
            let mut lib = Library::new();
            match lib.scan_dir(&PathBuf::from(dir)) {
                Ok(n) => {
                    println!("Scanned {n} audio tracks from {dir}");
                    let list = if let Some(q) = args.get(2) {
                        lib.search(q)
                    } else {
                        lib.sorted_tracks(SortColumn::Artist, SortDirection::Asc)
                    };
                    for t in list {
                        println!(
                            "  [{}] {} - {} ({}) {:02}:{:02}",
                            t.format,
                            t.artist,
                            t.title,
                            t.album,
                            t.duration_ms / 60_000,
                            (t.duration_ms / 1000) % 60
                        );
                    }
                }
                Err(e) => {
                    eprintln!("scan error: {e}");
                    std::process::exit(1);
                }
            }
        }
        "info" => {
            let Some(file) = args.get(1) else {
                eprintln!("usage: bloodify-rs info <audio-file>");
                std::process::exit(1);
            };
            match decode_file_info(&PathBuf::from(file)) {
                Ok(info) => {
                    println!(
                        "{}: {} ch, {} Hz, {} samples ({:.2}s)",
                        file,
                        info.channels,
                        info.sample_rate,
                        info.total_samples,
                        info.duration_ms as f64 / 1000.0
                    );
                }
                Err(e) => {
                    eprintln!("decode error: {e}");
                    std::process::exit(1);
                }
            }
        }
        "play" => {
            let Some(file) = args.get(1) else {
                eprintln!("usage: bloodify-rs play <audio-file> [--eq flat|bass|vocal|rock]");
                std::process::exit(1);
            };
            let eq_preset = args
                .windows(2)
                .find(|w| w[0] == "--eq")
                .map(|w| w[1].as_str());
            let path = PathBuf::from(file);
            match LiveAudioBackend::try_new() {
                Ok(backend) => {
                    let mut player = Player::new(backend);
                    if let Some(p) = eq_preset {
                        if !player.eq.set_preset(p) {
                            eprintln!("unknown EQ preset: {p}");
                        }
                    }
                    let info = decode_file_info(&path);
                    if let Err(e) = player.backend.play_file(&path, &player.eq) {
                        eprintln!("play error: {e}");
                        std::process::exit(1);
                    }
                    println!("Playing {file}... (press Ctrl+C to stop)");
                    let sleep_ms = info.map(|i| i.duration_ms.max(500)).unwrap_or(5000);
                    std::thread::sleep(std::time::Duration::from_millis(sleep_ms));
                }
                Err(e) => {
                    eprintln!("no live audio device ({e}); falling back to decode check");
                    let mut player = Player::new(NullAudioBackend::default());
                    if let Err(err) = player.backend.play_file(&path, &player.eq) {
                        eprintln!("decode error: {err}");
                        std::process::exit(1);
                    }
                    println!("Decoded OK: {:?}", player.backend.last_decoded);
                }
            }
        }
        _ => print_usage(),
    }
}

fn print_usage() {
    println!("bloodify-rs — Rust port of Bloodify core");
    println!("Commands:");
    println!("  scan <dir> [query]        Scan local audio files (.wav, .ogg, .flac, .mp3)");
    println!("  info <audio-file>         Decode and print audio stream metadata");
    println!("  play <audio-file> [--eq]  Play a local audio file with optional 10-band EQ");
}
