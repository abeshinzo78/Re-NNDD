use serde_json::Value;

use crate::api::nvapi;
use crate::error::ApiError;

use super::WatchPageData;

pub(super) fn watch_http_error(label: &str, status: u16, body: &[u8]) -> ApiError {
    let parsed: Option<Value> = serde_json::from_slice(body).ok();
    let error_code = parsed
        .as_ref()
        .and_then(|v| v.pointer("/meta/errorCode"))
        .and_then(Value::as_str)
        .map(String::from);
    let reason_code = parsed
        .as_ref()
        .and_then(|v| v.pointer("/data/reasonCode"))
        .and_then(Value::as_str)
        .map(String::from);
    let definitive = matches!(status, 403 | 404 | 410)
        || error_code.as_deref() == Some("MAINTENANCE")
        || reason_code.is_some();
    if definitive {
        return ApiError::WatchRefused {
            status,
            message: watch_refusal_message(status, error_code.as_deref(), reason_code.as_deref()),
            error_code,
            reason_code,
        };
    }
    let detail = nvapi::body_preview(body, 300);
    ApiError::ServerError {
        status,
        message: format!("{label} returned {status}: {detail}"),
    }
}

pub fn watch_refusal_message(
    status: u16,
    error_code: Option<&str>,
    reason_code: Option<&str>,
) -> String {
    let base = match reason_code {
        Some("ADMINISTRATOR_DELETE_VIDEO") => "この動画は運営によって削除されています",
        Some("RIGHT_HOLDER_DELETE_VIDEO") => "この動画は権利者の申し立てにより削除されています",
        Some("CONTRACT_DELETE_VIDEO") => "この動画は契約の都合により削除されています",
        Some("DELETED_VIDEO") | Some("OWNER_DELETE_VIDEO") => {
            "この動画は投稿者によって削除されています"
        }
        Some("PRIVATE_VIDEO") | Some("HIDDEN_VIDEO") => "この動画は非公開です",
        Some("DOMESTIC_VIDEO") => "この動画は日本国内からのみ視聴できます",
        Some("NOT_FOUND") => "動画が見つかりません（削除されたか、ID が間違っています）",
        _ => match (status, error_code) {
            (_, Some("MAINTENANCE")) => {
                "ニコニコ動画はメンテナンス中です。しばらくしてから再度お試しください"
            }
            (404, _) | (_, Some("NOT_FOUND")) => {
                "動画が見つかりません（削除されたか、ID が間違っています）"
            }
            (401, _) => "この動画の視聴にはログインが必要です",
            _ => "この動画は視聴できません（削除・非公開・視聴制限など）",
        },
    };
    let codes: Vec<&str> = [error_code, reason_code].into_iter().flatten().collect();
    if codes.is_empty() {
        format!("{base} (HTTP {status})")
    } else {
        format!("{base} (HTTP {status} {})", codes.join(" / "))
    }
}

pub fn playback_unavailable_message(page: &WatchPageData) -> String {
    let premium_viewer = page.viewer.as_ref().is_some_and(|v| v.is_premium);
    if page.video.is_deleted {
        return "この動画は削除されています".into();
    }
    if page.access.is_admission {
        return "チャンネル会員限定の動画です（チャンネルへの入会が必要です）".into();
    }
    if page.access.is_ppv {
        return "有料 (レンタル・購入) の動画です".into();
    }
    if page.access.is_premium_only && !premium_viewer {
        return "プレミアム会員限定の動画です".into();
    }
    if page.is_guest && page.access.is_authentication_required {
        return "この動画の視聴にはログインが必要です".into();
    }
    match page.ok_reason.as_deref() {
        Some("PAYMENT_PREVIEW_SUPPORTED") => {
            "有料動画のため、プレビュー以外は再生できません".into()
        }
        _ => {
            "この動画は再生情報が取得できません（削除済み・プレミアム限定・要ログインなど）".into()
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]
mod tests {
    use super::*;
    use crate::api::video::fixtures::{V4_API_SERIES, V4_DELETED, V4_NOT_FOUND};
    use crate::api::video::{parse_watch_v4_response, WatchViewer};

    #[test]
    fn maps_refusals_to_readable_messages() {
        let deleted = watch_http_error("watch v4", 403, V4_DELETED.as_bytes());
        match deleted {
            ApiError::WatchRefused {
                status,
                reason_code,
                message,
                ..
            } => {
                assert_eq!(status, 403);
                assert_eq!(reason_code.as_deref(), Some("ADMINISTRATOR_DELETE_VIDEO"));
                assert!(message.contains("運営"), "{message}");
            }
            other => panic!("expected WatchRefused, got {other:?}"),
        }
        let missing = watch_http_error("watch v4", 404, V4_NOT_FOUND.as_bytes());
        assert!(
            matches!(&missing, ApiError::WatchRefused { message, .. } if message.contains("見つかりません")),
            "{missing:?}"
        );
        let bad = watch_http_error(
            "watch v4",
            400,
            br#"{"meta":{"status":400,"errorCode":"INVALID_PARAMETER"}}"#,
        );
        assert!(matches!(bad, ApiError::ServerError { status: 400, .. }));
        let maintenance = watch_http_error(
            "watch v4",
            503,
            br#"{"meta":{"status":503,"errorCode":"MAINTENANCE"}}"#,
        );
        assert!(
            matches!(&maintenance, ApiError::WatchRefused { message, .. } if message.contains("メンテナンス")),
            "{maintenance:?}"
        );
    }

    #[test]
    fn explains_why_media_is_missing() {
        let mut data = parse_watch_v4_response(V4_API_SERIES.as_bytes()).unwrap();
        data.domand = None;
        data.access.is_admission = true;
        assert!(playback_unavailable_message(&data).contains("チャンネル会員限定"));
        data.access.is_admission = false;
        data.access.is_premium_only = true;
        assert!(playback_unavailable_message(&data).contains("プレミアム"));
        data.viewer = Some(WatchViewer { is_premium: true });
        data.access.is_premium_only = true;
        assert!(!playback_unavailable_message(&data).contains("プレミアム会員限定"));
    }
}
