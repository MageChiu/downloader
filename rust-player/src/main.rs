use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;

mod bilibili_streamer;
mod http_streamer;
mod local_file_streamer;
mod streamer;
mod torrent;
mod ui;
mod youtube_streamer;

pub const GLOBAL_STYLES: &str = r#"
::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: #0a0a14; border-radius: 4px; }
::-webkit-scrollbar-thumb { background: #0f3460; border-radius: 4px; }
::-webkit-scrollbar-thumb:hover { background: #667eea; }
input:focus { outline: none !important; border-color: #667eea !important; box-shadow: 0 0 0 3px rgba(102, 126, 234, 0.2) !important; }
button:not(:disabled):hover { filter: brightness(1.15); transform: translateY(-1px); }
button:not(:disabled):active { transform: translateY(0); }
@keyframes progress-flow { 0% { background-position: 0 0; } 100% { background-position: 40px 0; } }
.progress-animated {
    background-image: linear-gradient(45deg, rgba(255,255,255,0.15) 25%, transparent 25%, transparent 50%, rgba(255,255,255,0.15) 50%, rgba(255,255,255,0.15) 75%, transparent 75%, transparent);
    background-size: 40px 40px;
    animation: progress-flow 1s linear infinite;
}
@keyframes fade-in { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: translateY(0); } }
.fade-in { animation: fade-in 0.4s ease-out; }
"#;

pub fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let exp = (bytes as f64).log(1024.0).min(UNITS.len() as f64 - 1.0) as usize;
    let value = bytes as f64 / 1024_f64.powi(exp as i32);
    format!("{:.2} {}", value, UNITS[exp])
}

fn main() {
    tracing_subscriber::fmt::init();

    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("Rust Magnet Player - 磁力播放器")
                .with_inner_size(dioxus::desktop::LogicalSize::new(1200.0, 800.0))
                .with_min_inner_size(dioxus::desktop::LogicalSize::new(900.0, 650.0)),
        )
        .with_custom_head(format!("<style>{}</style>", GLOBAL_STYLES));

    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(ui::App);
}
