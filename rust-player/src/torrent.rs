//! Torrent 下载模块
//! 使用 librqbit 封装 torrent 下载功能

use anyhow::{Context, Result};
use librqbit::{
    AddTorrent, AddTorrentOptions, ManagedTorrent, Session, SessionOptions,
};
use std::path::PathBuf;
use std::sync::Arc;
use tracing::{error, info, warn};

/// 下载状态信息
#[derive(Debug, Clone)]
pub struct DownloadStats {
    /// 下载进度 (0.0 - 100.0)
    pub progress_percent: f32,
    /// 已下载字节数
    pub downloaded_bytes: u64,
    /// 总字节数
    pub total_bytes: u64,
    /// 下载速度 (MB/s)
    pub download_speed_mbps: f32,
    /// 上传速度 (MB/s)
    pub upload_speed_mbps: f32,
    /// 是否已完成
    pub is_finished: bool,
    /// 错误信息
    pub error: Option<String>,
    /// Peers 数量
    pub peers_count: usize,
}

impl Default for DownloadStats {
    fn default() -> Self {
        Self {
            progress_percent: 0.0,
            downloaded_bytes: 0,
            total_bytes: 0,
            download_speed_mbps: 0.0,
            upload_speed_mbps: 0.0,
            is_finished: false,
            error: None,
            peers_count: 0,
        }
    }
}

/// 文件信息
#[derive(Debug, Clone)]
pub struct TorrentFileInfo {
    /// 文件索引
    pub index: usize,
    /// 文件名
    pub name: String,
    /// 文件大小 (字节)
    pub size: u64,
    /// 已下载大小 (字节)
    pub downloaded: u64,
    /// 是否是视频文件
    pub is_video: bool,
}

/// Torrent 下载管理器
pub struct TorrentStreamer {
    /// librqbit Session
    session: Arc<Session>,
    /// 下载目录
    download_dir: PathBuf,
}

impl TorrentStreamer {
    /// 创建新的 TorrentStreamer 实例
    pub async fn new(download_dir: PathBuf) -> Result<Self> {
        info!("初始化 TorrentStreamer, 下载目录: {:?}", download_dir);

        // 确保下载目录存在
        tokio::fs::create_dir_all(&download_dir)
            .await
            .context("创建下载目录失败")?;

        // 创建 Session 配置
        let session_opts = SessionOptions {
            disable_dht: false,
            disable_dht_persistence: false,
            dht_config: None,
            persistence: true,
            persistence_filename: None,
            disable_upnp: false,
            enable_upnp_port_forwarding: true,
            ..Default::default()
        };

        // 创建 Session
        let session = Session::new_with_opts(download_dir.clone().into(), session_opts)
            .await
            .context("创建 librqbit Session 失败")?;

        info!("TorrentStreamer 初始化完成");

        Ok(Self {
            session: Arc::new(session),
            download_dir,
        })
    }

    /// 添加磁力链接并开始下载
    /// 返回 torrent ID
    pub async fn add_magnet(&self, magnet_url: &str) -> Result<u64> {
        info!("添加磁力链接: {}", magnet_url);

        // 验证磁力链接格式
        if !magnet_url.starts_with("magnet:?") {
            anyhow::bail!("无效的磁力链接格式");
        }

        // 解析磁力链接
        let magnet = librqbit::Magnet::parse(magnet_url).context("解析磁力链接失败")?;

        // 配置下载选项
        let opts = AddTorrentOptions {
            paused: false,
            ..Default::default()
        };

        // 添加 torrent
        let response = self
            .session
            .add_torrent(AddTorrent::from_magnet(magnet), Some(opts))
            .await
            .context("添加 torrent 失败")?;

        match response {
            librqbit::AddTorrentResponse::AlreadyManaged(handle) => {
                let id = handle.id() as u64;
                info!("Torrent 已经在管理中, ID: {}", id);
                Ok(id)
            }
            librqbit::AddTorrentResponse::ListOnly(_) => {
                anyhow::bail!("仅列表模式不支持")
            }
            librqbit::AddTorrentResponse::Managed(handle) => {
                let id = handle.id() as u64;
                info!("Torrent 添加成功, ID: {}", id);
                Ok(id)
            }
        }
    }

    /// 获取 torrent 句柄
    fn get_handle(&self, id: u64) -> Option<Arc<ManagedTorrent>> {
        self.session.get(librqbit::TorrentIdOrHash::Id(id as usize))
    }

    /// 获取下载统计信息
    pub fn get_stats(&self, id: u64) -> DownloadStats {
        let Some(handle) = self.get_handle(id) else {
            return DownloadStats {
                error: Some("Torrent 不存在".to_string()),
                ..Default::default()
            };
        };

        let stats = handle.stats();

        // 计算进度百分比
        let progress_percent = if stats.total_bytes > 0 {
            (stats.progress_bytes as f64 / stats.total_bytes as f64 * 100.0) as f32
        } else {
            0.0
        };

        // 获取实时速度
        let (download_speed_mbps, upload_speed_mbps, peers_count) =
            if let Some(live) = stats.live {
                let download_mbps = live.download_speed.mbps() as f32;
                let upload_mbps = live.upload_speed.mbps() as f32;
                let peers = live.snapshot.num_live_peers();
                (download_mbps, upload_mbps, peers)
            } else {
                (0.0, 0.0, 0)
            };

        DownloadStats {
            progress_percent,
            downloaded_bytes: stats.progress_bytes,
            total_bytes: stats.total_bytes,
            download_speed_mbps,
            upload_speed_mbps,
            is_finished: stats.finished,
            error: stats.error.clone(),
            peers_count,
        }
    }

