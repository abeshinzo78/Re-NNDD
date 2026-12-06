#![allow(clippy::unwrap_used, clippy::expect_used, clippy::panic)]

use std::sync::Arc;

use nndd_next_lib::api::auth::SessionStore;
use nndd_next_lib::api::thumbnail::{ThumbResolution, ThumbnailResolver};

const THUMBINFO: &str = "https://ext.nicovideo.jp";
const NVAPI: &str = "https://nvapi.nicovideo.jp";
const WATCH: &str = "https://www.nicovideo.jp";
const CDN: &str = "https://nicovideo.cdn.nimg.jp";
const UNREACHABLE: &str = "http://127.0.0.1:9";
const UA: &str = "Mozilla/5.0 (X11; Linux x86_64) AppleWebKit/537.36 \
    (KHTML, like Gecko) Chrome/130.0.0.0 Safari/537.36";

fn guest() -> Arc<SessionStore> {
    Arc::new(SessionStore::empty())
}

fn logged_in_session() -> Option<Arc<SessionStore>> {
    let raw = std::env::var("NNDD_TEST_COOKIE").ok()?;
    let store = SessionStore::empty();
    store.set(raw);
    if !store.is_set() {
        return None;
    }
    Some(Arc::new(store))
}

fn resolver(thumbinfo: &str, session: Arc<SessionStore>) -> ThumbnailResolver {
    ThumbnailResolver::with_bases(thumbinfo, NVAPI, WATCH, CDN, session).unwrap()
}

fn found(resolution: ThumbResolution) -> String {
    match resolution {
        ThumbResolution::Found(url) => url,
        other => panic!("expected a thumbnail, got {other:?}"),
    }
}

async fn sensitive_video_id() -> Option<String> {
    let http = reqwest::Client::builder().user_agent(UA).build().unwrap();
    let body: serde_json::Value = http
        .get("https://www.nicovideo.jp/ranking/genre/e9uj2uks?term=24h&responseType=json")
        .header("Accept", "text/html,application/xhtml+xml")
        .send()
        .await
        .unwrap()
        .json()
        .await
        .unwrap();
    body.pointer("/data/response/$getTeibanRanking/data/items")?
        .as_array()?
        .iter()
        .find(|item| {
            item.get("requireSensitiveMasking")
                .and_then(serde_json::Value::as_bool)
                == Some(true)
        })
        .and_then(|item| item.get("id")?.as_str().map(String::from))
}

#[tokio::test]
#[ignore = "外部ネットワーク (nicovideo.jp) が要る"]
async fn thumbinfo_answers_existing_videos_and_settles_missing_ones() {
    let r = resolver(THUMBINFO, guest());
    assert_eq!(
        found(r.resolve("sm9").await),
        "https://nicovideo.cdn.nimg.jp/thumbnails/9/9"
    );
    let so = found(r.resolve("so30413239").await);
    assert!(so.contains("/thumbnails/32537080/"), "{so}");
    assert_eq!(r.resolve("sm10000").await, ThumbResolution::NotFound);
    assert_eq!(r.resolve("sm999999999").await, ThumbResolution::NotFound);
}

#[tokio::test]
#[ignore = "外部ネットワーク (nicovideo.jp) が要る"]
async fn guest_falls_back_to_the_watch_api_without_thumbinfo() {
    let r = resolver(UNREACHABLE, guest());
    assert_eq!(
        found(r.resolve("sm9").await),
        "https://nicovideo.cdn.nimg.jp/thumbnails/9/9"
    );
    let so = found(r.resolve("so30413239").await);
    assert!(so.contains("/thumbnails/32537080/"), "{so}");
    assert_eq!(r.resolve("sm10000").await, ThumbResolution::Unresolved);
}

#[tokio::test]
#[ignore = "外部ネットワーク (nicovideo.jp) が要る"]
async fn sensitive_videos_resolve_through_thumbinfo_for_guests() {
    let Some(id) = sensitive_video_id().await else {
        eprintln!("ランキングにセンシティブな動画が無いためスキップ");
        return;
    };
    let url = found(resolver(THUMBINFO, guest()).resolve(&id).await);
    assert!(
        url.starts_with("https://nicovideo.cdn.nimg.jp/thumbnails/"),
        "{id}: {url}"
    );
    assert_eq!(
        resolver(UNREACHABLE, guest()).resolve(&id).await,
        ThumbResolution::Unresolved,
        "{id}"
    );
}

#[tokio::test]
#[ignore = "外部ネットワーク + NNDD_TEST_COOKIE が要る"]
async fn logged_in_watch_v4_covers_sensitive_videos_without_thumbinfo() {
    let Some(session) = logged_in_session() else {
        eprintln!("NNDD_TEST_COOKIE 未設定のためスキップ");
        return;
    };
    let Some(id) = sensitive_video_id().await else {
        eprintln!("ランキングにセンシティブな動画が無いためスキップ");
        return;
    };
    let url = found(resolver(UNREACHABLE, session).resolve(&id).await);
    assert!(
        url.starts_with("https://nicovideo.cdn.nimg.jp/thumbnails/"),
        "{id}: {url}"
    );
}
