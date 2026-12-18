use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchQuery {
    pub q: String,
    pub targets: Vec<SearchTarget>,
    #[serde(default)]
    pub fields: Vec<SearchField>,
    #[serde(default)]
    pub filters: Vec<FilterClause>,
    #[serde(
        default,
        rename = "jsonFilter",
        skip_serializing_if = "Option::is_none"
    )]
    pub json_filter: Option<JsonFilter>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sort: Option<SortSpec>,
    #[serde(default)]
    pub offset: u32,
    #[serde(default = "default_limit")]
    pub limit: u32,
    #[serde(default = "default_context")]
    pub context: String,
}

fn default_limit() -> u32 {
    10
}

fn default_context() -> String {
    format!("Re:NNDD/{}", env!("CARGO_PKG_VERSION"))
}

impl SearchQuery {
    pub fn new(q: impl Into<String>, targets: Vec<SearchTarget>) -> Self {
        Self {
            q: q.into(),
            targets,
            fields: Vec::new(),
            filters: Vec::new(),
            json_filter: None,
            sort: None,
            offset: 0,
            limit: default_limit(),
            context: default_context(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchTarget {
    Title,
    Description,
    Tags,
    TagsExact,
}

impl SearchTarget {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Title => "title",
            Self::Description => "description",
            Self::Tags => "tags",
            Self::TagsExact => "tagsExact",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum SearchField {
    ContentId,
    Title,
    Description,
    UserId,
    ChannelId,
    ViewCounter,
    MylistCounter,
    LikeCounter,
    LengthSeconds,
    ThumbnailUrl,
    StartTime,
    LastResBody,
    CommentCounter,
    LastCommentTime,
    CategoryTags,
    Tags,
    TagsExact,
    Genre,
    GenreKeyword,
    ContentType,
}

impl SearchField {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::ContentId => "contentId",
            Self::Title => "title",
            Self::Description => "description",
            Self::UserId => "userId",
            Self::ChannelId => "channelId",
            Self::ViewCounter => "viewCounter",
            Self::MylistCounter => "mylistCounter",
            Self::LikeCounter => "likeCounter",
            Self::LengthSeconds => "lengthSeconds",
            Self::ThumbnailUrl => "thumbnailUrl",
            Self::StartTime => "startTime",
            Self::LastResBody => "lastResBody",
            Self::CommentCounter => "commentCounter",
            Self::LastCommentTime => "lastCommentTime",
            Self::CategoryTags => "categoryTags",
            Self::Tags => "tags",
            Self::TagsExact => "tagsExact",
            Self::Genre => "genre",
            Self::GenreKeyword => "genre.keyword",
            Self::ContentType => "contentType",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum FilterOp {
    Eq,
    Gt,
    Gte,
    Lt,
    Lte,
}

impl FilterOp {
    pub const fn as_key(self) -> &'static str {
        match self {
            Self::Eq => "0",
            Self::Gt => "gt",
            Self::Gte => "gte",
            Self::Lt => "lt",
            Self::Lte => "lte",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FilterClause {
    pub field: SearchField,
    pub op: FilterOp,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "lowercase")]
pub enum JsonFilter {
    Equal { field: SearchField, value: String },
    And { filters: Vec<JsonFilter> },
    Or { filters: Vec<JsonFilter> },
}

impl JsonFilter {
    pub fn to_api_value(&self) -> serde_json::Value {
        match self {
            Self::Equal { field, value } => serde_json::json!({
                "type": "equal",
                "field": field.as_str(),
                "value": value,
            }),
            Self::And { filters } => Self::group("and", filters),
            Self::Or { filters } => Self::group("or", filters),
        }
    }

    fn group(kind: &str, filters: &[JsonFilter]) -> serde_json::Value {
        serde_json::json!({
            "type": kind,
            "filters": filters.iter().map(Self::to_api_value).collect::<Vec<_>>(),
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum SortDirection {
    Asc,
    Desc,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SortSpec {
    pub field: SearchField,
    pub direction: SortDirection,
}

impl SortSpec {
    pub fn to_param(&self) -> String {
        let prefix = match self.direction {
            SortDirection::Asc => '+',
            SortDirection::Desc => '-',
        };
        format!("{prefix}{}", self.field.as_str())
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchResponse {
    pub meta: SearchMeta,
    pub data: Vec<SearchHit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SearchMeta {
    pub status: u16,
    #[serde(
        default,
        rename = "totalCount",
        skip_serializing_if = "Option::is_none"
    )]
    pub total_count: Option<u64>,
    pub id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_code: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SearchHit {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub title: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub user_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channel_id: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub view_counter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mylist_counter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub like_counter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub length_seconds: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub thumbnail_url: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub start_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_res_body: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub comment_counter: Option<i64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub last_comment_time: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub category_tags: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tags: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub genre: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub content_type: Option<String>,
}
