use dioxus::desktop::{Config, WindowBuilder};
use dioxus::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::time::{interval, Duration};

mod http_streamer;
mod streamer;
mod torrent;
use http_streamer::HttpStreamer;
use streamer::StreamerManager;
use torrent::TorrentStreamer;

const GLOBAL_STYLES: &str = r#"
::-webkit-scrollbar { width: 8px; height: 8px; }
::-webkit-scrollbar-track { background: #0a0a14; border-radius: 4px; }
::-webkit-scrollbar-thumb { background: #0f3460; border-radius: 4px; }
::-webkit-scrollbar-thumb:hover { background: #667eea; }
input:focus { outline: none !important; border-color: #667eea !important; box-shadow: 0 0 0 3px rgba(102, 126, 234, 0.2) !important; }
button:not(:disabled):hover { filter: brightness(1.15); transform: translateY(-1px); }
button:not(:disabled):active { transform: translateY(0); }
@keyframes gradient-shift { 0% { background-position: 0% 50%; } 50% { background-position: 100% 50%; } 100% { background-position: 0% 50%; } }
@keyframes pulse { 0%, 100% { opacity: 1; } 50% { opacity: 0.6; } }
.animate-pulse { animation: pulse 1.5s ease-in-out infinite; }
@keyframes progress-flow { 0% { background-position: 0 0; } 100% { background-position: 40px 0; } }
.progress-animated {
    background-image: linear-gradient(45deg, rgba(255,255,255,0.15) 25%, transparent 25%, transparent 50%, rgba(255,255,255,0.15) 50%, rgba(255,255,255,0.15) 75%, transparent 75%, transparent);
    background-size: 40px 40px;
    animation: progress-flow 1s linear infinite;
}
@keyframes fade-in { from { opacity: 0; transform: translateY(10px); } to { opacity: 1; transform: translateY(0); } }
.fade-in { animation: fade-in 0.4s ease-out; }
"#;

fn format_bytes(bytes: u64) -> String {
    const UNITS: &[&str] = &["B", "KB", "MB", "GB", "TB"];
    if bytes == 0 {
        return "0 B".to_string();
    }
    let exp = (bytes as f64).log(1024.0).min(UNITS.len() as f64 - 1.0) as usize;
    let value = bytes as f64 / 1024_f64.powi(exp as i32);
    format!("{:.2} {}", value, UNITS[exp])
}

#[derive(Clone, Copy, PartialEq)]
struct AppState {
    magnet_link: Signal<String>,
    download_path: Signal<String>,
    is_downloading: Signal<bool>,
    download_progress: Signal<f32>,
    status_message: Signal<String>,
    is_video_ready: Signal<bool>,
    video_src: Signal<String>,
    download_speed: Signal<f32>,
    downloaded_size: Signal<String>,
    total_size: Signal<String>,
    torrent_id: Signal<Option<usize>>,
    peers_count: Signal<usize>,
}

fn main() {
    // 初始化 tracing
    tracing_subscriber::fmt::init();

    let config = Config::new()
        .with_window(
            WindowBuilder::new()
                .with_title("Rust Magnet Player - 磁力播放器")
                .with_inner_size(dioxus::desktop::LogicalSize::new(1200.0, 800.0))
                .with_min_inner_size(dioxus::desktop::LogicalSize::new(900.0, 650.0)),
        )
        .with_custom_head(format!("<style>{}</style>", GLOBAL_STYLES));

    dioxus::LaunchBuilder::desktop().with_cfg(config).launch(App);
}

#[component]
fn App() -> Element {
    let mut streamer = use_signal(|| Option::<Arc<StreamerManager>>::None);
    let mut streamer_initialized = use_signal(|| false);

    // 初始化状态
    let state = AppState {
        magnet_link: use_signal(|| String::new()),
        download_path: use_signal(|| {
            dirs::download_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| String::from("./downloads"))
        }),
        is_downloading: use_signal(|| false),
        download_progress: use_signal(|| 0.0),
        status_message: use_signal(|| String::from("请输入磁力链接开始下载")),
        is_video_ready: use_signal(|| false),
        video_src: use_signal(|| String::new()),
        download_speed: use_signal(|| 0.0),
        downloaded_size: use_signal(|| String::from("0 B")),
        total_size: use_signal(|| String::from("0 B")),
        torrent_id: use_signal(|| None),
        peers_count: use_signal(|| 0),
    };

    // 初始化 StreamerManager 和 TorrentStreamer
    use_effect(move || {
        if *streamer_initialized.read() {
            return;
        }

        let download_path = state.download_path.read().clone();
        spawn(async move {
            let mut manager = StreamerManager::new();

            match TorrentStreamer::new(PathBuf::from(&download_path)).await {
                Ok(ts) => {
                    manager.register_backend(ts);
                    tracing::info!("TorrentStreamer registered");
                }
                Err(e) => {
                    tracing::error!("TorrentStreamer 初始化失败: {}", e);
                }
            }

            match HttpStreamer::new(PathBuf::from(&download_path)).await {
                Ok(hs) => {
                    manager.register_backend(hs);
                    tracing::info!("HttpStreamer registered");
                }
                Err(e) => {
                    tracing::error!("HttpStreamer 初始化失败: {}", e);
                }
            }

            streamer.set(Some(Arc::new(manager)));
            streamer_initialized.set(true);
            tracing::info!("StreamerManager 初始化完成");
        });
    });

    rsx! {
        div {
            style: r#"
                display: flex;
                flex-direction: column;
                height: 100vh;
                font-family: 'Segoe UI', -apple-system, BlinkMacSystemFont, 'Microsoft YaHei', sans-serif;
                background: linear-gradient(135deg, #0d0d1a 0%, #1a1a2e 50%, #16213e 100%);
                color: #e8e8e8;
                overflow: hidden;
            "#,

            style { "{GLOBAL_STYLES}" }

            Header {}

            div {
                style: r#"
                    flex: 1;
                    display: flex;
                    flex-direction: column;
                    padding: 24px;
                    gap: 20px;
                    overflow-y: auto;
                    overflow-x: hidden;
                "#,

                ControlPanel { state, streamer }
                StatusBar { state }
                VideoPlayer { state }
            }

            Footer {}
        }
    }
}

#[component]
fn Header() -> Element {
    rsx! {
        div {
            style: r#"
                background: linear-gradient(135deg, #667eea 0%, #764ba2 50%, #f093fb 100%);
                background-size: 200% 200%;
                animation: gradient-shift 8s ease infinite;
                padding: 24px 32px;
                text-align: center;
                box-shadow: 0 4px 20px rgba(102, 126, 234, 0.3);
                position: relative;
                overflow: hidden;
            "#,

            div {
                style: r#"
                    position: absolute;
                    top: -50%;
                    left: -50%;
                    width: 200%;
                    height: 200%;
                    background: radial-gradient(circle, rgba(255,255,255,0.1) 0%, transparent 60%);
                    pointer-events: none;
                "#,
            }

            h1 {
                style: r#"
                    margin: 0;
                    font-size: 32px;
                    font-weight: 700;
                    color: white;
                    text-shadow: 0 2px 4px rgba(0,0,0,0.2);
                    letter-spacing: -0.5px;
                    position: relative;
                    z-index: 1;
                "#,
                "🧲 Rust Magnet Player"
            }
            p {
                style: r#"
                    margin: 10px 0 0 0;
                    opacity: 0.95;
                    font-size: 15px;
                    color: rgba(255,255,255,0.9);
                    font-weight: 400;
                    position: relative;
                    z-index: 1;
                "#,
                "基于 librqbit 的高性能磁力链接播放器"
            }
        }
    }
}

#[component]
fn ControlPanel(state: AppState, streamer: Signal<Option<Arc<StreamerManager>>>) -> Element {
    let mut magnet_link = state.magnet_link;
    let mut download_path = state.download_path;
    let mut is_downloading = state.is_downloading;
    let mut status_message = state.status_message;
    let mut download_progress = state.download_progress;
    let mut download_speed = state.download_speed;
    let mut downloaded_size = state.downloaded_size;
    let mut total_size = state.total_size;
    let mut torrent_id = state.torrent_id;
    let mut peers_count = state.peers_count;
    let mut is_video_ready = state.is_video_ready;
    let mut video_src = state.video_src;

    let choose_directory = move |_| {
        spawn(async move {
            if let Some(path) = rfd::AsyncFileDialog::new()
                .set_title("选择下载目录")
                .pick_folder()
                .await
            {
                download_path.set(path.path().to_string_lossy().to_string());
            }
        });
    };

    let start_download = {
        let streamer = streamer.clone();
        move |_| {
            let link = magnet_link.read().trim().to_string();
            if link.is_empty() {
                status_message.set("❌ 请输入有效的链接".to_string());
                return;
            }

            let Some(streamer) = streamer.read().clone() else {
                status_message.set("❌ 流媒体服务未初始化，请稍后重试".to_string());
                return;
            };

            is_downloading.set(true);
            status_message.set("🚀 正在初始化下载...".to_string());
            download_progress.set(0.0);
            download_speed.set(0.0);

            spawn(async move {
                match streamer.add_task(&link).await {
                    Ok(id) => {
                        torrent_id.set(Some(id));
                        status_message.set("⬇️ 开始处理...".to_string());
                        tracing::info!("任务添加成功, Global ID: {}", id);

                        spawn(async move {
                            let mut ticker = interval(Duration::from_secs(1));
                            loop {
                                ticker.tick().await;

                                if !*is_downloading.read() {
                                    break;
                                }

                                if let Some(id) = *torrent_id.read() {
                                    let stats = streamer.get_stats(id).await;

                                    download_progress.set(stats.progress_percent);
                                    download_speed.set((stats.download_speed / 1024.0 / 1024.0) as f32);
                                    downloaded_size.set(format_bytes(stats.downloaded_bytes));
                                    total_size.set(format_bytes(stats.total_bytes));
                                    peers_count.set(stats.peers_count);

                                     if stats.is_finished {
                                         status_message.set("✅ 处理完成".to_string());
                                         is_downloading.set(false);
                                         tracing::info!("任务状态已变更为 finished (Global ID: {})", id);

                                         if let Ok(video_file) = streamer.get_main_video_file(id).await {
                                             if let Ok(stream_url) = streamer.get_stream_url(id, video_file.index).await {
                                                 is_video_ready.set(true);
                                                 video_src.set(stream_url);
                                                 status_message.set(format!("🎬 准备播放: {}", video_file.name));
                                             } else {
                                                 tracing::error!("无法获取播放流 URL");
                                             }
                                         } else {
                                             tracing::warn!("未能找到主视频文件");
                                         }
                                         break;
                                    } else if stats.error.is_some() {
                                        status_message.set(format!("❌ 错误: {}", stats.error.as_ref().unwrap()));
                                        is_downloading.set(false);
                                        tracing::error!("轮询获取到任务错误: {:?}", stats.error);
                                        break;
                                    } else {
                                        let msg = format!("⬇️ 正在处理... {} peers", stats.peers_count);
                                        status_message.set(msg);
                                    }
                                }
                            }
                        });
                    }
                    Err(e) => {
                        status_message.set(format!("❌ 任务添加失败: {}", e));
                        is_downloading.set(false);
                        tracing::error!("添加任务失败: {}", e);
                    }
                }
            });
        }
    };

    let stop_download = move |_| {
        is_downloading.set(false);
        status_message.set("⏹️ 下载已停止".to_string());
        download_speed.set(0.0);
    };

    rsx! {
        div {
            class: "fade-in",
            style: r#"
                background: rgba(22, 33, 62, 0.8);
                backdrop-filter: blur(10px);
                border-radius: 16px;
                padding: 28px;
                box-shadow: 0 8px 32px rgba(0,0,0,0.3);
                border: 1px solid rgba(255,255,255,0.05);
            "#,

            div {
                style: r#"
                    display: flex;
                    align-items: center;
                    gap: 10px;
                    margin-bottom: 24px;
                    padding-bottom: 16px;
                    border-bottom: 1px solid rgba(255,255,255,0.1);
                "#,
                span { style: "font-size: 22px;", "⚙️" }
                h2 {
                    style: "margin: 0; font-size: 18px; font-weight: 600; color: #fff;",
                    "下载设置"
                }
            }

            div {
                style: "margin-bottom: 24px;",

                label {
                    style: r#"
                        display: block;
                        margin-bottom: 10px;
                        font-weight: 500;
                        color: #a0aec0;
                        font-size: 14px;
                        display: flex;
                        align-items: center;
                        gap: 6px;
                    "#,
                    span { "🔗" }
                    "下载链接"
                }
                input {
                    r#type: "text",
                    placeholder: "支持 magnet:? / http:// 等链接",
                    value: "{magnet_link}",
                    disabled: *is_downloading.read(),
                    oninput: move |e| magnet_link.set(e.value().clone()),
                    style: r#"
                        width: 100%;
                        padding: 14px 18px;
                        border: 2px solid #0f3460;
                        border-radius: 10px;
                        background: rgba(10, 10, 20, 0.8);
                        color: #fff;
                        font-size: 14px;
                        box-sizing: border-box;
                        transition: all 0.25s ease;
                        font-family: 'Consolas', 'Monaco', monospace;
                    "#,
                }
                p {
                    style: "margin: 8px 0 0 0; font-size: 12px; color: #718096;",
                    "支持磁力链接 magnet:? 以及未来支持的其它协议..."
                }
            }

            div {
                style: "margin-bottom: 24px;",

                label {
                    style: r#"
                        display: block;
                        margin-bottom: 10px;
                        font-weight: 500;
                        color: #a0aec0;
                        font-size: 14px;
                        display: flex;
                        align-items: center;
                        gap: 6px;
                    "#,
                    span { "📂" }
                    "保存位置"
                }
                div {
                    style: "display: flex; gap: 12px;",
                    input {
                        r#type: "text",
                        readonly: true,
                        value: "{download_path}",
                        style: r#"
                            flex: 1;
                            padding: 14px 18px;
                            border: 2px solid #0f3460;
                            border-radius: 10px;
                            background: rgba(10, 10, 20, 0.6);
                            color: #a0aec0;
                            font-size: 14px;
                            box-sizing: border-box;
                            cursor: default;
                        "#,
                    }
                    button {
                        onclick: choose_directory,
                        disabled: *is_downloading.read(),
                        style: r#"
                            padding: 14px 24px;
                            background: linear-gradient(135deg, #0f3460 0%, #1a4a7a 100%);
                            color: white;
                            border: none;
                            border-radius: 10px;
                            cursor: pointer;
                            font-size: 14px;
                            font-weight: 500;
                            transition: all 0.2s ease;
                            display: flex;
                            align-items: center;
                            gap: 6px;
                            white-space: nowrap;
                        "#,
                        style: if *is_downloading.read() { "opacity: 0.5; cursor: not-allowed;" } else { "" },
                        "📁 浏览..."
                    }
                }
            }

            div {
                style: "display: flex; gap: 12px;",

                if *is_downloading.read() {
                    button {
                        onclick: stop_download,
                        style: r#"
                            flex: 1;
                            padding: 16px 28px;
                            background: linear-gradient(135deg, #e53e3e 0%, #c53030 100%);
                            color: white;
                            border: none;
                            border-radius: 12px;
                            cursor: pointer;
                            font-size: 16px;
                            font-weight: 600;
                            transition: all 0.2s ease;
                            display: flex;
                            align-items: center;
                            justify-content: center;
                            gap: 10px;
                            box-shadow: 0 4px 15px rgba(229, 62, 62, 0.3);
                        "#,
                        span { class: "animate-pulse", "⏹️" }
                        "停止下载"
                    }
                } else {
                    button {
                        onclick: start_download,
                        style: r#"
                            flex: 1;
                            padding: 16px 28px;
                            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
                            color: white;
                            border: none;
                            border-radius: 12px;
                            cursor: pointer;
                            font-size: 16px;
                            font-weight: 600;
                            transition: all 0.2s ease;
                            display: flex;
                            align-items: center;
                            justify-content: center;
                            gap: 10px;
                            box-shadow: 0 4px 20px rgba(102, 126, 234, 0.4);
                        "#,
                        "▶️ 开始下载并播放"
                    }
                }
            }
        }
    }
}

#[component]
fn StatusBar(state: AppState) -> Element {
    let status_message = state.status_message;
    let download_progress = state.download_progress;
    let is_downloading = state.is_downloading;
    let download_speed = state.download_speed;
    let downloaded_size = state.downloaded_size;
    let total_size = state.total_size;
    let peers_count = state.peers_count;

    let show_progress = *is_downloading.read() || *download_progress.read() > 0.0;

    rsx! {
        div {
            class: "fade-in",
            style: r#"
                background: rgba(22, 33, 62, 0.8);
                backdrop-filter: blur(10px);
                border-radius: 16px;
                padding: 20px 24px;
                box-shadow: 0 4px 20px rgba(0,0,0,0.2);
                border: 1px solid rgba(255,255,255,0.05);
            "#,

            div {
                style: "display: flex; justify-content: space-between; align-items: center; margin-bottom: 12px;",

                div {
                    style: "display: flex; align-items: center; gap: 8px;",
                    span { style: "font-size: 18px;", "📊" }
                    span { style: "color: #a0aec0; font-size: 14px; font-weight: 500;", "下载状态" }
                }

                div {
                    style: "display: flex; align-items: center; gap: 16px;",

                    if *is_downloading.read() && *peers_count.read() > 0 {
                        span {
                            style: "color: #a0aec0; font-size: 13px;",
                            "👥 {peers_count} peers"
                        }
                    }

                    if *is_downloading.read() && *download_speed.read() > 0.0 {
                        span {
                            style: "color: #48bb78; font-size: 13px; font-weight: 600; display: flex; align-items: center; gap: 4px;",
                            "⚡ {download_speed:.1} MB/s"
                        }
                    }

                    span {
                        style: "color: #667eea; font-size: 14px; font-weight: 500; display: flex; align-items: center; gap: 6px;",
                        "{status_message}"
                    }
                }
            }

            if show_progress {
                div {
                    style: "margin-top: 12px;",

                    div {
                        style: r#"
                            width: 100%;
                            height: 8px;
                            background: rgba(15, 52, 96, 0.5);
                            border-radius: 4px;
                            overflow: hidden;
                            position: relative;
                        "#,

                        div {
                            class: if *is_downloading.read() { "progress-animated" } else { "" },
                            style: r#"
                                height: 100%;
                                background: linear-gradient(90deg, #667eea 0%, #764ba2 50%, #f093fb 100%);
                                border-radius: 4px;
                                transition: width 0.4s cubic-bezier(0.4, 0, 0.2, 1);
                                box-shadow: 0 0 10px rgba(102, 126, 234, 0.5);
                            "#,
                            style: "width: {download_progress}%",
                        }
                    }

                    div {
                        style: "display: flex; justify-content: space-between; align-items: center; margin-top: 10px;",

                        span { style: "font-size: 12px; color: #718096;", "{downloaded_size} / {total_size}" }
                        span { style: "font-size: 14px; color: #667eea; font-weight: 600; font-family: 'Consolas', monospace;", "{download_progress:.1}%" }
                    }
                }
            }
        }
    }
}

#[component]
fn VideoPlayer(state: AppState) -> Element {
    let is_video_ready = state.is_video_ready;
    let video_src = state.video_src;

    rsx! {
        div {
            class: "fade-in",
            style: r#"
                flex: 1;
                min-height: 380px;
                background: rgba(10, 10, 20, 0.9);
                border-radius: 16px;
                display: flex;
                align-items: center;
                justify-content: center;
                position: relative;
                overflow: hidden;
                box-shadow: 0 8px 32px rgba(0,0,0,0.4);
                border: 1px solid rgba(255,255,255,0.05);
            "#,

            div {
                style: r#"
                    position: absolute;
                    top: 0;
                    left: 0;
                    right: 0;
                    bottom: 0;
                    background-image:
                        linear-gradient(rgba(102, 126, 234, 0.03) 1px, transparent 1px),
                        linear-gradient(90deg, rgba(102, 126, 234, 0.03) 1px, transparent 1px);
                    background-size: 40px 40px;
                    pointer-events: none;
                "#,
            }

            if *is_video_ready.read() {
                video {
                    style: r#"
                        width: 100%;
                        height: 100%;
                        max-height: 500px;
                        object-fit: contain;
                        border-radius: 12px;
                    "#,
                    controls: true,
                    autoplay: true,
                    src: "{video_src}",
                }
            } else {
                div {
                    style: r#"
                        text-align: center;
                        padding: 40px;
                        position: relative;
                        z-index: 1;
                    "#,

                    div {
                        style: r#"
                            font-size: 72px;
                            margin-bottom: 24px;
                            opacity: 0.8;
                            filter: drop-shadow(0 4px 20px rgba(102, 126, 234, 0.3));
                        "#,
                        "🎬"
                    }

                    h3 {
                        style: "margin: 0 0 12px 0; font-size: 22px; font-weight: 600; color: #fff;",
                        "准备播放"
                    }

                    p {
                        style: "margin: 0 0 8px 0; font-size: 15px; color: #a0aec0; line-height: 1.6;",
                        "视频将在此处播放"
                    }

                    p {
                        style: "margin: 0; font-size: 13px; color: #718096;",
                        "输入链接后，点击开始下载并播放"
                    }

                    div {
                        style: r#"
                            margin-top: 28px;
                            padding: 12px 20px;
                            background: rgba(102, 126, 234, 0.1);
                            border-radius: 8px;
                            border: 1px solid rgba(102, 126, 234, 0.2);
                            display: inline-flex;
                            align-items: center;
                            gap: 8px;
                        "#,
                        span { style: "font-size: 16px;", "💡" }
                        span { style: "font-size: 13px; color: #667eea;", "支持边下边播，无需等待完整下载" }
                    }
                }
            }
        }
    }
}

#[component]
fn Footer() -> Element {
    rsx! {
        div {
            style: r#"
                padding: 16px 24px;
                background: rgba(22, 33, 62, 0.6);
                border-top: 1px solid rgba(255,255,255,0.05);
                display: flex;
                justify-content: space-between;
                align-items: center;
            "#,

            div {
                style: "display: flex; align-items: center; gap: 8px; font-size: 12px; color: #718096;",
                "Built with"
                span { style: "color: #e53e3e;", "❤️" }
                "using Rust + Dioxus + librqbit"
            }

            div { style: "font-size: 12px; color: #4a5568;", "v0.1.0" }
        }
    }
}
