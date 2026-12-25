//! Writing a file in place.
//!
//! The new text goes into the same file, over the old one. A new file that is renamed over the old
//! one would replace a symbolic link with a file, break hard links, and could lose the file's owner
//! and permissions.

use std::io::{self, Read, SeekFrom};
use std::sync::PoisonError;

use ferrocup_config::ReadFailure;
use ferrocup_text::SourceText;

use crate::disk::{self, Opened, write_failure};
use crate::path::FilePath;
use crate::workspace::Workspace;

/// What a write did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Written {
    /// The new text was written over the old one. The system may still find that it can't store it, as
    /// some network disks do, and nobody is told then.
    Changed,
    /// Nothing was written: the two texts are the same, or the file held the new one already.
    Unchanged,
}

/// Why a file does not hold its new text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteError {
    /// The file was changed after it was read, by another program or through another path that leads to
    /// it. Nothing was written, and whoever runs Ferrocup again gets a result for what the file holds
    /// now.
    ChangedSinceRead,
    /// The file could not be opened, checked or written. It is as it was.
    Failed(WriteFailure),
    /// The write stopped part way. The file may hold a part of the new text and a part of the old
    /// one, and has to be restored from another copy.
    Damaged(WriteFailure),
}

/// Why a file could not be written. It is chosen from the kind of the system's error, whose own words
/// differ by platform and by language.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WriteFailure {
    /// It is gone.
    NotFound,
    /// The system does not let this person write it.
    PermissionDenied,
    /// It is no file: a folder, a pipe or a device.
    WrongKind,
    /// Another program holds it, and lets no other write it. Only Windows says so.
    InUse,
    /// The disk is full, or this person may take no more of it.
    NoSpace,
    /// Anything else.
    Other,
}

impl From<ReadFailure> for WriteFailure {
    fn from(failure: ReadFailure) -> Self {
        match failure {
            ReadFailure::NotFound => Self::NotFound,
            ReadFailure::PermissionDenied => Self::PermissionDenied,
            ReadFailure::WrongKind => Self::WrongKind,
            ReadFailure::InUse => Self::InUse,
            ReadFailure::TooLarge | ReadFailure::Other => Self::Other,
        }
    }
}

impl Workspace {
    /// Puts `after` into the file at `path`, or into the file that a link there leads to. `before` is
    /// the text that [`read`](Self::read) gave for it.
    ///
    /// The file stays the same file: a link to it stays a link, and its owner and permissions are kept.
    /// It is not synced to the disk. Writes of one workspace happen one at a time, on any number of
    /// threads, because two paths can lead to one file.
    ///
    /// # Errors
    ///
    /// Each [`WriteError`] says what the file holds then. A file that holds neither `before` nor
    /// `after` is left alone, because someone may have saved it since it was read. A save that comes
    /// after that check and before the end of the write is not seen, and is lost.
    pub fn write(
        &self,
        path: &FilePath,
        before: &SourceText,
        after: &str,
    ) -> Result<Written, WriteError> {
        self.write_opened(before, after, || disk::open_to_change(path.as_path()))
    }

    /// [`write`](Self::write), into the file that `open` gives.
    fn write_opened<F: Opened>(
        &self,
        before: &SourceText,
        after: &str,
        open: impl FnOnce() -> Result<F, WriteFailure>,
    ) -> Result<Written, WriteError> {
        let (before, after) = (before.as_str().as_bytes(), after.as_bytes());
        if before == after {
            return Ok(Written::Unchanged);
        }
        // It guards the files, and nothing in memory that a panic could leave half changed.
        let _writing = self.writing.lock().unwrap_or_else(PoisonError::into_inner);
        let mut file = open().map_err(WriteError::Failed)?;
        match held(&mut file, before, after).map_err(WriteError::Failed)? {
            Held::Before => {}
            Held::After => return Ok(Written::Unchanged),
            Held::Other => return Err(WriteError::ChangedSinceRead),
        }
        // Nothing can fail between this and the first byte that changes.
        file.seek(SeekFrom::Start(0))
            .map_err(|error| WriteError::Failed(write_failure(&error)))?;
        replace(&mut file, before, after)
            .map_err(|error| WriteError::Damaged(write_failure(&error)))?;
        Ok(Written::Changed)
    }
}

/// What a file holds.
enum Held {
    /// The text that was read from it.
    Before,
    /// The new text.
    After,
    /// Anything else.
    Other,
}

/// Says which of the two texts `file` holds.
fn held(file: &mut impl Opened, before: &[u8], after: &[u8]) -> Result<Held, WriteFailure> {
    let failed = |error: io::Error| write_failure(&error);
    // What was there when it was asked about may have been replaced before it was opened.
    let len = file.len().map_err(failed)?.ok_or(WriteFailure::WrongKind)?;
    if len != length(before) && len != length(after) {
        return Ok(Held::Other);
    }
    let mut bytes = Vec::new();
    let room = usize::try_from(len).unwrap_or(usize::MAX);
    bytes
        .try_reserve_exact(room)
        .map_err(|_| WriteFailure::Other)?;
    // One byte more shows a file that grew since.
    file.take(len.saturating_add(1))
        .read_to_end(&mut bytes)
        .map_err(failed)?;
    Ok(if bytes == before {
        Held::Before
    } else if bytes == after {
        Held::After
    } else {
        Held::Other
    })
}

/// Puts `after` in the place of `before`, which `file` holds. The next byte to write is its first.
fn replace(file: &mut impl Opened, before: &[u8], after: &[u8]) -> io::Result<()> {
    file.write_all(after)?;
    if after.len() < before.len() {
        file.set_len(length(after))?;
    }
    Ok(())
}

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Seek, Write};

    use super::*;

    /// A file in memory, on a disk that takes only so many bytes more.
    struct Fails<'a> {
        file: Cursor<&'a mut Vec<u8>>,
        room: usize,
    }

    impl Read for Fails<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.file.read(buffer)
        }
    }

    impl Seek for Fails<'_> {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            self.file.seek(to)
        }
    }

    impl Write for Fails<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            if self.room == 0 {
                return Err(io::ErrorKind::StorageFull.into());
            }
            let written = self.file.write(&bytes[..self.room.min(bytes.len())])?;
            self.room -= written;
            Ok(written)
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Opened for Fails<'_> {
        fn len(&self) -> io::Result<Option<u64>> {
            Ok(Some(length(self.file.get_ref())))
        }

        fn set_len(&mut self, len: u64) -> io::Result<()> {
            self.file.get_mut().resize(usize::try_from(len).unwrap(), 0);
            Ok(())
        }
    }

    #[test]
    fn a_write_that_stops_part_way_says_that_the_file_may_be_damaged() {
        let before = SourceText::from_string("old text".to_owned()).unwrap();
        for room in 0..3 {
            let mut held = before.as_str().as_bytes().to_vec();
            let file = Fails {
                file: Cursor::new(&mut held),
                room,
            };
            let result = Workspace::new(None).write_opened(&before, "new", || Ok(file));
            assert_eq!(result, Err(WriteError::Damaged(WriteFailure::NoSpace)));
        }
    }
}
