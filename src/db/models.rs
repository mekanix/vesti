use chrono::NaiveDateTime;
use diesel::prelude::*;

#[derive(Queryable, Insertable, Identifiable, Debug, Clone)]
#[diesel(table_name = crate::db::schema::feeds)]
#[diesel(primary_key(url))]
pub struct DbFeed {
    pub url: String,
    pub title: String,
}

#[derive(Insertable, Debug, Clone)]
#[diesel(table_name = crate::db::schema::feeds)]
pub struct NewDbFeed {
    pub url: String,
    pub title: String,
}

#[derive(Queryable, Insertable, Identifiable, Debug, Clone)]
#[diesel(table_name = crate::db::schema::articles)]
pub struct DbArticle {
    pub id: i32,
    pub feed_url: String,
    pub entry_id: String,
    pub title: String,
    pub link: Option<String>,
    pub summary: Option<String>,
    pub content: Option<String>,
    pub published_at: Option<NaiveDateTime>,
    pub read: bool,
}

#[derive(Insertable, Debug, Clone)]
#[diesel(table_name = crate::db::schema::articles)]
pub struct NewDbArticle {
    pub feed_url: String,
    pub entry_id: String,
    pub title: String,
    pub link: Option<String>,
    pub summary: Option<String>,
    pub content: Option<String>,
    pub published_at: Option<NaiveDateTime>,
    pub read: bool,
}
