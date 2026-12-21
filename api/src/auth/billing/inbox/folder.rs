use super::*;
use std::collections::BTreeSet;
use std::path::Path;
#[cfg(unix)]
use {
    rustix::fs::{CWD, Dir, Mode, OFlags, openat},
    std::{fs::File, io::Read, os::unix::fs::MetadataExt},
};
const MAX: usize = 1024 * 1024;
const FOLDER: &str = "Revisa la carpeta de recepción y sus permisos.";
const FILE: &str = "Hay archivos inseguros, incompletos o mayores de 1 MiB.";
pub(super) struct Document {
    pub stamp: String,
    pub checksum: String,
    pub bytes: Vec<u8>,
}
#[derive(Default)]
pub(super) struct Scan {
    pub documents: Vec<Document>,
    pub issue: &'static str,
}

pub(super) fn decode(bytes: &[u8]) -> Result<String> {
    if let Ok(text) = std::str::from_utf8(bytes) {
        return Ok(text.to_owned());
    }
    // Windows-1252 positions 80..9F. Undefined characters are rejected.
    const HIGH: [char; 32] = [
        '€', '�', '‚', 'ƒ', '„', '…', '†', '‡', 'ˆ', '‰', 'Š', '‹', 'Œ', '�', 'Ž', '�', '�', '‘',
        '’', '“', '”', '•', '–', '—', '˜', '™', 'š', '›', 'œ', '�', 'ž', 'Ÿ',
    ];
    let text: String = bytes
        .iter()
        .map(|b| {
            if (128..160).contains(b) {
                HIGH[usize::from(b - 128)]
            } else {
                char::from(*b)
            }
        })
        .collect();
    ensure(
        !text.contains('�'),
        "Usa un fichero Norma 43 en UTF-8 o Windows-1252.",
    )?;
    Ok(text)
}

#[cfg(unix)]
fn stamp(name: &str, m: &std::fs::Metadata) -> String {
    digest(&format!(
        "{}|{}|{}|{}|{}|{}|{}|{}",
        name,
        m.dev(),
        m.ino(),
        m.len(),
        m.mtime(),
        m.mtime_nsec(),
        m.ctime(),
        m.ctime_nsec()
    ))
}

#[cfg(unix)]
fn collect(
    root: &Path,
    channel: &str,
    known: &BTreeSet<String>,
) -> std::result::Result<Scan, &'static str> {
    // Open every component relative to an already open directory. No directory
    // or file path is supplied by the browser or taken from statement contents.
    if !root.is_absolute() || root.parent().is_none() || Uuid::parse_str(channel).is_err() {
        return Err(FOLDER);
    }
    let flags = OFlags::RDONLY | OFlags::NOFOLLOW | OFlags::NONBLOCK | OFlags::CLOEXEC;
    let dirs = flags | OFlags::DIRECTORY;
    let mut parent = File::from(openat(CWD, "/", dirs, Mode::empty()).map_err(|_| FOLDER)?);
    for part in root.components() {
        use std::path::Component;
        match part {
            Component::RootDir => continue,
            Component::Normal(segment) => {
                parent =
                    File::from(openat(&parent, segment, dirs, Mode::empty()).map_err(|_| FOLDER)?)
            }
            _ => return Err(FOLDER),
        }
    }
    let private = |f: &File| {
        f.metadata()
            .is_ok_and(|m| m.is_dir() && m.mode() & 0o027 == 0)
    };
    if !private(&parent) {
        return Err(FOLDER);
    }
    let dir = File::from(openat(&parent, channel, dirs, Mode::empty()).map_err(|_| FOLDER)?);
    if !private(&dir) {
        return Err(FOLDER);
    }
    let mut names = Vec::new();
    for (i, entry) in Dir::read_from(&dir).map_err(|_| FOLDER)?.enumerate() {
        if i >= 1024 {
            return Err("Archiva los ficheros ya tratados antes de recibir más extractos.");
        }
        let entry = entry.map_err(|_| FOLDER)?;
        let Ok(s) = entry.file_name().to_str() else {
            continue;
        };
        if !s.starts_with('.') && s.to_ascii_lowercase().ends_with(".n43") {
            names.push(s.to_owned())
        }
    }
    names.sort();
    let mut scan = Scan::default();
    for name in names {
        if scan.documents.len() >= 8 {
            break;
        }
        let Ok(fd) = openat(&dir, name.as_str(), flags, Mode::empty()) else {
            scan.issue = FILE;
            continue;
        };
        let file = File::from(fd);
        let Ok(meta) = file.metadata() else {
            scan.issue = FILE;
            continue;
        };
        if !meta.is_file()
            || meta.mode() & 0o027 != 0
            || meta.nlink() != 1
            || meta.len() > MAX as u64
            || meta.len() == 0
        {
            scan.issue = FILE;
            continue;
        }
        let signature = stamp(&name, &meta);
        if known.contains(&signature) {
            continue;
        }
        let mut bytes = Vec::new();
        if (&file)
            .take((MAX + 1) as u64)
            .read_to_end(&mut bytes)
            .is_err()
            || bytes.len() != meta.len() as usize
            || !file.metadata().is_ok_and(|m| stamp(&name, &m) == signature)
        {
            scan.issue = FILE;
            continue;
        }
        scan.documents.push(Document {
            stamp: signature,
            checksum: format!("{:x}", Sha256::digest(&bytes)),
            bytes,
        });
    }
    Ok(scan)
}

pub(super) fn scan(root: &Path, channel: &str, known: &BTreeSet<String>) -> Scan {
    #[cfg(unix)]
    {
        collect(root, channel, known).unwrap_or_else(|issue| Scan {
            issue,
            ..Default::default()
        })
    }
    #[cfg(not(unix))]
    {
        let _ = (root, channel, known);
        Scan {
            issue: FOLDER,
            ..Default::default()
        }
    }
}
