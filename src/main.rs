use chrono::{DateTime, Utc};
use feed_rs::model::Entry;
use feed_rs::parser;
use iced::futures::SinkExt;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::PathBuf;

use iced::{
    Element, Length, Point, Rectangle, Task, Theme,
    widget::{
        Id, button, column, container, image, mouse_area, pane_grid, row, rule, scrollable, space,
        stack, text, text_input,
    },
};

mod db;
mod menu;
mod tray;

const GITHUB_URL: &str = "https://github.com/mekanix/vesti";

fn main() -> iced::Result {
    iced::application(Vesti::new, Vesti::update, Vesti::view)
        .title("Vesti")
        .theme(|state: &Vesti| state.theme.clone())
        .subscription(Vesti::subscription)
        .exit_on_close_request(false)
        .run()
}

#[derive(Debug, Clone)]
struct Article {
    id: String,
    title: String,
    link: Option<String>,
    summary: Option<String>,
    content: Option<String>,
    published: Option<DateTime<Utc>>,
    read: bool,
}

impl From<Entry> for Article {
    fn from(entry: Entry) -> Self {
        let title = entry
            .title
            .map(|t| t.content)
            .unwrap_or_else(|| "Untitled".to_string());

        let link = entry.links.first().map(|l| l.href.clone());

        let summary = entry.summary.map(|s| s.content);

        let content = entry.content.and_then(|c| c.body).or_else(|| {
            entry
                .media
                .first()
                .and_then(|m| m.description.as_ref().map(|t| t.content.clone()))
        });

        let published = entry.published.or(entry.updated);

        Self {
            id: entry.id,
            title,
            link,
            summary,
            content,
            published,
            read: false,
        }
    }
}

