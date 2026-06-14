diesel::table! {
    feeds (url) {
        url -> Text,
        title -> Text,
    }
}

diesel::table! {
    articles (id) {
        id -> Integer,
        feed_url -> Text,
        entry_id -> Text,
        title -> Text,
        link -> Nullable<Text>,
        summary -> Nullable<Text>,
        content -> Nullable<Text>,
        published_at -> Nullable<Timestamp>,
        read -> Bool,
    }
}
