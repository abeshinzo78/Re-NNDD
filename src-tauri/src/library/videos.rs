use rusqlite::{params, Connection, OptionalExtension};
use serde::{Deserialize, Serialize};

use crate::error::LibraryError;
use crate::library::snapshots;
use crate::util::time::now_unix_secs;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
#[serde(rename_all = "camelCase")]
pub struct VideoRecord {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub uploader_id: Option<String>,
    pub uploader_name: Option<String>,
    pub uploader_type: Option<String>,
    pub category: Option<String>,
    pub duration_sec: i64,
    pub posted_at: Option<i64>,
    pub view_count: Option<i64>,
    pub comment_count: Option<i64>,
    pub mylist_count: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub video_path: Option<String>,
    pub raw_meta_json: Option<String>,
    pub resolution: Option<String>,
    #[serde(default)]
    pub is_short: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TagRecord {
    pub name: String,
    pub is_locked: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CommentRecord {
    pub no: i64,
    pub vpos_ms: i64,
    pub content: String,
    pub mail: Option<String>,
    pub user_hash: Option<String>,
    pub is_owner: bool,
    pub posted_at: Option<i64>,
}

pub struct IngestPayload<'a> {
    pub video: &'a VideoRecord,
    pub tags: &'a [TagRecord],
    pub comments: &'a [CommentRecord],
}

pub fn ingest_downloaded(
    conn: &mut Connection,
    payload: &IngestPayload<'_>,
) -> Result<i64, LibraryError> {
    ingest(conn, payload.video, payload.tags, Some(payload.comments))
}

pub fn ingest_downloaded_without_comments(
    conn: &mut Connection,
    video: &VideoRecord,
    tags: &[TagRecord],
) -> Result<i64, LibraryError> {
    ingest(conn, video, tags, None)
}

fn ingest(
    conn: &mut Connection,
    video: &VideoRecord,
    tags: &[TagRecord],
    comments: Option<&[CommentRecord]>,
) -> Result<i64, LibraryError> {
    let tx = conn.transaction()?;
    let now = now_unix_secs();

    upsert_video_with_tx(&tx, video, now)?;
    replace_tags_with_tx(&tx, &video.id, "official", tags)?;
    let snapshot_id = match comments {
        Some(comments) => snapshots::insert_snapshot(&tx, &video.id, comments, None, now)?,
        None => match snapshots::latest_snapshot_id(&tx, &video.id) {
            Some(latest) => latest,
            None => snapshots::insert_snapshot(&tx, &video.id, &[], None, now)?,
        },
    };

    tx.commit()?;
    Ok(snapshot_id)
}

pub fn get_video(conn: &Connection, video_id: &str) -> Result<Option<VideoRecord>, LibraryError> {
    let row = conn
        .query_row(
            "SELECT id, title, description, uploader_id, uploader_name, uploader_type, \
                    category, duration_sec, posted_at, view_count, comment_count, mylist_count, \
                    thumbnail_url, video_path, raw_meta_json, resolution, is_short \
             FROM videos WHERE id = ?1",
            params![video_id],
            |row| {
                Ok(VideoRecord {
                    id: row.get(0)?,
                    title: row.get(1)?,
                    description: row.get(2)?,
                    uploader_id: row.get(3)?,
                    uploader_name: row.get(4)?,
                    uploader_type: row.get(5)?,
                    category: row.get(6)?,
                    duration_sec: row.get(7)?,
                    posted_at: row.get(8)?,
                    view_count: row.get(9)?,
                    comment_count: row.get(10)?,
                    mylist_count: row.get(11)?,
                    thumbnail_url: row.get(12)?,
                    video_path: row.get(13)?,
                    raw_meta_json: row.get(14)?,
                    resolution: row.get(15)?,
                    is_short: row.get::<_, i64>(16)? != 0,
                })
            },
        )
        .optional()?;
    Ok(row)
}

#[derive(Debug, Clone)]
pub struct LocalPlaybackRow {
    pub id: String,
    pub title: String,
    pub description: Option<String>,
    pub duration_sec: i64,
    pub uploader_id: Option<String>,
    pub uploader_name: Option<String>,
    pub uploader_type: Option<String>,
    pub view_count: Option<i64>,
    pub comment_count: Option<i64>,
    pub mylist_count: Option<i64>,
    pub posted_at: Option<i64>,
    pub thumbnail_url: Option<String>,
    pub video_path: Option<String>,
    pub is_short: bool,
}

pub fn get_local_playback_row(
    conn: &Connection,
    video_id: &str,
) -> rusqlite::Result<Option<LocalPlaybackRow>> {
    conn.query_row(
        "SELECT id, title, description, duration_sec, uploader_id, uploader_name, uploader_type, \
                view_count, comment_count, mylist_count, posted_at, thumbnail_url, video_path, is_short \
         FROM videos WHERE id = ?1",
        params![video_id],
        |row| {
            Ok(LocalPlaybackRow {
                id: row.get(0)?,
                title: row.get(1)?,
                description: row.get(2)?,
                duration_sec: row.get(3)?,
                uploader_id: row.get(4)?,
                uploader_name: row.get(5)?,
                uploader_type: row.get(6)?,
                view_count: row.get(7)?,
                comment_count: row.get(8)?,
                mylist_count: row.get(9)?,
                posted_at: row.get(10)?,
                thumbnail_url: row.get(11)?,
                video_path: row.get(12)?,
                is_short: row.get::<_, i64>(13)? != 0,
            })
        },
    )
    .optional()
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StoredMedia {
    pub video_path: Option<String>,
    pub resolution: Option<String>,
    pub duration_sec: i64,
}

pub fn get_stored_media(
    conn: &Connection,
    video_id: &str,
) -> rusqlite::Result<Option<StoredMedia>> {
    conn.query_row(
        "SELECT video_path, resolution, duration_sec FROM videos WHERE id = ?1",
        params![video_id],
        |row| {
            Ok(StoredMedia {
                video_path: row.get(0)?,
                resolution: row.get(1)?,
                duration_sec: row.get(2)?,
            })
        },
    )
    .optional()
}

pub fn is_downloaded(conn: &Connection, video_id: &str) -> bool {
    conn.query_row(
        "SELECT COUNT(*) > 0 FROM videos WHERE id = ?1 AND video_path IS NOT NULL",
        params![video_id],
        |row| row.get(0),
    )
    .unwrap_or(false)
}

pub fn delete_video(conn: &Connection, video_id: &str) -> rusqlite::Result<usize> {
    conn.execute("DELETE FROM videos WHERE id = ?1", params![video_id])
}

fn upsert_video_with_tx(
    tx: &rusqlite::Transaction<'_>,
    v: &VideoRecord,
    now: i64,
) -> Result<(), LibraryError> {
    tx.execute(
        "INSERT INTO videos \
            (id, title, description, uploader_id, uploader_name, uploader_type, category, \
             duration_sec, posted_at, view_count, comment_count, mylist_count, thumbnail_url, \
             status, status_checked_at, downloaded_at, video_path, raw_meta_json, resolution, is_short) \
         VALUES \
            (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, 'active', ?14, ?14, ?15, ?16, ?17, ?18) \
         ON CONFLICT(id) DO UPDATE SET \
            title = excluded.title, \
            description = excluded.description, \
            uploader_id = excluded.uploader_id, \
            uploader_name = excluded.uploader_name, \
            uploader_type = excluded.uploader_type, \
            category = excluded.category, \
            duration_sec = excluded.duration_sec, \
            posted_at = excluded.posted_at, \
            view_count = excluded.view_count, \
            comment_count = excluded.comment_count, \
            mylist_count = excluded.mylist_count, \
            thumbnail_url = excluded.thumbnail_url, \
            status = 'active', \
            status_checked_at = excluded.status_checked_at, \
            downloaded_at = COALESCE(videos.downloaded_at, excluded.downloaded_at), \
            video_path = excluded.video_path, \
            raw_meta_json = COALESCE(excluded.raw_meta_json, videos.raw_meta_json), \
            resolution = COALESCE(excluded.resolution, videos.resolution), \
            is_short = excluded.is_short",
        params![
            v.id,
            v.title,
            v.description,
            v.uploader_id,
            v.uploader_name,
            v.uploader_type,
            v.category,
            v.duration_sec,
            v.posted_at,
            v.view_count,
            v.comment_count,
            v.mylist_count,
            v.thumbnail_url,
            now,
            v.video_path,
            v.raw_meta_json,
            v.resolution,
            v.is_short as i64,
        ],
    )?;
    Ok(())
}

fn replace_tags_with_tx(
    tx: &rusqlite::Transaction<'_>,
    video_id: &str,
    source: &str,
    tags: &[TagRecord],
) -> Result<(), LibraryError> {
    tx.execute(
        "DELETE FROM tags WHERE video_id = ?1 AND source = ?2",
        params![video_id, source],
    )?;
    for tag in tags {
        tx.execute(
            "INSERT OR IGNORE INTO tags (video_id, name, is_locked, source) \
             VALUES (?1, ?2, ?3, ?4)",
            params![video_id, tag.name, tag.is_locked as i64, source],
        )?;
    }
    Ok(())
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use crate::library::schema::run_migrations;

    fn setup() -> Connection {
        let mut conn = Connection::open_in_memory().unwrap();
        run_migrations(&mut conn).unwrap();
        conn
    }

    fn sample_video() -> VideoRecord {
        VideoRecord {
            id: "sm9".into(),
            title: "テスト動画".into(),
            description: Some("desc".into()),
            uploader_id: Some("user/1".into()),
            uploader_name: Some("投稿者".into()),
            uploader_type: Some("user".into()),
            category: None,
            duration_sec: 320,
            posted_at: Some(1_700_000_000),
            view_count: Some(100),
            comment_count: Some(50),
            mylist_count: Some(5),
            thumbnail_url: Some("https://example.test/t.jpg".into()),
            video_path: Some("videos/sm9/video.mp4".into()),
            raw_meta_json: None,
            resolution: Some("1280x720".into()),
            is_short: false,
        }
    }

    fn sample_tags() -> Vec<TagRecord> {
        vec![
            TagRecord {
                name: "VOCALOID".into(),
                is_locked: true,
            },
            TagRecord {
                name: "初音ミク".into(),
                is_locked: false,
            },
        ]
    }

    fn sample_comments() -> Vec<CommentRecord> {
        vec![
            CommentRecord {
                no: 1,
                vpos_ms: 500,
                content: "wwww".into(),
                mail: Some("white".into()),
                user_hash: Some("u1".into()),
                is_owner: false,
                posted_at: Some(1_700_000_010),
            },
            CommentRecord {
                no: 2,
                vpos_ms: 1500,
                content: "弾幕薄いよ".into(),
                mail: Some("red big".into()),
                user_hash: Some("u2".into()),
                is_owner: false,
                posted_at: Some(1_700_000_011),
            },
        ]
    }

    #[test]
    fn ingest_without_comments_keeps_the_stored_comments_as_latest() {
        let mut conn = setup();
        let video = sample_video();
        let comments = sample_comments();
        let first = ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &video,
                tags: &[],
                comments: &comments,
            },
        )
        .unwrap();

        let kept = ingest_downloaded_without_comments(&mut conn, &video, &sample_tags()).unwrap();
        assert_eq!(kept, first);
        let list = snapshots::list_snapshots(&conn, "sm9").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].comment_count, comments.len() as i64);
    }

    #[test]
    fn ingest_without_comments_records_an_empty_snapshot_for_a_new_video() {
        let mut conn = setup();
        let snap = ingest_downloaded_without_comments(&mut conn, &sample_video(), &[]).unwrap();
        let list = snapshots::list_snapshots(&conn, "sm9").unwrap();
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].id, snap);
        assert_eq!(list[0].comment_count, 0);
        assert!(get_video(&conn, "sm9").unwrap().is_some());
    }

    #[test]
    fn ingest_downloaded_inserts_video_tags_and_initial_snapshot() {
        let mut conn = setup();
        let video = sample_video();
        let tags = sample_tags();
        let comments = sample_comments();

        let snap_id = ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &video,
                tags: &tags,
                comments: &comments,
            },
        )
        .unwrap();

        let stored = get_video(&conn, "sm9").unwrap().unwrap();
        assert_eq!(stored.title, "テスト動画");
        assert_eq!(stored.video_path.as_deref(), Some("videos/sm9/video.mp4"));

        let mut tag_names: Vec<String> = conn
            .prepare("SELECT name FROM tags WHERE video_id = 'sm9' ORDER BY name")
            .unwrap()
            .query_map([], |row| row.get::<_, String>(0))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        tag_names.sort();
        assert_eq!(
            tag_names,
            vec!["VOCALOID".to_string(), "初音ミク".to_string()]
        );

        let (is_initial, comment_count): (i64, i64) = conn
            .query_row(
                "SELECT is_initial, comment_count FROM comment_snapshots WHERE id = ?1",
                params![snap_id],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .unwrap();
        assert_eq!(is_initial, 1);
        assert_eq!(comment_count, 2);

        let count: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM comments WHERE snapshot_id = ?1",
                params![snap_id],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(count, 2);

        let fts_hits: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM comments_fts WHERE comments_fts MATCH '弾幕薄'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(fts_hits, 1);
    }

    #[test]
    fn ingest_twice_marks_only_first_as_initial() {
        let mut conn = setup();
        let v = sample_video();
        let t = sample_tags();
        let c = sample_comments();

        let s1 = ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &t,
                comments: &c,
            },
        )
        .unwrap();
        let s2 = ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &t,
                comments: &c,
            },
        )
        .unwrap();
        assert_ne!(s1, s2);

        let initials: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM comment_snapshots WHERE video_id = 'sm9' AND is_initial = 1",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(initials, 1);

        let snapshots: i64 = conn
            .query_row(
                "SELECT COUNT(*) FROM comment_snapshots WHERE video_id = 'sm9'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(snapshots, 2);
    }

    #[test]
    fn ingest_replaces_official_tags() {
        let mut conn = setup();
        let v = sample_video();
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &sample_tags(),
                comments: &[],
            },
        )
        .unwrap();
        conn.execute(
            "INSERT INTO tags (video_id, name, is_locked, source) VALUES ('sm9', 'マイタグ', 0, 'local')",
            [],
        ).unwrap();
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &[TagRecord {
                    name: "新タグ".into(),
                    is_locked: false,
                }],
                comments: &[],
            },
        )
        .unwrap();

        let names: Vec<(String, String)> = conn
            .prepare("SELECT name, source FROM tags WHERE video_id='sm9' ORDER BY source, name")
            .unwrap()
            .query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert_eq!(
            names,
            vec![
                ("マイタグ".to_string(), "local".to_string()),
                ("新タグ".to_string(), "official".to_string()),
            ]
        );
    }

    #[test]
    fn ingest_upserts_video_metadata() {
        let mut conn = setup();
        let mut v = sample_video();
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &[],
                comments: &[],
            },
        )
        .unwrap();

        v.title = "新タイトル".into();
        v.view_count = Some(99999);
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &[],
                comments: &[],
            },
        )
        .unwrap();

        let stored = get_video(&conn, "sm9").unwrap().unwrap();
        assert_eq!(stored.title, "新タイトル");
        assert_eq!(stored.view_count, Some(99999));
    }

    #[test]
    fn ingest_can_clear_video_path() {
        let mut conn = setup();
        let mut v = sample_video();
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &[],
                comments: &[],
            },
        )
        .unwrap();

        v.video_path = None;
        ingest_downloaded(
            &mut conn,
            &IngestPayload {
                video: &v,
                tags: &[],
                comments: &[],
            },
        )
        .unwrap();

        let stored = get_video(&conn, "sm9").unwrap().unwrap();
        assert_eq!(stored.video_path, None);
    }
}