#[derive(Debug, Clone)]
struct Feed {
    url: String,
    title: String,
    articles: Vec<Article>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SerializedFolder {
    name: String,
    subfolders: Vec<SerializedFolder>,
    feeds: Vec<SerializedFeed>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct SerializedFeed {
    url: String,
    title: String,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
struct PaneRatios {
    horizontal: f32,
    vertical: f32,
}

impl Default for PaneRatios {
    fn default() -> Self {
        Self {
            horizontal: 0.25,
            vertical: 0.5,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Config {
    root: SerializedFolder,
    #[serde(default)]
    pane_ratios: PaneRatios,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            root: SerializedFolder {
                name: String::new(),
                subfolders: Vec::new(),
                feeds: Vec::new(),
            },
            pane_ratios: PaneRatios::default(),
        }
    }
}

#[derive(Debug, Clone)]
struct Folder {
    name: String,
    subfolders: Vec<Folder>,
    feeds: Vec<Feed>,
}

impl Folder {
    fn new(name: impl Into<String>) -> Self {
        Self {
            name: name.into(),
            subfolders: Vec::new(),
            feeds: Vec::new(),
        }
    }

    fn find(&self, path: &[usize]) -> Option<&Folder> {
        if path.is_empty() {
            return Some(self);
        }
        self.subfolders
            .get(path[0])
            .and_then(|child| child.find(&path[1..]))
    }

    fn find_mut(&mut self, path: &[usize]) -> Option<&mut Folder> {
        if path.is_empty() {
            return Some(self);
        }
        self.subfolders
            .get_mut(path[0])
            .and_then(|child| child.find_mut(&path[1..]))
    }
}

impl From<&Folder> for SerializedFolder {
    fn from(folder: &Folder) -> Self {
        Self {
            name: folder.name.clone(),
            subfolders: folder.subfolders.iter().map(Self::from).collect(),
            feeds: folder.feeds.iter().map(SerializedFeed::from).collect(),
        }
    }
}

impl From<&Feed> for SerializedFeed {
    fn from(feed: &Feed) -> Self {
        Self {
            url: feed.url.clone(),
            title: feed.title.clone(),
        }
    }
}

impl From<SerializedFolder> for Folder {
    fn from(folder: SerializedFolder) -> Self {
        Self {
            name: folder.name,
            subfolders: folder.subfolders.into_iter().map(Self::from).collect(),
            feeds: folder.feeds.into_iter().map(Feed::from).collect(),
        }
    }
}

impl From<SerializedFeed> for Feed {
    fn from(feed: SerializedFeed) -> Self {
        Self {
            url: feed.url,
            title: feed.title,
            articles: Vec::new(),
        }
    }
}

fn folder_id(path: &[usize]) -> Id {
    if path.is_empty() {
        Id::new("root")
    } else {
        Id::from(format!(
            "folder_{}",
            path.iter()
                .map(|i| i.to_string())
                .collect::<Vec<_>>()
                .join("_")
        ))
    }
}

fn collect_folder_ids(folder: &Folder, path: &[usize], ids: &mut HashMap<Id, Vec<usize>>) {
    ids.insert(folder_id(path), path.to_vec());
    for (index, child) in folder.subfolders.iter().enumerate() {
        let mut child_path = path.to_vec();
        child_path.push(index);
        collect_folder_ids(child, &child_path, ids);
    }
}

fn id_to_path(id: &Id, ids: &HashMap<Id, Vec<usize>>) -> Option<Vec<usize>> {
    ids.get(id).cloned()
}

fn compute_drop_action(
    root: &Folder,
    source: &[usize],
    zones: &[(Id, Rectangle)],
    point: Point,
) -> Option<DropAction> {
    let mut id_map: HashMap<Id, Vec<usize>> = HashMap::new();
    collect_folder_ids(root, &[], &mut id_map);

    let mut folder_zones: Vec<(Vec<usize>, Rectangle)> = zones
        .iter()
        .filter_map(|(id, rect)| id_to_path(id, &id_map).map(|path| (path, *rect)))
        .collect();

    let source_rect = folder_zones
        .iter()
        .find(|(path, _)| path == source)
        .map(|(_, rect)| *rect);

    folder_zones.retain(|(path, _)| !path.starts_with(source));

    folder_zones.sort_by_key(|(path, _)| path.len());
    let target = folder_zones
        .into_iter()
        .rev()
        .find(|(_, rect)| rect.contains(point));

    match target {
        Some((target_path, _rect)) if target_path.is_empty() => {
            if let Some(src_rect) = source_rect
                && src_rect.contains(point)
            {
                return None;
            }
            Some(DropAction::ToRoot)
        }
        Some((target_path, rect)) => {
            let relative_y = point.y - rect.y;
            let third = rect.height / 3.0;
            if relative_y < third {
                Some(DropAction::Before(target_path))
            } else if relative_y > 2.0 * third {
                Some(DropAction::After(target_path))
            } else {
                Some(DropAction::Into(target_path))
            }
        }
        None => {
            if let Some(src_rect) = source_rect
                && src_rect.contains(point)
            {
                return None;
            }
            Some(DropAction::ToRoot)
        }
    }
}

fn move_folder(
    root: &mut Folder,
    source: &[usize],
    action: DropAction,
) -> Result<Vec<usize>, String> {
    if source.is_empty() {
        return Err("Cannot move root".to_string());
    }

    let source_parent_path = &source[..source.len() - 1];
    let source_index = source[source.len() - 1];

    let source_folder = {
        let parent = root
            .find_mut(source_parent_path)
            .ok_or("Source parent not found")?;
        if source_index >= parent.subfolders.len() {
            return Err("Source index out of bounds".to_string());
        }
        parent.subfolders.remove(source_index)
    };

    let (target_parent_path, mut target_index) = match action {
        DropAction::Into(target) => (target, 0),
        DropAction::Before(target) => {
            let parent = target[..target.len() - 1].to_vec();
            let index = target[target.len() - 1];
            (parent, index)
        }
        DropAction::After(target) => {
            let parent = target[..target.len() - 1].to_vec();
            let index = target[target.len() - 1] + 1;
            (parent, index)
        }
        DropAction::ToRoot => (Vec::new(), root.subfolders.len()),
    };

    if target_parent_path.as_slice() == source_parent_path && source_index < target_index {
        target_index -= 1;
    }

    let parent = if target_parent_path.is_empty() {
        root
    } else {
        root.find_mut(&target_parent_path)
            .ok_or("Target parent not found")?
    };

    if target_index > parent.subfolders.len() {
        target_index = parent.subfolders.len();
    }

    parent.subfolders.insert(target_index, source_folder);

    let mut new_path = target_parent_path.to_vec();
    new_path.push(target_index);
    Ok(new_path)
}

fn collect_unread_articles(folder: &Folder, articles: &mut Vec<Article>) {
    for feed in &folder.feeds {
        for article in &feed.articles {
            if !article.read {
                articles.push(article.clone());
            }
        }
    }
    for subfolder in &folder.subfolders {
        collect_unread_articles(subfolder, articles);
    }
}

fn count_unread_in_folder(folder: &Folder, count: &mut usize) {
    for feed in &folder.feeds {
        *count += feed.articles.iter().filter(|a| !a.read).count();
    }
    for subfolder in &folder.subfolders {
        count_unread_in_folder(subfolder, count);
    }
}

fn mark_article_read_in_folder(folder: &mut Folder, entry_id: &str) -> bool {
    for feed in &mut folder.feeds {
        if let Some(article) = feed.articles.iter_mut().find(|a| a.id == entry_id) {
            article.read = true;
            return true;
        }
    }
    for subfolder in &mut folder.subfolders {
        if mark_article_read_in_folder(subfolder, entry_id) {
            return true;
        }
    }
    false
}

fn config_path() -> Option<PathBuf> {
    dirs::config_dir().map(|dir| dir.join("vesti").join("config.json"))
}

fn load_config() -> Option<Config> {
    let path = config_path()?;
    let data = std::fs::read_to_string(&path).ok()?;
    serde_json::from_str(&data).ok()
}

fn save_config(config: &Config) -> Result<(), String> {
    let path = config_path().ok_or("Could not determine config directory")?;
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|e| format!("Failed to create config dir: {e}"))?;
    }
    let data = serde_json::to_string_pretty(config)
        .map_err(|e| format!("Failed to serialize config: {e}"))?;
    std::fs::write(&path, data).map_err(|e| format!("Failed to write config: {e}"))?;
    Ok(())
}

fn extract_pane_ratios(state: &pane_grid::State<PaneKind>) -> PaneRatios {
    let mut ratios = PaneRatios::default();

    if let pane_grid::Node::Split {
        axis: pane_grid::Axis::Vertical,
        ratio,
        b,
        ..
    } = state.layout()
    {
        ratios.horizontal = *ratio;
        if let pane_grid::Node::Split {
            axis: pane_grid::Axis::Horizontal,
            ratio,
            ..
        } = b.as_ref()
        {
            ratios.vertical = *ratio;
        }
    }

    ratios
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum PaneKind {
    Folder,
    Articles,
    Detail,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum MenuKind {
    File,
    View,
    Help,
}

#[derive(Debug, Clone)]
enum MenuAction {
    AddFolder,
    AddFeed,
    Quit,
    ToggleTheme,
    About,
}

#[derive(Debug, Clone)]
enum Modal {
    About,
    AddFolder { name: String },
    AddFeed { url: String },
}

#[derive(Debug, Clone)]
enum Message {
    FeedAdded(Result<Feed, String>),
    SelectFolder(Vec<usize>),
    SelectFeed(Vec<usize>, usize),
    SelectArticle(usize),
    SelectUnread,
    DeselectAll,
    FolderDropped(Vec<usize>, Point),
    FolderDropZones(Vec<usize>, Point, Vec<(Id, Rectangle)>),
    ImageFetched(String, Result<Vec<u8>, String>),
    RefreshSelected,
    OpenArticleLink,
    OpenGitHub,
    PaneResized(pane_grid::ResizeEvent),
    ToggleMenu(MenuKind),
    MenuAction(MenuAction),
    CloseModal,
    ModalInputChanged(String),
    ConfirmModal,
    WindowOpened(iced::window::Id),
    WindowCloseRequested(iced::window::Id),
    TrayToggleRequested,
    TrayShowRequested,
    TrayQuitRequested,
    WindowModeGot(iced::window::Mode),
    CheckMinimized,
    WindowMinimized(Option<bool>),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum DropAction {
    Into(Vec<usize>),
    Before(Vec<usize>),
    After(Vec<usize>),
    ToRoot,
}

struct Vesti {
    root: Folder,
    selected_folder: Vec<usize>,
    selected_feed: Option<(Vec<usize>, usize)>,
    selected_article: Option<usize>,
    expanded_folders: HashSet<Vec<usize>>,
    status: String,
    open_menu: Option<MenuKind>,
    theme: Theme,
    modal: Option<Modal>,
    pane_state: pane_grid::State<PaneKind>,
    image_cache: HashMap<String, Vec<u8>>,
    unread_active: bool,
    unread_feed: Feed,
    main_window_id: Option<iced::window::Id>,
    window_hidden_to_tray: bool,
}

impl Vesti {
    fn new() -> (Self, Task<Message>) {
        let config = load_config().unwrap_or_default();
        if let Err(error) = db::run_migrations() {
            eprintln!("Failed to run database migrations: {error}");
        }
        let mut root = Folder::from(config.root);
        if let Err(error) = db::load_all_feed_data(&mut root) {
            eprintln!("Failed to load feed data: {error}");
        }

        let initial_unread_count = {
            let mut count = 0;
            count_unread_in_folder(&root, &mut count);
            count as u32
        };
        tray::set_unread_count(initial_unread_count);
        tray::init_tray();

        let pane_state = pane_grid::State::with_configuration(pane_grid::Configuration::Split {
            axis: pane_grid::Axis::Vertical,
            ratio: config.pane_ratios.horizontal,
            a: Box::new(pane_grid::Configuration::Pane(PaneKind::Folder)),
            b: Box::new(pane_grid::Configuration::Split {
                axis: pane_grid::Axis::Horizontal,
                ratio: config.pane_ratios.vertical,
                a: Box::new(pane_grid::Configuration::Pane(PaneKind::Articles)),
                b: Box::new(pane_grid::Configuration::Pane(PaneKind::Detail)),
            }),
        });

        (
            Self {
                root,
                selected_folder: Vec::new(),
                selected_feed: None,
                selected_article: None,
                expanded_folders: HashSet::new(),
                status: "Welcome to Vesti. Use the File menu to add folders and feeds.".to_string(),
                open_menu: None,
                theme: Theme::Dark,
                modal: None,
                pane_state,
                image_cache: HashMap::new(),
                unread_active: false,
                unread_feed: Feed {
                    url: "unread://".to_string(),
                    title: "Unread".to_string(),
                    articles: Vec::new(),
                },
                main_window_id: None,
                window_hidden_to_tray: false,
            },
            Task::none(),
        )
    }

    fn update(&mut self, message: Message) -> Task<Message> {
        match message {
            Message::FeedAdded(result) => match result {
                Ok(feed) => {
                    self.status = format!(
                        "Loaded {} articles from {}",
                        feed.articles.len(),
                        feed.title
                    );

                    if self.selected_folder.is_empty() {
                        self.status = "Select a folder before adding a feed.".to_string();
                    } else if let Some(folder) = self.root.find_mut(&self.selected_folder) {
                        if let Err(error) = db::save_feed(&feed) {
                            eprintln!("Failed to save feed data: {error}");
                        }

                        if let Some(index) = folder.feeds.iter().position(|f| f.url == feed.url) {
                            folder.feeds[index] = feed;
                        } else {
                            folder.feeds.push(feed);
                        }
                        self.selected_feed = Some((
                            self.selected_folder.clone(),
                            folder.feeds.len().saturating_sub(1),
                        ));
                        self.selected_article = None;
                        self.refresh_unread_feed();
                        self.persist();
                    }
                    self.update_tray_count();
                    Task::none()
                }
                Err(error) => {
                    self.status = error;
                    Task::none()
                }
            },
            Message::SelectFolder(path) => {
                self.mark_current_article_read();
                self.unread_active = false;
                self.selected_folder = path.clone();
                self.selected_feed = None;
                self.selected_article = None;
                if self.expanded_folders.contains(&path) {
                    self.expanded_folders.remove(&path);
                } else {
                    self.expanded_folders.insert(path);
                }
                Task::none()
            }
            Message::SelectFeed(path, index) => {
                self.mark_current_article_read();
                self.unread_active = false;
                self.selected_feed = Some((path, index));
                self.selected_article = None;
                Task::none()
            }
            Message::SelectArticle(index) => {
                self.mark_current_article_read();
                self.selected_article = Some(index);
                if let Some(article) = self.current_article()
                    && let Some(url) = extract_image_url(article)
                    && !self.image_cache.contains_key(&url)
                {
                    return Task::perform(fetch_image(url.clone()), move |result| {
                        Message::ImageFetched(url.clone(), result)
                    });
                }
                Task::none()
            }
            Message::SelectUnread => {
                self.mark_current_article_read();
                self.unread_active = true;
                self.selected_folder = Vec::new();
                self.selected_feed = None;
                self.selected_article = None;
                self.refresh_unread_feed();
                Task::none()
            }
            Message::DeselectAll => {
                self.mark_current_article_read();
                self.unread_active = false;
                self.selected_folder = Vec::new();
                self.selected_feed = None;
                self.selected_article = None;
                Task::none()
            }
            Message::FolderDropped(source, point) => iced_drop::zones_on_point(
                move |zones| Message::FolderDropZones(source.clone(), point, zones),
                point,
                None,
                None,
            ),
            Message::FolderDropZones(source, point, zones) => {
                match compute_drop_action(&self.root, &source, &zones, point) {
                    Some(action) => match move_folder(&mut self.root, &source, action) {
                        Ok(new_path) => {
                            self.selected_folder = new_path.clone();
                            self.selected_feed = None;
                            self.selected_article = None;
                            self.expanded_folders.clear();
                            self.expanded_folders.insert(new_path);
                            self.persist();
                        }
                        Err(error) => {
                            self.status = format!("Failed to move folder: {error}");
                        }
                    },
                    None => {
                        self.status = "Folder drag cancelled".to_string();
                    }
                }
                Task::none()
            }
            Message::ImageFetched(url, result) => {
                match result {
                    Ok(bytes) => {
                        self.image_cache.insert(url, bytes);
                    }
                    Err(error) => {
                        self.status = format!("Failed to fetch image: {error}");
                    }
                }
                Task::none()
            }
            Message::RefreshSelected => {
                if self.unread_active {
                    self.status = "Refresh is not available in Unread view.".to_string();
                    return Task::none();
                }
                if let Some((path, index)) = &self.selected_feed {
                    let url = self
                        .root
                        .find(path)
                        .and_then(|folder| folder.feeds.get(*index))
                        .map(|feed| feed.url.clone());

                    if let Some(url) = url {
                        self.status = format!("Refreshing {url}...");
                        return Task::perform(fetch_feed(url), Message::FeedAdded);
                    }
                }
                Task::none()
            }
            Message::OpenArticleLink => {
                self.open_menu = None;
                if let Some(article) = self.current_article()
                    && let Some(link) = &article.link
                    && let Err(error) = open::that(link)
                {
                    self.status = format!("Could not open link: {error}");
                }
                Task::none()
            }
            Message::OpenGitHub => {
                if let Err(error) = open::that(GITHUB_URL) {
                    self.status = format!("Could not open link: {error}");
                }
                Task::none()
            }
            Message::PaneResized(event) => {
                self.pane_state.resize(event.split, event.ratio);
                self.persist();
                Task::none()
            }
            Message::ToggleMenu(kind) => {
                if self.open_menu == Some(kind) {
                    self.open_menu = None;
                } else {
                    self.open_menu = Some(kind);
                }
                Task::none()
            }
            Message::MenuAction(action) => {
                self.open_menu = None;
                match action {
                    MenuAction::AddFolder => {
                        self.modal = Some(Modal::AddFolder {
                            name: String::new(),
                        });
                        Task::none()
                    }
                    MenuAction::AddFeed => {
                        self.modal = Some(Modal::AddFeed { url: String::new() });
                        Task::none()
                    }
                    MenuAction::Quit => iced::exit(),
                    MenuAction::ToggleTheme => {
                        self.theme = match self.theme {
                            Theme::Dark => Theme::Light,
                            _ => Theme::Dark,
                        };
                        Task::none()
                    }
                    MenuAction::About => {
                        self.modal = Some(Modal::About);
                        Task::none()
                    }
                }
            }
            Message::CloseModal => {
                self.modal = None;
                Task::none()
            }
            Message::ModalInputChanged(value) => {
                match &mut self.modal {
                    Some(Modal::AddFolder { name }) => *name = value,
                    Some(Modal::AddFeed { url }) => *url = value,
                    Some(Modal::About) | None => {}
                }
                Task::none()
            }
            Message::ConfirmModal => {
                let result = match &self.modal {
                    Some(Modal::AddFolder { name }) => {
                        let name = name.trim();
                        if name.is_empty() {
                            self.status = "Folder name cannot be empty.".to_string();
                            None
                        } else {
                            if let Some(folder) = self.root.find_mut(&self.selected_folder) {
                                folder.subfolders.push(Folder::new(name));
                                self.expanded_folders.insert(self.selected_folder.clone());
                                self.status = format!("Added folder '{name}'.");
                                self.persist();
                            }
                            Some(())
                        }
                    }
                    Some(Modal::AddFeed { url }) => {
                        let url = url.trim().to_string();
                        if url.is_empty() {
                            self.status = "Please enter a feed URL.".to_string();
                            None
                        } else if self.selected_folder.is_empty() {
                            self.status = "Root folder cannot contain feeds. Select or create a folder first.".to_string();
                            None
                        } else {
                            self.status = format!("Fetching {url}...");
                            self.expanded_folders.insert(self.selected_folder.clone());
                            return Task::perform(fetch_feed(url), Message::FeedAdded);
                        }
                    }
                    Some(Modal::About) | None => None,
                };

                if result.is_some() {
                    self.modal = None;
                }
                Task::none()
            }
            Message::WindowOpened(id) => {
                self.main_window_id = Some(id);
                self.window_hidden_to_tray = false;
                Task::none()
            }
            Message::WindowCloseRequested(id) => {
                self.main_window_id = Some(id);
                self.window_hidden_to_tray = true;
                iced::window::set_mode(id, iced::window::Mode::Hidden)
            }
            Message::TrayToggleRequested => {
                if let Some(id) = self.main_window_id {
                    iced::window::mode(id).map(Message::WindowModeGot)
                } else {
                    Task::none()
                }
            }
            Message::TrayShowRequested => {
                if let Some(id) = self.main_window_id {
                    self.window_hidden_to_tray = false;
                    Task::batch([
                        iced::window::set_mode(id, iced::window::Mode::Windowed),
                        iced::window::gain_focus(id),
                    ])
                } else {
                    Task::none()
                }
            }
            Message::TrayQuitRequested => iced::exit(),
            Message::WindowModeGot(mode) => {
                if let Some(id) = self.main_window_id {
                    if mode == iced::window::Mode::Hidden || self.window_hidden_to_tray {
                        self.window_hidden_to_tray = false;
                        Task::batch([
                            iced::window::set_mode(id, iced::window::Mode::Windowed),
                            iced::window::gain_focus(id),
                        ])
                    } else {
                        self.window_hidden_to_tray = true;
                        iced::window::set_mode(id, iced::window::Mode::Hidden)
                    }
                } else {
                    Task::none()
                }
            }
            Message::CheckMinimized => {
                if let Some(id) = self.main_window_id
                    && !self.window_hidden_to_tray
                {
                    return iced::window::is_minimized(id).map(Message::WindowMinimized);
                }
                Task::none()
            }
            Message::WindowMinimized(minimized) => {
                if minimized == Some(true)
                    && let Some(id) = self.main_window_id
                {
                    self.window_hidden_to_tray = true;
                    return iced::window::set_mode(id, iced::window::Mode::Hidden);
                }
                Task::none()
            }
        }
    }

    fn subscription(&self) -> iced::Subscription<Message> {
        let close_sub = iced::window::close_requests().map(Message::WindowCloseRequested);
        let open_sub = iced::window::open_events().map(Message::WindowOpened);
        let tray_sub = iced::Subscription::run(Self::tray_event_stream);
        let minimize_sub = iced::time::every(std::time::Duration::from_millis(200))
            .map(|_| Message::CheckMinimized);

        iced::Subscription::batch([close_sub, open_sub, tray_sub, minimize_sub])
    }

    fn tray_event_stream() -> impl iced::futures::Stream<Item = Message> {
        iced::stream::channel(
            64,
            |mut output: iced::futures::channel::mpsc::Sender<Message>| async move {
                loop {
                    while let Some(event) = crate::tray::try_recv_event() {
                        let msg = match event {
                            crate::tray::TrayEvent::Toggle => Message::TrayToggleRequested,
                            crate::tray::TrayEvent::Show => Message::TrayShowRequested,
                            crate::tray::TrayEvent::Quit => Message::TrayQuitRequested,
                        };
                        let _ = output.send(msg).await;
                    }
                    tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                }
            },
        )
    }

    fn view(&self) -> Element<'_, Message> {
        let menu = self.menu_bar();
        let dropdown = self.menu_dropdown();
        let panes = pane_grid(&self.pane_state, |_pane, kind, _is_maximized| {
            let content: Element<'_, Message> = match kind {
                PaneKind::Folder => container(self.folder_tree())
                    .padding(12)
                    .style(pane_background)
                    .height(Length::Fill)
                    .into(),
                PaneKind::Articles => container(self.article_list())
                    .style(pane_background)
                    .height(Length::Fill)
                    .into(),
                PaneKind::Detail => container(self.article_detail())
                    .style(pane_background)
                    .height(Length::Fill)
                    .into(),
            };
            pane_grid::Content::new(content)
        })
        .on_resize(10, Message::PaneResized)
        .spacing(4)
        .height(Length::Fill);

        let panes = container(panes)
            .style(|theme: &Theme| {
                let palette = theme.extended_palette();
                container::Style {
                    background: Some(palette.background.weak.color.into()),
                    ..container::Style::default()
                }
            })
            .height(Length::Fill);

        let main = container(
            column![
                menu,
                dropdown,
                panes,
                rule::horizontal(1),
                text(&self.status).size(12),
            ]
            .spacing(8),
        )
        .padding(8)
        .height(Length::Fill);

        if self.modal.is_some() {
            stack![main, self.modal_overlay()].into()
        } else {
            main.into()
        }
    }

    fn modal_overlay(&self) -> Element<'_, Message> {
        let card = match &self.modal {
            Some(modal) => self.modal_card(modal),
            None => return column![].into(),
        };

        container(card)
            .center(Length::Fill)
            .width(Length::Fill)
            .height(Length::Fill)
            .style(|_theme: &Theme| container::Style {
                background: Some(iced::Color::from_rgba(0.0, 0.0, 0.0, 0.5).into()),
                ..container::Style::default()
            })
            .into()
    }

    fn modal_card(&self, modal: &Modal) -> Element<'_, Message> {
        match modal {
            Modal::About => {
                let version = env!("CARGO_PKG_VERSION");
                container(
                    column![
                        text("About Vesti").size(20),
                        text(format!("Version {version}")).size(13),
                        button(text(GITHUB_URL).size(11).wrapping(text::Wrapping::Word))
                            .on_press(Message::OpenGitHub)
                            .style(button::text)
                            .padding(0),
                        button("Close")
                            .on_press(Message::CloseModal)
                            .style(button::secondary),
                    ]
                    .spacing(12)
                    .align_x(iced::Alignment::Center),
                )
                .padding(24)
                .style(modal_card_style)
                .into()
            }
            Modal::AddFolder { name } => container(
                column![
                    text("Add Folder").size(18),
                    text_input("Folder name", name)
                        .on_input(Message::ModalInputChanged)
                        .on_submit(Message::ConfirmModal)
                        .width(Length::Fill),
                    row![
                        button("Cancel")
                            .on_press(Message::CloseModal)
                            .style(button::secondary),
                        button("Add").on_press(Message::ConfirmModal),
                    ]
                    .spacing(8),
                ]
                .spacing(12)
                .width(Length::Fixed(280.0)),
            )
            .padding(24)
            .style(modal_card_style)
            .into(),
            Modal::AddFeed { url } => container(
                column![
                    text("Add Feed").size(18),
                    text_input("https://example.com/feed.xml", url)
                        .on_input(Message::ModalInputChanged)
                        .on_submit(Message::ConfirmModal)
                        .width(Length::Fill),
                    row![
                        button("Cancel")
                            .on_press(Message::CloseModal)
                            .style(button::secondary),
                        button("Add").on_press(Message::ConfirmModal),
                    ]
                    .spacing(8),
                ]
                .spacing(12)
                .width(Length::Fixed(320.0)),
            )
            .padding(24)
            .style(modal_card_style)
            .into(),
        }
    }

    fn menu_bar(&self) -> Element<'_, Message> {
        menu::menu_bar(vec![
            menu::menu_button("File", Message::ToggleMenu(MenuKind::File)),
            menu::menu_button("View", Message::ToggleMenu(MenuKind::View)),
            menu::menu_button("Help", Message::ToggleMenu(MenuKind::Help)),
        ])
    }

