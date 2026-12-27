//! What javac gave for some files, kept from one run to the next.
//!
//! An entry has the whole input beside the result, and is used only when the input is the same: the
//! name of its file is a hash, which two inputs can share. One that cannot be read is no entry.

use std::collections::BTreeMap;
use std::hash::{DefaultHasher, Hasher as _};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU32, Ordering};
use std::{fs, process};

/// Class files by their paths, or what javac refuses the files with.
pub(crate) type Compiled = Result<BTreeMap<String, Vec<u8>>, String>;

/// What a result depends on, one part after the other. Each part has its length before it, so that no
/// two lists of parts are the same bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Input(Vec<u8>);

impl Input {
    pub(crate) fn add(&mut self, part: &str) {
        put(&mut self.0, part.as_bytes());
    }
}

/// The folder of the entries.
#[derive(Debug)]
pub(crate) struct Kept {
    folder: PathBuf,
    /// Whether no entry is read, so that everything is compiled. The results are kept all the same.
    is_afresh: bool,
}

impl Kept {
    pub(crate) fn new(folder: PathBuf, is_afresh: bool) -> Self {
        fs::create_dir_all(&folder).unwrap();
        Self { folder, is_afresh }
    }

    /// The result that is kept for an input.
    pub(crate) fn get(&self, input: &Input) -> Option<Compiled> {
        if self.is_afresh {
            return None;
        }
        read(&fs::read(self.path(input)).ok()?, input)
    }

    /// Keeps the result of an input. The entry has its name once it is whole, so a run that is stopped
    /// leaves no half of one.
    pub(crate) fn keep(&self, input: &Input, result: &Compiled) {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let number = NEXT.fetch_add(1, Ordering::Relaxed);
        let path = self.path(input);
        let unfinished = path.with_extension(format!("{}-{number}", process::id()));
        fs::write(&unfinished, written(input, result)).unwrap();
        fs::rename(unfinished, path).unwrap();
    }

    pub(crate) fn path(&self, input: &Input) -> PathBuf {
        self.folder.join(format!("{:016x}", hash(&input.0)))
    }
}

/// An entry: the input, the result, and a hash of both that shows damage.
fn written(input: &Input, result: &Compiled) -> Vec<u8> {
    let mut bytes = Vec::new();
    put(&mut bytes, &input.0);
    match result {
        Ok(classes) => {
            put(&mut bytes, b"classes");
            for (path, class) in classes {
                put(&mut bytes, path.as_bytes());
                put(&mut bytes, class);
            }
        }
        Err(error) => {
            put(&mut bytes, b"refused");
            put(&mut bytes, error.as_bytes());
        }
    }
    let end = hash(&bytes);
    bytes.extend(end.to_le_bytes());
    bytes
}

/// The result of an entry, or `None` for one that is damaged or of another input.
fn read(bytes: &[u8], input: &Input) -> Option<Compiled> {
    let (mut bytes, end) = bytes.split_last_chunk()?;
    if u64::from_le_bytes(*end) != hash(bytes) || take(&mut bytes)? != input.0 {
        return None;
    }
    let text = |bytes: &[u8]| String::from_utf8(bytes.to_vec()).ok();
    match take(&mut bytes)? {
        b"classes" => {
            let mut classes = BTreeMap::new();
            while !bytes.is_empty() {
                classes.insert(text(take(&mut bytes)?)?, take(&mut bytes)?.to_vec());
            }
            Some(Ok(classes))
        }
        b"refused" => Some(Err(text(take(&mut bytes)?)?)),
        _ => None,
    }
}

fn put(bytes: &mut Vec<u8>, part: &[u8]) {
    bytes.extend(u64::try_from(part.len()).unwrap().to_le_bytes());
    bytes.extend(part);
}

fn take<'a>(bytes: &mut &'a [u8]) -> Option<&'a [u8]> {
    let (length, rest) = bytes.split_first_chunk()?;
    let length = usize::try_from(u64::from_le_bytes(*length)).ok()?;
    let (part, rest) = rest.split_at_checked(length)?;
    *bytes = rest;
    Some(part)
}

fn hash(bytes: &[u8]) -> u64 {
    let mut hasher = DefaultHasher::new();
    hasher.write(bytes);
    hasher.finish()
}

/// A folder for a test, which is empty.
pub(crate) fn empty_folder(name: &str) -> PathBuf {
    let folder = Path::new(env!("CARGO_TARGET_TMPDIR")).join(name);
    if folder.exists() {
        fs::remove_dir_all(&folder).unwrap();
    }
    folder
}
