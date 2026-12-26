//! Parcours des journaux et reprise de lecture à l'octet près.

use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Seek, SeekFrom};
use std::os::unix::fs::MetadataExt;
use std::path::{Path, PathBuf};

use jiff::Timestamp;
use jiff::tz::TimeZone;
use relay_protocol::tools::ToolId;
use serde::{Deserialize, Serialize};
use serde_json::Value;

use super::{FileData, claude, codex};
use crate::accounts::AccountRef;
use crate::util;

/// Au-delà, la ligne est sautée : la mémoire reste bornée quoi que contienne le journal.
const MAX_LINE: usize = 16 * 1024 * 1024;
const TAIL: u64 = 128;
const MAX_DEPTH: u32 = 8;

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub(super) struct Cursor {
    inode: u64,
    size: u64,
    pub(super) mtime_ms: i64,
    /// Fin de la dernière ligne complète lue.
    offset: u64,
    /// Empreinte des octets qui précèdent `offset`, pour repérer une réécriture sur place.
    tail: String,
}

impl Cursor {
    /// Fait relire le fichier depuis le début, en gardant son âge.
    pub(super) fn rewound(&self) -> Self {
        Self { mtime_ms: self.mtime_ms, ..Self::default() }
    }
}

/// Les fichiers `.jsonl` d'un compte. Les liens symboliques internes ne sont pas suivis.
pub(crate) fn journals(account: &AccountRef) -> Vec<PathBuf> {
    let root = account.config_dir.join(match account.tool {
        ToolId::Claude => "projects",
        ToolId::Codex => "sessions",
    });
    let mut found = Vec::new();
    walk(&root, 0, &mut found);
    found.sort();
    found
}

fn walk(dir: &Path, depth: u32, found: &mut Vec<PathBuf>) {
    let Ok(entries) = std::fs::read_dir(dir) else { return };
    for entry in entries.flatten() {
        let Ok(kind) = entry.file_type() else { continue };
        let path = entry.path();
        if kind.is_dir() && depth < MAX_DEPTH {
            walk(&path, depth + 1, found);
        } else if kind.is_file() && path.extension().is_some_and(|ext| ext == "jsonl") {
            found.push(path);
        }
    }
}

fn tail_hash(file: &mut File, offset: u64) -> io::Result<String> {
    let start = offset.saturating_sub(TAIL);
    file.seek(SeekFrom::Start(start))?;
    let mut bytes = Vec::new();
    file.take(offset - start).read_to_end(&mut bytes)?;
    Ok(util::sha256_hex(&bytes))
}

/// Lit la suite d'un journal. `None` s'il n'a pas bougé ou s'il est trop ancien.
pub(super) fn read(
    path: &Path,
    tool: ToolId,
    prior: Option<&Cursor>,
    data: Option<&FileData>,
    cutoff_ms: i64,
    tz: &TimeZone,
) -> io::Result<Option<(Cursor, FileData)>> {
    let meta = std::fs::metadata(path)?;
    let mtime_ms = meta.modified().map(util::to_ms)?;
    if mtime_ms < cutoff_ms {
        return Ok(None);
    }
    let (inode, size) = (meta.ino(), meta.len());
    if prior.is_some_and(|p| p.inode == inode && p.size == size && p.mtime_ms == mtime_ms) {
        return Ok(None);
    }

    let mut file = File::open(path)?;
    let resume = match prior {
        Some(p) if p.inode == inode && size >= p.size => {
            (tail_hash(&mut file, p.offset)? == p.tail).then_some(p.offset)
        }
        _ => None,
    };
    // Fichier tronqué ou remplacé : ses anciens agrégats sont oubliés.
    let mut data = resume.and(data).cloned().unwrap_or_default();
    let mut offset = resume.unwrap_or(0);

    file.seek(SeekFrom::Start(offset))?;
    let mut reader = BufReader::with_capacity(256 * 1024, file);
    let mut line = Vec::new();
    while let Some((length, complete)) = next_line(&mut reader, &mut line)? {
        if !complete {
            break;
        }
        offset += length;
        // Recherche de texte avant l'analyse JSON : la plupart des lignes ne servent à rien.
        let Ok(text) = std::str::from_utf8(&line) else { continue };
        match tool {
            ToolId::Claude if claude::relevant(text) => {
                if let Ok(value) = serde_json::from_str::<Value>(text) {
                    claude::apply(&mut data, &value, tz);
                }
            }
            ToolId::Codex if codex::relevant(text) => {
                if let Ok(value) = serde_json::from_str::<Value>(text) {
                    codex::apply(&mut data, &value, tz);
                }
            }
            _ => {}
        }
    }
    if data.conversation_id.is_none() {
        data.conversation_id = path.file_stem().and_then(|s| s.to_str()).map(str::to_owned);
    }

    let mut file = reader.into_inner();
    let tail = tail_hash(&mut file, offset)?;
    Ok(Some((Cursor { inode, size, mtime_ms, offset, tail }, data)))
}

/// Lit une ligne : sa longueur totale et si elle est terminée. Une ligne trop longue est consommée
/// sans être gardée.
pub(crate) fn next_line(
    reader: &mut impl BufRead,
    line: &mut Vec<u8>,
) -> io::Result<Option<(u64, bool)>> {
    line.clear();
    line.shrink_to(1024 * 1024);
    let mut length = 0_u64;
    let mut oversized = false;
    loop {
        let buffer = reader.fill_buf()?;
        if buffer.is_empty() {
            return Ok((length > 0).then_some((length, false)));
        }
        let end = buffer.iter().position(|byte| *byte == b'\n');
        let used = end.map_or(buffer.len(), |index| index + 1);
        oversized |= line.len() + used > MAX_LINE;
        if oversized {
            line.clear();
        } else {
            line.extend_from_slice(&buffer[..used]);
        }
        reader.consume(used);
        length += used as u64;
        if end.is_some() {
            return Ok(Some((length, true)));
        }
    }
}

/// L'heure d'une ligne et son jour au fuseau du VPS.
pub(super) fn moment(value: &Value, tz: &TimeZone) -> Option<(i64, String)> {
    let at: Timestamp = value.get("timestamp")?.as_str()?.parse().ok()?;
    Some((at.as_millisecond(), at.to_zoned_datetime(tz.clone()).date().to_string()))
}

/// Un compteur facultatif : absent vaut zéro, d'un autre type rend la mesure illisible.
pub(super) fn optional_count(object: &Value, key: &str) -> Option<u64> {
    match object.get(key) {
        None | Some(Value::Null) => Some(0),
        Some(value) => value.as_u64(),
    }
}