    fn menu_dropdown(&self) -> Element<'_, Message> {
        let kind = match self.open_menu {
            Some(kind) => kind,
            None => return column![].into(),
        };

        let items: Vec<Element<'_, Message>> = match kind {
            MenuKind::File => vec![
                menu::menu_item("Add Folder", Message::MenuAction(MenuAction::AddFolder)),
                menu::menu_item_maybe(
                    "Add Feed",
                    if self.selected_folder.is_empty() {
                        None
                    } else {
                        Some(Message::MenuAction(MenuAction::AddFeed))
                    },
                ),
                menu::menu_item("Quit", Message::MenuAction(MenuAction::Quit)),
            ],
            MenuKind::View => vec![menu::menu_item(
                match self.theme {
                    Theme::Dark => "Light theme",
                    _ => "Dark theme",
                },
                Message::MenuAction(MenuAction::ToggleTheme),
            )],
            MenuKind::Help => vec![menu::menu_item(
                "About",
                Message::MenuAction(MenuAction::About),
            )],
        };

        menu::menu_panel(items)
    }

    fn folder_tree(&self) -> Element<'_, Message> {
        let mut items = column![].spacing(4);

        let unread_count = self.count_unread_articles();
        let unread_label = if unread_count > 0 {
            format!("Unread ({unread_count})")
        } else {
            "Unread".to_string()
        };
        let unread_btn = button(text(unread_label).wrapping(text::Wrapping::Word))
            .on_press(Message::SelectUnread)
            .width(Length::Fill);
        let unread_btn = if self.unread_active {
            unread_btn.style(button::primary)
        } else {
            unread_btn.style(button::text)
        };
        items = items.push(unread_btn);

        for (index, subfolder) in self.root.subfolders.iter().enumerate() {
            items = items.push(self.folder_node(subfolder, vec![index]));
        }

        let root_zone = container(items)
            .id(folder_id(&[]))
            .width(Length::Fill)
            .height(Length::Fill);

        mouse_area(
            scrollable(root_zone)
                .width(Length::Fill)
                .height(Length::Fill),
        )
        .on_press(Message::DeselectAll)
        .into()
    }

    fn count_unread_articles(&self) -> usize {
        let mut count = 0;
        count_unread_in_folder(&self.root, &mut count);
        count
    }

    fn folder_node<'a>(&'a self, folder: &'a Folder, path: Vec<usize>) -> Element<'a, Message> {
        let mut items = column![].spacing(4);
        let depth = path.len().saturating_sub(1);
        let is_selected = self.selected_folder == path;
        let is_expanded = self.expanded_folders.contains(&path);
        let prefix = if is_expanded { "▾" } else { "▸" };
        let folder_label = format!("{} {}", prefix, &folder.name);

        let drop_zone = container(text(folder_label).wrapping(text::Wrapping::Word))
            .id(folder_id(&path))
            .width(Length::Fill)
            .padding(iced::Padding::from([4, 8]))
            .style(move |theme: &Theme| folder_row_style(theme, is_selected));

        let drop_path = path.clone();
        let draggable = iced_drop::droppable(drop_zone)
            .on_press(Message::SelectFolder(path.clone()))
            .on_drop(move |point, _rect| Message::FolderDropped(drop_path.clone(), point))
            .drag_overlay(true);

        items = items.push(
            row![
                space::Space::new().width(Length::Fixed((depth * 16) as f32)),
                draggable
            ]
            .spacing(4),
        );

        if is_expanded {
            for (index, subfolder) in folder.subfolders.iter().enumerate() {
                let mut child_path = path.clone();
                child_path.push(index);
                items = items.push(self.folder_node(subfolder, child_path));
            }

            for (index, feed) in folder.feeds.iter().enumerate() {
                let is_selected = self
                    .selected_feed
                    .as_ref()
                    .map(|(p, i)| p == &path && *i == index)
                    .unwrap_or(false);
                let feed_label = format!("• {}", &feed.title);

                let btn = button(text(feed_label).wrapping(text::Wrapping::Word))
                    .on_press(Message::SelectFeed(path.clone(), index))
                    .width(Length::Fill);
                let btn = if is_selected {
                    btn.style(button::primary)
                } else {
                    btn.style(button::text)
                };

                items = items.push(
                    row![
                        space::Space::new().width(Length::Fixed(((depth + 1) * 16) as f32)),
                        btn
                    ]
                    .spacing(4),
                );
            }
        }

        items.into()
    }

    fn article_list(&self) -> Element<'_, Message> {
        let feed = match self.current_feed() {
            Some(feed) => feed,
            None => {
                return container(
                    text("Select a feed to see articles.")
                        .style(text::secondary)
                        .size(14),
                )
                .center(Length::Fill)
                .width(Length::Fill)
                .into();
            }
        };

        let header = if self.unread_active {
            row![text(&feed.title).size(18)]
        } else {
            row![
                text(&feed.title).size(18),
                button("Refresh").on_press(Message::RefreshSelected),
            ]
        }
        .spacing(12)
        .align_y(iced::Alignment::Center);

        let mut list = column![header].spacing(8);

        for (index, article) in feed.articles.iter().enumerate() {
            let is_selected = self.selected_article == Some(index);
            let date = article
                .published
                .map(|d| d.format("%Y-%m-%d %H:%M").to_string())
                .unwrap_or_default();

            let row_content = column![
                text(&article.title),
                text(date).size(11).style(text::secondary),
            ]
            .spacing(2);

            let btn = button(row_content)
                .on_press(Message::SelectArticle(index))
                .width(Length::Fill);

            let btn = if is_selected {
                btn.style(button::primary)
            } else {
                btn.style(button::text)
            };

            list = list.push(btn);
        }

        scrollable(list)
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn article_detail(&self) -> Element<'_, Message> {
        let article = match self.current_article() {
            Some(article) => article,
            None => {
                return container(text("Select an article to read it.").style(text::secondary))
                    .center(Length::Fill)
                    .width(Length::Fill)
                    .into();
            }
        };

        let date = article
            .published
            .map(|d| d.to_rfc2822())
            .unwrap_or_default();

        let mut content = column![
            text(&article.title).size(22),
            text(date).size(12).style(text::secondary),
        ]
        .spacing(8);

        if let Some(link) = &article.link {
            content = content.push(
                button(text(link).size(11).wrapping(text::Wrapping::Word))
                    .on_press(Message::OpenArticleLink)
                    .style(button::text)
                    .padding(0),
            );
        }

        if let Some(body) = article.content.as_deref().or(article.summary.as_deref()) {
            content = content.push(rule::horizontal(1));

            if let Some(url) = extract_image_url(article) {
                if let Some(bytes) = self.image_cache.get(&url) {
                    content = content.push(
                        image(image::Handle::from_bytes(bytes.clone()))
                            .width(Length::Fill)
                            .content_fit(iced::ContentFit::Contain),
                    );
                } else {
                    content = content.push(text("Loading image…").size(11).style(text::secondary));
                }
            }

            let stripped = html2text(body);
            content = content.push(text(stripped).size(13).wrapping(text::Wrapping::Word));
        }

        scrollable(container(content).padding(12).width(Length::Fill))
            .width(Length::Fill)
            .height(Length::Fill)
            .into()
    }

    fn current_feed(&self) -> Option<&Feed> {
        if self.unread_active {
            return Some(&self.unread_feed);
        }
        let (path, index) = self.selected_feed.as_ref()?;
        self.root.find(path)?.feeds.get(*index)
    }

    fn current_article(&self) -> Option<&Article> {
        let feed = self.current_feed()?;
        self.selected_article.and_then(|i| feed.articles.get(i))
    }

    fn refresh_unread_feed(&mut self) {
        let mut articles = Vec::new();
        collect_unread_articles(&self.root, &mut articles);
        articles.sort_by_key(|article| std::cmp::Reverse(article.published));
        self.unread_feed.articles = articles;
        self.update_tray_count();
    }

    fn update_tray_count(&self) {
        let count = self.count_unread_articles() as u32;
        tray::set_unread_count(count);
    }

    fn mark_article_read(&mut self, entry_id: &str) {
        if mark_article_read_in_folder(&mut self.root, entry_id) {
            if self.unread_active {
                self.refresh_unread_feed();
            } else {
                self.update_tray_count();
            }
            if let Err(error) = db::mark_article_read(entry_id) {
                eprintln!("Failed to mark article as read: {error}");
            }
        }
    }

    fn mark_current_article_read(&mut self) {
        if let Some(id) = self.current_article().map(|article| article.id.clone()) {
            self.mark_article_read(&id);
        }
    }

    fn persist(&self) {
        let config = Config {
            root: SerializedFolder::from(&self.root),
            pane_ratios: extract_pane_ratios(&self.pane_state),
        };
        if let Err(error) = save_config(&config) {
            eprintln!("Failed to save settings: {error}");
        }
    }
}

