use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct WatchPageData {
    pub video: WatchVideoMeta,
    pub owner: Option<WatchOwner>,
    pub domand: Option<DomandSetup>,
    pub nv_comment: Option<NvCommentSetup>,
    pub watch_track_id: Option<String>,
    pub series: Option<SeriesInfo>,
    #[serde(default)]
    pub is_guest: bool,
    #[serde(default)]
    pub preissued_hls: Option<HlsAccessRights>,
    #[serde(default)]
    pub lazy_key: Option<String>,
    #[serde(default)]
    pub genre: Option<WatchGenre>,
    #[serde(default)]
    pub ok_reason: Option<String>,
    #[serde(default)]
    pub viewer: Option<WatchViewer>,
    #[serde(default)]
    pub access: WatchAccess,
    #[serde(default)]
    pub is_storyboard_available: bool,
    #[serde(default)]
    pub initial_playback: Option<InitialPlayback>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct InitialPlayback {
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub position_sec: Option<f64>,
}

impl InitialPlayback {
    pub fn resume_position(&self) -> Option<f64> {
        if self.kind != "resume" {
            return None;
        }
        self.position_sec.filter(|s| *s > 0.0)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesInfo {
    pub id: i64,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub items_count: Option<i64>,
    #[serde(default)]
    pub is_listed: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub prev_video: Option<SeriesVideoRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_video: Option<SeriesVideoRef>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub first_video: Option<SeriesVideoRef>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesVideoRef {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchVideoMeta {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub duration: i64,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub registered_at: Option<String>,
    #[serde(default)]
    pub is_deleted: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mylist_count: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub like_count: Option<i64>,
    #[serde(default)]
    pub tags: Vec<VideoTag>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct VideoTag {
    pub name: String,
    #[serde(default)]
    pub is_locked: bool,
    #[serde(default)]
    pub is_category: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchOwner {
    pub kind: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub nickname: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub icon_url: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchGenre {
    pub key: String,
    pub label: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchViewer {
    #[serde(default)]
    pub is_premium: bool,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WatchAccess {
    #[serde(default)]
    pub is_authentication_required: bool,
    #[serde(default)]
    pub is_ppv: bool,
    #[serde(default)]
    pub is_admission: bool,
    #[serde(default)]
    pub is_premium_only: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DomandSetup {
    pub access_right_key: String,
    pub videos: Vec<MediaTrack>,
    pub audios: Vec<MediaTrack>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MediaTrack {
    pub id: String,
    #[serde(default)]
    pub is_available: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub label: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_rate: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub width: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub height: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub quality_level: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct NvCommentSetup {
    pub server: String,
    pub thread_key: String,
    pub params: Value,
    /// threadKey (有効期限は約 8 分) を取り直すための動画 ID。古い呼び出し元は送らない。
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub video_id: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HlsAccessRights {
    pub content_url: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub create_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub expire_time: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub struct WatchLazyData {
    pub owner: Option<WatchOwner>,
    pub series: Option<SeriesInfo>,
}

impl WatchLazyData {
    pub fn apply_to(self, page: &mut WatchPageData) {
        if self.owner.is_some() {
            page.owner = self.owner;
        }
        if self.series.is_some() {
            page.series = self.series;
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct QualityCandidate {
    pub video_track: String,
    pub audio_track: String,
    pub label: Option<String>,
}
