use std::path::PathBuf;

use chrono::{DateTime, Utc};
use diesel::prelude::*;
use diesel::sqlite::SqliteConnection;
use diesel_migrations::{EmbeddedMigrations, MigrationHarness, embed_migrations};

use crate::db::models::{DbArticle, DbFeed, NewDbArticle, NewDbFeed};
use crate::db::schema::{articles, feeds};
use crate::{Article, Feed};

pub mod models;
pub mod schema;

pub const MIGRATIONS: EmbeddedMigrations = embed_migrations!("migrations");

fn db_path() -> PathBuf {
    dirs::cache_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("vesti")
        .join("data.db")
}

pub fn establish_connection() -> SqliteConnection {
    let path = db_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    SqliteConnection::establish(path.to_str().expect("Invalid db path"))
        .expect("Failed to connect to SQLite database")
}

pub fn run_migrations() -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = establish_connection();
    conn.run_pending_migrations(MIGRATIONS)
        .map_err(|e| format!("Migration failed: {e}"))?;
    Ok(())
}

fn to_naive(datetime: Option<DateTime<Utc>>) -> Option<chrono::NaiveDateTime> {
    datetime.map(|dt| dt.naive_utc())
}

fn from_naive(datetime: Option<chrono::NaiveDateTime>) -> Option<DateTime<Utc>> {
    datetime.map(|dt| DateTime::from_naive_utc_and_offset(dt, Utc))
}

pub fn save_feed(feed: &Feed) -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = establish_connection();

    let db_feed = NewDbFeed {
        url: feed.url.clone(),
        title: feed.title.clone(),
    };

    diesel::replace_into(feeds::table)
        .values(&db_feed)
        .execute(&mut conn)?;

    let existing_read: std::collections::HashMap<String, bool> = articles::table
        .filter(articles::feed_url.eq(&feed.url))
        .select((articles::entry_id, articles::read))
        .load::<(String, bool)>(&mut conn)?
        .into_iter()
        .collect();

    diesel::delete(articles::table.filter(articles::feed_url.eq(&feed.url))).execute(&mut conn)?;

    let db_articles: Vec<NewDbArticle> = feed
        .articles
        .iter()
        .map(|article| NewDbArticle {
            feed_url: feed.url.clone(),
            entry_id: article.id.clone(),
            title: article.title.clone(),
            link: article.link.clone(),
            summary: article.summary.clone(),
            content: article.content.clone(),
            published_at: to_naive(article.published),
            read: *existing_read.get(&article.id).unwrap_or(&false),
        })
        .collect();

    if !db_articles.is_empty() {
        diesel::insert_into(articles::table)
            .values(&db_articles)
            .execute(&mut conn)?;
    }

    Ok(())
}

pub fn load_feed_data(feed: &mut Feed) -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = establish_connection();

    if let Some(db_feed) = feeds::table
        .filter(feeds::url.eq(&feed.url))
        .first::<DbFeed>(&mut conn)
        .optional()?
    {
        feed.title = db_feed.title;
    }

    let db_articles: Vec<DbArticle> = articles::table
        .filter(articles::feed_url.eq(&feed.url))
        .order(articles::published_at.desc())
        .load(&mut conn)?;

    feed.articles = db_articles
        .into_iter()
        .map(|db| Article {
            id: db.entry_id,
            title: db.title,
            link: db.link,
            summary: db.summary,
            content: db.content,
            published: from_naive(db.published_at),
            read: db.read,
        })
        .collect();

    Ok(())
}

pub fn mark_article_read(entry_id: &str) -> Result<(), Box<dyn std::error::Error>> {
    let mut conn = establish_connection();

    diesel::update(articles::table.filter(articles::entry_id.eq(entry_id)))
        .set(articles::read.eq(true))
        .execute(&mut conn)?;

    Ok(())
}

pub fn load_all_feed_data(root: &mut crate::Folder) -> Result<(), Box<dyn std::error::Error>> {
    fn load_folder(folder: &mut crate::Folder) -> Result<(), Box<dyn std::error::Error>> {
        for feed in &mut folder.feeds {
            load_feed_data(feed)?;
        }
        for subfolder in &mut folder.subfolders {
            load_folder(subfolder)?;
        }
        Ok(())
    }

    load_folder(root)
}