fn folder_row_style(theme: &Theme, selected: bool) -> container::Style {
    let palette = theme.extended_palette();
    if selected {
        container::Style {
            background: Some(palette.primary.base.color.into()),
            text_color: Some(palette.primary.base.text),
            ..container::Style::default()
        }
    } else {
        container::Style::default()
    }
}

fn pane_background(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        ..container::Style::default()
    }
}

fn modal_card_style(theme: &Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.base.color.into()),
        border: iced::Border::default().rounded(8.0),
        ..container::Style::default()
    }
}

fn extract_image_url(article: &Article) -> Option<String> {
    let html = article.content.as_deref().or(article.summary.as_deref())?;
    let img_start = html.find("<img").or_else(|| html.find("<IMG"))?;
    let after_img = &html[img_start..];
    let src_start = after_img.find("src=").or_else(|| after_img.find("SRC="))?;
    let after_src = &after_img[src_start + 4..];
    let quote = after_src.chars().next()?;
    if quote != '"' && quote != '\'' {
        return None;
    }
    let end = after_src[1..].find(quote)? + 1;
    Some(after_src[1..end].to_string())
}

async fn fetch_image(url: String) -> Result<Vec<u8>, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:126.0) Gecko/20100101 Firefox/126.0")
        .timeout(std::time::Duration::from_secs(30))
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let response = client
        .get(&url)
        .send()
        .await
        .map_err(|e| format!("Request failed: {e}"))?;

    let status = response.status();
    if !status.is_success() {
        return Err(format!("Server returned {status}"));
    }

    response
        .bytes()
        .await
        .map(|bytes| bytes.to_vec())
        .map_err(|e| format!("Failed to read response body: {e}"))
}

