use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Mutex;

use serde::{Deserialize, Serialize};

const HISTORY_LIMIT: usize = 400;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Entry {
    pub id: u64,
    pub url: String,
    #[serde(default)]
    pub title: String,
    #[serde(default)]
    pub host: String,
    pub ts: u64,
}

#[derive(Debug, Serialize, Deserialize)]
struct BookmarkFile {
    #[serde(default)]
    bookmarks: Vec<Entry>,
}

#[derive(Debug, Serialize, Deserialize)]
struct HistoryFile {
    #[serde(default)]
    history: Vec<Entry>,
}

pub struct Store {
    dir: PathBuf,
    history: Mutex<Vec<Entry>>,
    bookmarks: Mutex<Vec<Entry>>,
    next_id: AtomicU64,
}

impl Store {
    pub fn load(dir: PathBuf) -> Self {
        std::fs::create_dir_all(&dir).ok();
        let history = read_json::<HistoryFile>(&dir.join("history.json"))
            .map(|f| f.history)
            .unwrap_or_default();
        let bookmarks = read_json::<BookmarkFile>(&dir.join("bookmarks.json"))
            .map(|f| f.bookmarks)
            .unwrap_or_default();
        let next_id = history
            .iter()
            .chain(bookmarks.iter())
            .map(|e| e.id)
            .max()
            .unwrap_or(0)
            + 1;
        Self {
            dir,
            history: Mutex::new(history),
            bookmarks: Mutex::new(bookmarks),
            next_id: AtomicU64::new(next_id),
        }
    }

    fn id(&self) -> u64 {
        self.next_id.fetch_add(1, Ordering::Relaxed)
    }

    pub fn history(&self) -> Vec<Entry> {
        self.history.lock().unwrap().clone()
    }

    pub fn bookmarks(&self) -> Vec<Entry> {
        self.bookmarks.lock().unwrap().clone()
    }

    pub fn add_history(&self, url: String, title: String) {
        let host = host_of(&url);
        let entry = Entry {
            id: self.id(),
            url,
            title,
            host,
            ts: now_ms(),
        };
        {
            let mut history = self.history.lock().unwrap();
            history.retain(|e| e.url != entry.url);
            history.insert(0, entry);
            history.truncate(HISTORY_LIMIT);
        }
        self.persist_history();
    }

    pub fn clear_history(&self) {
        self.history.lock().unwrap().clear();
        self.persist_history();
    }

    pub fn remove_history(&self, id: u64) {
        self.history.lock().unwrap().retain(|e| e.id != id);
        self.persist_history();
    }

    pub fn add_bookmark(&self, url: String, title: String) -> Entry {
        let entry = Entry {
            id: self.id(),
            host: host_of(&url),
            url,
            title,
            ts: now_ms(),
        };
        {
            let mut bookmarks = self.bookmarks.lock().unwrap();
            bookmarks.retain(|e| e.url != entry.url);
            bookmarks.insert(0, entry.clone());
        }
        self.persist_bookmarks();
        entry
    }

    pub fn remove_bookmark(&self, id: u64) {
        self.bookmarks.lock().unwrap().retain(|e| e.id != id);
        self.persist_bookmarks();
    }

    fn persist_history(&self) {
        let snapshot = HistoryFile {
            history: self.history.lock().unwrap().clone(),
        };
        write_json(&self.dir.join("history.json"), &snapshot);
    }

    fn persist_bookmarks(&self) {
        let snapshot = BookmarkFile {
            bookmarks: self.bookmarks.lock().unwrap().clone(),
        };
        write_json(&self.dir.join("bookmarks.json"), &snapshot);
    }
}

fn host_of(url: &str) -> String {
    url::Url::parse(url)
        .ok()
        .and_then(|u| u.host_str().map(|h| h.trim_start_matches("www.").to_string()))
        .unwrap_or_default()
}

fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_millis() as u64)
        .unwrap_or(0)
}

fn read_json<T: for<'de> Deserialize<'de>>(path: &PathBuf) -> Option<T> {
    let data = std::fs::read_to_string(path).ok()?;
    serde_json::from_str(&data).ok()
}

fn write_json<T: Serialize>(path: &PathBuf, value: &T) {
    let Ok(data) = serde_json::to_string_pretty(value) else {
        return;
    };
    let tmp = path.with_extension("json.tmp");
    if std::fs::write(&tmp, data).is_ok() {
        std::fs::rename(&tmp, path).ok();
    }
}
