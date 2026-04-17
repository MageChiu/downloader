use dioxus::desktop::{window, Config, WindowBuilder};
use dioxus::prelude::*;
use std::path::PathBuf;
use std::sync::Arc;
use tokio::time::{interval, Duration};

use crate::bilibili_streamer::BilibiliStreamer;
use crate::format_bytes;
use crate::http_streamer::HttpStreamer;
use crate::local_file_streamer::LocalFileStreamer;
use crate::streamer::StreamerManager;
use crate::torrent::TorrentStreamer;
use crate::youtube_streamer::YouTubeStreamer;
use crate::GLOBAL_STYLES;

#[derive(Clone, Copy, PartialEq)]
pub struct AppState {
    pub magnet_link: Signal<String>,
    pub download_path: Signal<String>,
    pub is_downloading: Signal<bool>,
    pub download_progress: Signal<f32>,
    pub status_message: Signal<String>,
    pub is_video_ready: Signal<bool>,
    pub video_src: Signal<String>,
    pub download_speed: Signal<f32>,
    pub downloaded_size: Signal<String>,
    pub total_size: Signal<String>,
    pub torrent_id: Signal<Option<usize>>,
    pub peers_count: Signal<usize>,
}

#[component]
pub fn App() -> Element {
    let mut streamer = use_signal(|| Option::<Arc<StreamerManager>>::None);
    let mut streamer_initialized = use_signal(|| false);

    let state = AppState {
        magnet_link: use_signal(|| String::new()),
        download_path: use_signal(|| {
            dirs::download_dir()
                .map(|p| p.to_string_lossy().to_string())
                .unwrap_or_else(|| String::from("./downloads"))
        }),
        is_downloading: use_signal(|| false),
        download_progress: use_signal(|| 0.0),
        status_message: use_signal(|| String::from("准备就绪")),
        is_video_ready: use_signal(|| false),
        video_src: use_signal(|| String::new()),
        download_speed: use_signal(|| 0.0),
        downloaded_size: use_signal(|| String::from("0 B")),
        total_size: use_signal(|| String::from("0 B")),
        torrent_id: use_signal(|| None),
        peers_count: use_signal(|| 0),
    };

    use_effect(move || {
        if *streamer_initialized.read() {
            return;
        }
        let download_path = state.download_path.read().clone();
        spawn(async move {
            let mut manager = StreamerManager::new();
            if let Ok(ts) = TorrentStreamer::new(PathBuf::from(&download_path)).await {
                manager.register_backend(ts);
            }
            if let Ok(hs) = HttpStreamer::new(PathBuf::from(&download_path)).await {
                manager.register_backend(hs);
            }
            if let Ok(ys) = YouTubeStreamer::new(PathBuf::from(&download_path)).await {
                manager.register_backend(ys);
            }
            if let Ok(bs) = BilibiliStreamer::new(PathBuf::from(&download_path)).await {
                manager.register_backend(bs);
            }
            if let Ok(ls) = LocalFileStreamer::new().await {
                manager.register_backend(ls);
            }

            streamer.set(Some(Arc::new(manager)));
            streamer_initialized.set(true);
        });
    });

    rsx! {
        div {
            style: r#"
                display: flex;
                flex-direction: column;
                height: 100vh;
                font-family: 'Segoe UI', -apple-system, BlinkMacSystemFont, 'Microsoft YaHei', sans-serif;
                background: #0f0f13;
                color: #e8e8e8;
                overflow: hidden;
            "#,
            style { "{GLOBAL_STYLES}" }

            if *state.is_video_ready.read() {
                PlayerView { state, streamer }
            } else {
                HomeView { state, streamer }
            }
        }
    }
}