async fn fetch_feed(url: String) -> Result<Feed, String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (X11; Linux x86_64; rv:126.0) Gecko/20100101 Firefox/126.0")
        .timeout(std::time::Duration::from_secs(30))
        .gzip(true)
        .brotli(true)
        .deflate(true)
        .build()
        .map_err(|e| format!("Failed to build HTTP client: {e}"))?;

    let request = || {
        client
            .get(&url)
            .header(
                "Accept",
                "text/html,application/xhtml+xml,application/xml;q=0.9,*/*;q=0.8",
            )
            .header("Accept-Language", "en-US,en;q=0.5")
            .header("Accept-Encoding", "gzip, deflate, br")
            .header("DNT", "1")
            .header("Connection", "keep-alive")
            .header("Upgrade-Insecure-Requests", "1")
            .header("Sec-Fetch-Dest", "document")
            .header("Sec-Fetch-Mode", "navigate")
            .header("Sec-Fetch-Site", "none")
            .header("Sec-Fetch-User", "?1")
    };

    let mut last_error = String::new();
    for attempt in 0..3 {
        if attempt > 0 {
            let delay = 2_u64.pow(attempt - 1);
            tokio::time::sleep(std::time::Duration::from_secs(delay)).await;
        }

        let response = match request().send().await {
            Ok(response) => response,
            Err(e) => {
                last_error = format!("Request failed: {e}");
                continue;
            }
        };

        let status = response.status();
        if status == 429 {
            let retry_after = response
                .headers()
                .get("retry-after")
                .and_then(|v| v.to_str().ok())
                .unwrap_or("unknown");
            last_error = format!(
                "Server returned 429 Too Many Requests (retry-after: {retry_after}). Some sites (like Reddit) aggressively rate-limit public RSS feeds. Try again in a moment, or use a different feed source."
            );
            continue;
        }

        if !status.is_success() {
            return Err(format!("Server returned {status}"));
        }

        let content_type = response
            .headers()
            .get("content-type")
            .and_then(|v| v.to_str().ok())
            .unwrap_or("unknown")
            .to_lowercase();

        let body = match response.bytes().await {
            Ok(body) => body,
            Err(e) => {
                last_error = format!("Failed to read response: {e}");
                continue;
            }
        };

        if body.is_empty() {
            last_error = "Server returned an empty response.".to_string();
            continue;
        }

        let starts_with_html = body.starts_with(b"<!DOCTYPE")
            || body.starts_with(b"<!doctype")
            || body.starts_with(b"<html")
            || body.starts_with(b"<HTML");

        if content_type.contains("text/html") || starts_with_html {
            let preview = String::from_utf8_lossy(&body[..body.len().min(200)]);
            return Err(format!(
                "Server returned HTML instead of a feed. Try a different URL or check if the site blocks RSS clients.\nPreview: {preview}"
            ));
        }

        let parsed = parser::parse(body.as_ref()).map_err(|e| format!("Parse error: {e}"))?;

        let title = parsed
            .title
            .map(|t| t.content)
            .unwrap_or_else(|| "Untitled Feed".to_string());

        let articles: Vec<Article> = parsed.entries.into_iter().map(Article::from).collect();

        return Ok(Feed {
            url,
            title,
            articles,
        });
    }

    Err(last_error)
}