    /// 获取文件列表
    pub fn get_files(&self, id: u64) -> Result<Vec<TorrentFileInfo>> {
        let handle = self
            .get_handle(id)
            .context("Torrent 不存在")?;

        let stats = handle.stats();

        // 获取元数据中的文件信息
        let files: Vec<TorrentFileInfo> = handle
            .with_metadata(|metadata| {
                metadata
                    .info
                    .files
                    .iter()
                    .enumerate()
                    .map(|(idx, file)| {
                        let name = file
                            .path
                            .iter()
                            .map(|p| p.to_string_lossy())
                            .collect::<Vec<_>>()
                            .join("/");

                        let size = file.length;
                        let downloaded = stats.file_progress.get(idx).copied().unwrap_or(0);

                        // 检查是否是视频文件
                        let is_video = name
                            .to_lowercase()
                            .ends_with_any(&[
                                ".mp4", ".mkv", ".avi", ".mov", ".wmv", ".flv", ".webm",
                                ".m4v", ".mpg", ".mpeg", ".3gp", ".ts", ".m2ts",
                            ]);

                        TorrentFileInfo {
                            index: idx,
                            name,
                            size,
                            downloaded,
                            is_video,
                        }
                    })
                    .collect()
            })
            .context("获取元数据失败")?;

        Ok(files)
    }

    /// 获取视频文件列表
    pub fn get_video_files(&self, id: u64) -> Result<Vec<TorrentFileInfo>> {
        let files = self.get_files(id)?;
        Ok(files.into_iter().filter(|f| f.is_video).collect())
    }

    /// 获取最大的视频文件（通常是主要内容）
    pub fn get_main_video_file(&self, id: u64) -> Result<TorrentFileInfo> {
        let video_files = self.get_video_files(id)?;

        video_files
            .into_iter()
            .max_by_key(|f| f.size)
            .context("未找到视频文件")
    }

    /// 获取文件的本地路径
    pub fn get_file_path(&self, id: u64, file_index: usize) -> Result<PathBuf> {
        let handle = self
            .get_handle(id)
            .context("Torrent 不存在")?;

        let torrent_name = handle.name().unwrap_or_default();
        let files = self.get_files(id)?;

        let file = files
            .get(file_index)
            .context("文件索引无效")?;

        // 构建完整路径
        let path = if files.len() == 1 {
            // 单文件 torrent
            self.download_dir.join(&torrent_name)
        } else {
            // 多文件 torrent
            self.download_dir.join(&torrent_name).join(&file.name)
        };

        Ok(path)
    }

    /// 暂停下载
    pub async fn pause(&self, id: u64) -> Result<()> {
        let handle = self
            .get_handle(id)
            .context("Torrent 不存在")?;

        self.session.pause(&handle).await.context("暂停下载失败")?;
        info!("Torrent {} 已暂停", id);
        Ok(())
    }

    /// 恢复下载
    pub async fn resume(&self, id: u64) -> Result<()> {
        let handle = self
            .get_handle(id)
            .context("Torrent 不存在")?;

        self.session
            .unpause(&handle)
            .await
            .context("恢复下载失败")?;
        info!("Torrent {} 已恢复", id);
        Ok(())
    }

    /// 停止并删除 torrent
    pub async fn remove(&self, id: u64, delete_files: bool) -> Result<()> {
        self.session
            .delete(librqbit::TorrentIdOrHash::Id(id as usize), delete_files)
            .await
            .context("删除 torrent 失败")?;
        info!("Torrent {} 已删除 (删除文件: {})", id, delete_files);
        Ok(())
    }

    /// 检查 torrent 是否准备好播放（有足够的缓冲）
    pub fn is_ready_for_playback(&self, id: u64, min_percent: f32) -> bool {
        let stats = self.get_stats(id);
        stats.progress_percent >= min_percent || stats.is_finished
    }

    /// 获取 Session 的克隆（用于高级操作）
    pub fn session(&self) -> Arc<Session> {
        Arc::clone(&self.session)
    }
}

/// 辅助 trait 用于检查字符串后缀
trait EndsWithAny {
    fn ends_with_any(&self, suffixes: &[&str]) -> bool;
}

impl EndsWithAny for str {
    fn ends_with_any(&self, suffixes: &[&str]) -> bool {
        suffixes.iter().any(|suffix| self.ends_with(suffix))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_ends_with_any() {
        assert!("test.mp4".ends_with_any(&[".mp4", ".mkv"]));
        assert!("test.MKV".to_lowercase().ends_with_any(&[".mp4", ".mkv"]));
        assert!("test.avi".ends_with_any(&[".avi"]));
    }
}