#[component]
fn HomeView(state: AppState, streamer: Signal<Option<Arc<StreamerManager>>>) -> Element {
    let mut magnet_link = state.magnet_link;
    let is_downloading = state.is_downloading;
    let status_message = state.status_message;

    let open_new_window = move |_| {
        let desktop = window();
        desktop.new_window(
            VirtualDom::new(App),
            Config::default()
                .with_window(
                    WindowBuilder::new()
                        .with_title("Rust Magnet Player - 磁力播放器")
                        .with_inner_size(dioxus::desktop::LogicalSize::new(1200.0, 800.0))
                        .with_min_inner_size(dioxus::desktop::LogicalSize::new(900.0, 650.0)),
                )
                .with_custom_head(format!("<style>{}</style>", GLOBAL_STYLES)),
        );
    };

    rsx! {
        div {
            style: r#"
                flex: 1;
                display: flex;
                flex-direction: column;
                align-items: center;
                justify-content: center;
                position: relative;
            "#,

            // Top right controls
            div {
                style: "position: absolute; top: 20px; right: 20px; display: flex; gap: 10px;",
                button {
                    onclick: open_new_window,
                    style: r#"
                        padding: 8px 16px;
                        background: rgba(255,255,255,0.05);
                        border: 1px solid rgba(255,255,255,0.1);
                        border-radius: 6px;
                        color: #ccc;
                        font-size: 13px;
                        cursor: pointer;
                        display: flex;
                        align-items: center;
                        gap: 6px;
                    "#,
                    "🪟 新建播放器"
                }
            }

            // Center Logo
            div {
                style: "font-size: 80px; margin-bottom: 20px; filter: drop-shadow(0 0 20px rgba(102, 126, 234, 0.4));",
                "🎬"
            }
            h1 {
                style: "font-size: 32px; font-weight: 600; margin: 0 0 10px 0; background: linear-gradient(135deg, #667eea 0%, #764ba2 100%); -webkit-background-clip: text; -webkit-text-fill-color: transparent;",
                "Rust Player"
            }
            p {
                style: "color: #718096; font-size: 15px; margin-bottom: 40px;",
                "高性能磁力与网络流播放器"
            }

            // Input Area
            div {
                style: "width: 100%; max-width: 600px; display: flex; flex-direction: column; gap: 16px; padding: 0 20px;",

                div {
                    style: "display: flex; gap: 12px; width: 100%;",
                    input {
                        r#type: "text",
                        placeholder: "输入 Bilibili / YouTube / 磁力 / HTTP 链接...",
                        value: "{magnet_link}",
                        disabled: *is_downloading.read(),
                        oninput: move |e| magnet_link.set(e.value().clone()),
                        style: r#"
                            flex: 1;
                            padding: 16px 20px;
                            background: rgba(255,255,255,0.03);
                            border: 1px solid rgba(255,255,255,0.1);
                            border-radius: 12px;
                            color: white;
                            font-size: 15px;
                            outline: none;
                            transition: all 0.2s;
                        "#,
                    }
                }

                div {
                    style: "display: flex; gap: 16px; justify-content: center; margin-top: 10px;",
                    button {
                        onclick: move |_| {
                            spawn(async move {
                                if let Some(file) = rfd::AsyncFileDialog::new()
                                    .set_title("选择本地视频文件")
                                    .add_filter("视频文件", &["mp4", "mkv", "avi", "webm", "flv", "mov"])
                                    .pick_file()
                                    .await
                                {
                                    let path = file.path().to_string_lossy().to_string();
                                    magnet_link.set(format!("file://{}", path));
                                }
                            });
                        },
                        style: r#"
                            padding: 12px 24px;
                            background: rgba(255,255,255,0.05);
                            border: 1px solid rgba(255,255,255,0.1);
                            border-radius: 10px;
                            color: white;
                            cursor: pointer;
                            display: flex;
                            align-items: center;
                            gap: 8px;
                            font-size: 15px;
                            transition: background 0.2s;
                        "#,
                        "📁 打开本地"
                    }

                    button {
                        onclick: move |_| {
                            crate::ui::start_playback(state.clone(), streamer.clone());
                        },
                        disabled: *is_downloading.read() || magnet_link.read().trim().is_empty(),
                        style: r#"
                            padding: 12px 32px;
                            background: linear-gradient(135deg, #667eea 0%, #764ba2 100%);
                            border: none;
                            border-radius: 10px;
                            color: white;
                            cursor: pointer;
                            display: flex;
                            align-items: center;
                            gap: 8px;
                            font-size: 15px;
                            font-weight: 600;
                            box-shadow: 0 4px 15px rgba(102, 126, 234, 0.3);
                            opacity: 1;
                            transition: transform 0.1s, opacity 0.2s;
                        "#,
                        style: if *is_downloading.read() || magnet_link.read().trim().is_empty() { "opacity: 0.5; cursor: not-allowed;" } else { "" },
                        if *is_downloading.read() {
                            "处理中..."
                        } else {
                            "▶️ 播放"
                        }
                    }
                }

                div {
                    style: "text-align: center; margin-top: 20px; font-size: 13px; color: #a0aec0;",
                    "{status_message}"
                }
            }
        }
    }
}

#[component]
fn PlayerView(state: AppState, streamer: Signal<Option<Arc<StreamerManager>>>) -> Element {
    let mut is_video_ready = state.is_video_ready;
    let mut is_downloading = state.is_downloading;
    let video_src = state.video_src;
    let download_progress = state.download_progress;
    let download_speed = state.download_speed;
    let downloaded_size = state.downloaded_size;
    let total_size = state.total_size;

    let show_progress = *is_downloading.read() || *download_progress.read() > 0.0;

    let go_back = move |_| {
        is_video_ready.set(false);
        is_downloading.set(false);
    };

    let open_new_window = move |_| {
        let desktop = window();
        desktop.new_window(
            VirtualDom::new(App),
            Config::default()
                .with_window(
                    WindowBuilder::new()
                        .with_title("Rust Magnet Player - 磁力播放器")
                        .with_inner_size(dioxus::desktop::LogicalSize::new(1200.0, 800.0))
                        .with_min_inner_size(dioxus::desktop::LogicalSize::new(900.0, 650.0)),
                )
                .with_custom_head(format!("<style>{}</style>", GLOBAL_STYLES)),
        );
    };

    rsx! {
        div {
            style: r#"
                flex: 1;
                display: flex;
                flex-direction: column;
                background: #000;
                position: relative;
            "#,

            // Top Bar Overlay
            div {
                style: r#"
                    position: absolute;
                    top: 0; left: 0; right: 0;
                    padding: 16px 20px;
                    background: linear-gradient(to bottom, rgba(0,0,0,0.8) 0%, transparent 100%);
                    display: flex;
                    justify-content: space-between;
                    z-index: 10;
                    opacity: 0.1;
                    transition: opacity 0.3s;
                "#,
                onmouseenter: move |e| { /* hover logic handled by css usually, but inline here */ },
                // For simplicity, we just make it slightly visible and fully visible on hover. 
                // A true hover effect in Dioxus requires a little more work or raw CSS classes.
                // Let's just make it visible for now.
                style: "opacity: 1;",

                button {
                    onclick: go_back,
                    style: r#"
                        background: rgba(255,255,255,0.1);
                        border: none;
                        border-radius: 6px;
                        color: white;
                        padding: 8px 16px;
                        cursor: pointer;
                        backdrop-filter: blur(4px);
                    "#,
                    "🔙 返回"
                }

                button {
                    onclick: open_new_window,
                    style: r#"
                        background: rgba(255,255,255,0.1);
                        border: none;
                        border-radius: 6px;
                        color: white;
                        padding: 8px 16px;
                        cursor: pointer;
                        backdrop-filter: blur(4px);
                    "#,
                    "🪟 新建窗口"
                }
            }

            // Video Player
            video {
                style: r#"
                    width: 100%;
                    height: 100%;
                    object-fit: contain;
                    outline: none;
                "#,
                controls: true,
                autoplay: true,
                src: "{video_src}",
            }

            // Progress overlay (only if downloading)
            if show_progress && *is_downloading.read() {
                div {
                    style: r#"
                        position: absolute;
                        bottom: 80px;
                        left: 50%;
                        transform: translateX(-50%);
                        background: rgba(15, 15, 20, 0.85);
                        backdrop-filter: blur(10px);
                        padding: 12px 20px;
                        border-radius: 12px;
                        border: 1px solid rgba(255,255,255,0.1);
                        display: flex;
                        flex-direction: column;
                        gap: 8px;
                        width: 400px;
                        z-index: 10;
                    "#,

                    div {
                        style: "display: flex; justify-content: space-between; font-size: 12px; color: #ccc;",
                        span { "⬇️ 下载中... {download_speed:.1} MB/s" }
                        span { "{downloaded_size} / {total_size}" }
                    }

                    div {
                        style: "width: 100%; height: 4px; background: rgba(255,255,255,0.1); border-radius: 2px; overflow: hidden;",
                        div {
                            class: "progress-animated",
                            style: r#"
                                height: 100%;
                                background: #667eea;
                                transition: width 0.3s;
                            "#,
                            style: "width: {download_progress}%",
                        }
                    }
                }
            }
        }
    }
}

pub fn start_playback(mut state: AppState, streamer: Signal<Option<Arc<StreamerManager>>>) {
    let link = state.magnet_link.read().trim().to_string();
    if link.is_empty() {
        state.status_message.set("❌ 请输入有效的链接".to_string());
        return;
    }

    let Some(streamer_mgr) = streamer.read().clone() else {
        state.status_message.set("❌ 流媒体服务未初始化，请稍后重试".to_string());
        return;
    };

    state.is_downloading.set(true);
    state.status_message.set("🚀 正在初始化...".to_string());
    state.download_progress.set(0.0);
    state.download_speed.set(0.0);

    spawn(async move {
        match streamer_mgr.add_task(&link).await {
            Ok(id) => {
                state.torrent_id.set(Some(id));
                tracing::info!("任务添加成功, Global ID: {}", id);

                spawn({
                    let streamer_mgr = streamer_mgr.clone();
                    let mut state = state.clone();
                    async move {
                        if let Ok(video_file) = streamer_mgr.get_main_video_file(id).await {
                            if let Ok(stream_url) = streamer_mgr.get_stream_url(id, video_file.index).await {
                                state.is_video_ready.set(true);
                                state.video_src.set(stream_url);
                                state.status_message.set(format!("🎬 开始播放: {}", video_file.name));
                            } else {
                                state.status_message.set("⚠️ 获取流 URL 失败".to_string());
                            }
                        } else {
                            state.status_message.set("⚠️ 未能找到可播放的视频".to_string());
                        }
                    }
                });

                spawn({
                    let mut state = state.clone();
                    let streamer_mgr = streamer_mgr.clone();
                    async move {
                        let mut ticker = interval(Duration::from_secs(1));
                        loop {
                            ticker.tick().await;

                            if !*state.is_downloading.read() {
                                break;
                            }

                            if let Some(id) = *state.torrent_id.read() {
                                let stats = streamer_mgr.get_stats(id).await;

                                state.download_progress.set(stats.progress_percent);
                                state.download_speed.set((stats.download_speed / 1024.0 / 1024.0) as f32);
                                state.downloaded_size.set(format_bytes(stats.downloaded_bytes));
                                state.total_size.set(format_bytes(stats.total_bytes));
                                state.peers_count.set(stats.peers_count);

                                if stats.is_finished {
                                    state.status_message.set("✅ 下载完成，可以离线观看".to_string());
                                    state.is_downloading.set(false);
                                    if !*state.is_video_ready.read() {
                                        if let Ok(video_file) = streamer_mgr.get_main_video_file(id).await {
                                            if let Ok(stream_url) = streamer_mgr.get_stream_url(id, video_file.index).await {
                                                state.is_video_ready.set(true);
                                                state.video_src.set(stream_url);
                                            }
                                        }
                                    }
                                    break;
                                } else if stats.error.is_some() {
                                    let err_msg = stats.error.as_ref().unwrap();
                                    state.status_message.set(format!("⚠️ 无法保存到本地，将直接使用网络流播放 ({})", err_msg));
                                    state.is_downloading.set(false);
                                    break;
                                } else {
                                    if !*state.is_video_ready.read() {
                                        if let Ok(video_file) = streamer_mgr.get_main_video_file(id).await {
                                            if let Ok(stream_url) = streamer_mgr.get_stream_url(id, video_file.index).await {
                                                state.is_video_ready.set(true);
                                                state.video_src.set(stream_url);
                                                state.status_message.set(format!("🎬 开始播放: {}", video_file.name));
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                });
            }
            Err(e) => {
                state.status_message.set(format!("❌ 任务添加失败: {}", e));
                state.is_downloading.set(false);
            }
        }
    });
}