//! Suite d'un journal JSONL : seules les lignes entières ajoutées depuis la dernière fois.

use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use rustix::fs::OFlags;
use serde_json::Value;

use crate::util::open_regular;

#[derive(Debug)]
pub struct Tail {
    path: PathBuf,
    offset: u64,
    stamp: Option<(u64, SystemTime)>,
}

impl Tail {
    pub fn new(path: PathBuf) -> Self {
        Self { path, offset: 0, stamp: None }
    }

    pub fn path(&self) -> &Path {
        &self.path
    }

    /// Lignes nouvelles. Une ligne illisible est ignorée, une ligne inachevée attend.
    pub fn read(&mut self) -> Vec<Value> {
        let Ok(metadata) = std::fs::metadata(&self.path) else { return Vec::new() };
        let stamp = metadata.modified().ok().map(|modified| (metadata.len(), modified));
        if stamp.is_some() && stamp == self.stamp {
            return Vec::new();
        }
        let Ok(Some(mut file)) = open_regular(&self.path, OFlags::empty()) else {
            return Vec::new();
        };
        if metadata.len() < self.offset {
            self.offset = 0;
        }
        let mut data = Vec::new();
        if file.seek(SeekFrom::Start(self.offset)).is_err() || file.read_to_end(&mut data).is_err()
        {
            return Vec::new();
        }
        self.stamp = stamp;
        let Some(end) = data.iter().rposition(|byte| *byte == b'\n') else { return Vec::new() };
        self.offset += end as u64 + 1;
        let lines = data[..end].split(|byte| *byte == b'\n');
        lines.filter_map(|line| serde_json::from_slice(line).ok()).collect()
    }
}
