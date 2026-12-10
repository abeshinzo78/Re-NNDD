use std::sync::Arc;

use tauri::State;

use crate::error::{AppError, Result};
use crate::library::db::LibraryHandle;
use crate::library::query::{
    self, CommentSearchResult, LibraryQuery, LibraryStats, QueryResult, UploaderInfo,
};

use super::{app_data_dir, existing_path, video_dir};

#[tauri::command]
pub async fn query_library_videos(
    q: LibraryQuery,
    library: State<'_, Arc<LibraryHandle>>,
    app: tauri::AppHandle,
) -> Result<QueryResult> {
    let app_data_dir = app_data_dir(&app)?;
    let conn = library.lock().await;
    let mut result = query::query_videos(&conn, &q).map_err(AppError::from)?;
    for item in &mut result.items {
        if let Some(thumb) = existing_path(video_dir(&app_data_dir, &item.id).join("thumbnail.jpg"))
        {
            item.local_thumbnail_path = Some(thumb.to_string_lossy().into_owned());
        }
    }
    Ok(result)
}

#[tauri::command]
pub async fn get_library_stats(library: State<'_, Arc<LibraryHandle>>) -> Result<LibraryStats> {
    let conn = library.lock().await;
    let stats = query::get_stats(&conn).map_err(AppError::from)?;
    Ok(stats)
}

#[tauri::command]
pub async fn list_library_tags(library: State<'_, Arc<LibraryHandle>>) -> Result<Vec<String>> {
    let conn = library.lock().await;
    let tags = query::list_all_tags(&conn).map_err(AppError::from)?;
    Ok(tags)
}

#[tauri::command]
pub async fn list_library_resolutions(
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<Vec<String>> {
    let conn = library.lock().await;
    let resolutions = query::list_resolutions(&conn).map_err(AppError::from)?;
    Ok(resolutions)
}

#[tauri::command]
pub async fn search_library_comments(
    query: String,
    offset: Option<u32>,
    limit: Option<u32>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<CommentSearchResult> {
    if query.chars().count() < 3 {
        return Err(AppError::Other(
            "コメント検索は3文字以上のクエリが必要です".into(),
        ));
    }
    let conn = library.lock().await;
    query::search_comments(&conn, &query, offset.unwrap_or(0), limit.unwrap_or(50))
        .map_err(AppError::from)
}

#[tauri::command]
pub async fn list_library_uploaders(
    limit: Option<u32>,
    library: State<'_, Arc<LibraryHandle>>,
) -> Result<Vec<UploaderInfo>> {
    let conn = library.lock().await;
    query::list_uploaders(&conn, limit.unwrap_or(50)).map_err(AppError::from)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use crate::library::query::{CommentSearchHit, CommentSearchResult, UploaderInfo};

    #[test]
    fn search_and_uploader_json_shapes_are_stable() {
        let result = CommentSearchResult {
            items: vec![CommentSearchHit {
                video_id: "sm9".into(),
                video_title: "t".into(),
                comment_no: 1,
                vpos_ms: 100,
                content: "c".into(),
                user_hash: None,
                posted_at: Some(5),
            }],
            total_count: 1,
            offset: 0,
            limit: 50,
        };
        assert_eq!(
            serde_json::to_value(&result).unwrap(),
            serde_json::json!({
                "items": [{
                    "videoId": "sm9",
                    "videoTitle": "t",
                    "commentNo": 1,
                    "vposMs": 100,
                    "content": "c",
                    "userHash": null,
                    "postedAt": 5
                }],
                "totalCount": 1,
                "offset": 0,
                "limit": 50
            })
        );

        let uploader = UploaderInfo {
            uploader_id: "1".into(),
            uploader_name: Some("n".into()),
            video_count: 2,
            total_duration_sec: 3,
            uploader_type: None,
        };
        assert_eq!(
            serde_json::to_value(&uploader).unwrap(),
            serde_json::json!({
                "uploaderId": "1",
                "uploaderName": "n",
                "videoCount": 2,
                "totalDurationSec": 3,
                "uploaderType": null
            })
        );
    }
}
