DROP TABLE IF EXISTS articles;
DROP TABLE IF EXISTS feeds;

CREATE TABLE feeds (
    url TEXT PRIMARY KEY,
    title TEXT NOT NULL DEFAULT ''
);

CREATE TABLE articles (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    feed_url TEXT NOT NULL REFERENCES feeds(url) ON DELETE CASCADE,
    entry_id TEXT NOT NULL,
    title TEXT NOT NULL DEFAULT '',
    link TEXT,
    summary TEXT,
    content TEXT,
    published_at TIMESTAMP,
    UNIQUE(feed_url, entry_id)
);

CREATE INDEX idx_articles_feed ON articles(feed_url);
CREATE INDEX idx_articles_published ON articles(published_at);
