#![allow(clippy::unwrap_used, clippy::expect_used)]

pub(super) const V4_PAGE_SM9: &str =
    include_str!("../../../tests/fixtures/niconico/watch_page_v4_guest_sm9.html");
pub(super) const V4_API_SERIES: &str =
    include_str!("../../../tests/fixtures/niconico/watch_v4_guest_sm41984256.json");
pub(super) const V4_API_CHANNEL: &str =
    include_str!("../../../tests/fixtures/niconico/watch_v4_guest_so46975082.json");
pub(super) const LAZY_USER_SERIES: &str =
    include_str!("../../../tests/fixtures/niconico/watch_lazy_user_series_sm41984256.json");
pub(super) const LAZY_CHANNEL: &str =
    include_str!("../../../tests/fixtures/niconico/watch_lazy_channel_so46975082.json");
pub(super) const V4_DELETED: &str =
    include_str!("../../../tests/fixtures/niconico/watch_v4_error_deleted_sm1.json");
pub(super) const V4_NOT_FOUND: &str =
    include_str!("../../../tests/fixtures/niconico/watch_v4_error_not_found.json");

pub(super) fn build_fixture() -> String {
    let json = serde_json::json!({
        "data": {
            "response": {
                "video": {
                    "id": "sm9",
                    "title": "テスト",
                    "description": "説明",
                    "duration": 320,
                    "isDeleted": false,
                    "contentType": "video",
                    "registeredAt": "2007-03-06T00:33:00+09:00",
                    "count": {"view": 100, "comment": 50, "mylist": 5},
                    "thumbnail": {"url": "https://example.test/thumb.jpg"}
                },
                "owner": {
                    "ownerType": "user",
                    "id": 12345,
                    "nickname": "投稿者",
                    "iconUrl": "https://example.test/icon.jpg"
                },
                "series": {
                    "id": 999,
                    "title": "テストシリーズ",
                    "description": "シリーズの説明文",
                    "thumbnailUrl": "https://example.test/series_thumb.jpg",
                    "itemsCount": 5,
                    "isListed": true
                },
                "client": {
                    "watchTrackId": "fixtureTrack_1234567890"
                },
                "tag": {
                    "items": [
                        {"name": "VOCALOID", "isLocked": true, "isCategory": false},
                        {"name": "初音ミク", "isLocked": false, "isCategory": false}
                    ]
                },
                "media": {
                    "domand": {
                        "accessRightKey": "eyJhbGciOiJIUzI1NiJ9.eyJ2IjpbInZpZGVvLWgyNjQtNzIwcCJdLCJhIjpbImF1ZGlvLWFhYy0xMjhrYnBzIl19.sig",
                        "videos": [
                            {"id": "video-h264-360p", "isAvailable": true, "label": "360p",
                             "bitRate": 600000, "width": 640, "height": 360, "qualityLevel": 1},
                            {"id": "video-h264-720p", "isAvailable": true, "label": "720p",
                             "bitRate": 2000000, "width": 1280, "height": 720, "qualityLevel": 3}
                        ],
                        "audios": [
                            {"id": "audio-aac-128kbps", "isAvailable": true,
                             "bitRate": 128000, "qualityLevel": 1}
                        ]
                    }
                },
                "comment": {
                    "nvComment": {
                        "server": "https://public.nvcomment.nicovideo.jp",
                        "threadKey": "tk-abcdef",
                        "params": {"language": "ja-jp", "targets": []}
                    }
                }
            }
        }
    });
    let escaped = serde_json::to_string(&json)
        .unwrap()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;");
    format!(
        "<!DOCTYPE html><html><head>\n<meta name=\"server-response\" content=\"{escaped}\">\n</head></html>"
    )
}