fn html2text(html: &str) -> String {
    html2text::from_read(html.as_bytes(), 1000)
        .unwrap_or_else(|_| html.to_string())
        .lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_image_url_from_summary() {
        let article = Article {
            id: "1".to_string(),
            title: "Test".to_string(),
            link: None,
            summary: Some(
                r#"<img src="https://example.com/comic.png" title="Hover" alt="Alt" />"#
                    .to_string(),
            ),
            content: None,
            published: None,
            read: false,
        };
        assert_eq!(
            extract_image_url(&article),
            Some("https://example.com/comic.png".to_string())
        );
    }

    #[test]
    fn test_extract_image_url_from_content() {
        let article = Article {
            id: "2".to_string(),
            title: "Test".to_string(),
            link: None,
            summary: None,
            content: Some(r#"<IMG SRC='https://example.com/pic.jpg'>"#.to_string()),
            published: None,
            read: false,
        };
        assert_eq!(
            extract_image_url(&article),
            Some("https://example.com/pic.jpg".to_string())
        );
    }

    #[test]
    fn test_extract_image_url_missing() {
        let article = Article {
            id: "3".to_string(),
            title: "Test".to_string(),
            link: None,
            summary: Some("<p>No images here</p>".to_string()),
            content: None,
            published: None,
            read: false,
        };
        assert_eq!(extract_image_url(&article), None);
    }
}

#[cfg(test)]
mod folder_tests {
    use super::*;

    #[test]
    fn test_move_folder_to_root() {
        let mut root = Folder::new("root");
        let mut child1 = Folder::new("child1");
        child1.subfolders.push(Folder::new("grandchild"));
        root.subfolders.push(child1);
        root.subfolders.push(Folder::new("child2"));

        let new_path = move_folder(&mut root, &[0, 0], DropAction::ToRoot).unwrap();
        assert_eq!(new_path, vec![2]);
        assert_eq!(root.subfolders[0].name, "child1");
        assert_eq!(root.subfolders[1].name, "child2");
        assert_eq!(root.subfolders[2].name, "grandchild");
    }

    #[test]
    fn test_move_folder_into_another() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));
        let mut child2 = Folder::new("child2");
        child2.subfolders.push(Folder::new("grandchild"));
        root.subfolders.push(child2);

        let new_path = move_folder(&mut root, &[1, 0], DropAction::Into(vec![0])).unwrap();
        assert_eq!(new_path, vec![0, 0]);
        assert!(root.subfolders[1].subfolders.is_empty());
        assert_eq!(root.subfolders[0].subfolders[0].name, "grandchild");
    }

    #[test]
    fn test_move_folder_before() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));
        root.subfolders.push(Folder::new("child2"));
        root.subfolders.push(Folder::new("child3"));

        let new_path = move_folder(&mut root, &[2], DropAction::Before(vec![1])).unwrap();
        assert_eq!(new_path, vec![1]);
        assert_eq!(root.subfolders[0].name, "child1");
        assert_eq!(root.subfolders[1].name, "child3");
        assert_eq!(root.subfolders[2].name, "child2");
    }

    #[test]
    fn test_move_folder_after() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));
        root.subfolders.push(Folder::new("child2"));
        root.subfolders.push(Folder::new("child3"));

        let new_path = move_folder(&mut root, &[0], DropAction::After(vec![2])).unwrap();
        assert_eq!(new_path, vec![2]);
        assert_eq!(root.subfolders[0].name, "child2");
        assert_eq!(root.subfolders[1].name, "child3");
        assert_eq!(root.subfolders[2].name, "child1");
    }

    #[test]
    fn test_cannot_move_root() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));

        assert!(move_folder(&mut root, &[], DropAction::ToRoot).is_err());
    }

    #[test]
    fn test_compute_drop_action_to_root() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));
        root.subfolders.push(Folder::new("child2"));

        let zones = vec![
            (
                folder_id(&[]),
                Rectangle::new(Point::new(0.0, 0.0), iced::Size::new(100.0, 100.0)),
            ),
            (
                folder_id(&[0]),
                Rectangle::new(Point::new(0.0, 0.0), iced::Size::new(100.0, 30.0)),
            ),
        ];

        // Drop in empty root area below child1
        let action = compute_drop_action(&root, &[0], &zones, Point::new(10.0, 80.0));
        assert!(matches!(action, Some(DropAction::ToRoot)));
    }

    #[test]
    fn test_compute_drop_action_cancel_on_self() {
        let mut root = Folder::new("root");
        root.subfolders.push(Folder::new("child1"));

        let zones = vec![
            (
                folder_id(&[]),
                Rectangle::new(Point::new(0.0, 0.0), iced::Size::new(100.0, 100.0)),
            ),
            (
                folder_id(&[0]),
                Rectangle::new(Point::new(0.0, 0.0), iced::Size::new(100.0, 30.0)),
            ),
        ];

        // Drop onto itself
        let action = compute_drop_action(&root, &[0], &zones, Point::new(10.0, 10.0));
        assert_eq!(action, None);
    }
}
