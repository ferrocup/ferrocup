//! Writing a file in place.
//!
//! The new text goes into the same file, over the old one. A new file that is renamed over the old
//! one would replace a symbolic link with a file, break hard links, and could lose the file's owner
//! and permissions.
//!
//! So no moment exists at which the old file is swapped for the new one. The steps are in the order
//! that keeps the old bytes whole for as long as possible, and a write that fails is undone.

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
    /// The [stop flag](crate::StopFlag) was set before the write began. The file was not opened.
    Stopped,
    /// The file could not be opened, checked or written. It is as it was: a write that stopped part
    /// way was undone.
    Failed(WriteFailure),
    /// The write stopped part way, for this reason, and the old text could not be put back. The file
    /// may hold a part of the new text and a part of the old one, and has to be restored from another
    /// copy.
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
    /// It is not synced to the disk. Writes of one workspace happen one at a time and never during a
    /// [`read`](Self::read), on any number of threads, because two paths can lead to one file.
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
        let _writing = self.files.write().unwrap_or_else(PoisonError::into_inner);
        // Asked only now, because another write may have been going on until now.
        if self.stop.is_set() {
            return Err(WriteError::Stopped);
        }
        let mut file = open().map_err(WriteError::Failed)?;
        match held(&mut file, before, after).map_err(WriteError::Failed)? {
            Held::Before => {}
            Held::After => return Ok(Written::Unchanged),
            Held::Other => return Err(WriteError::ChangedSinceRead),
        }
        replace(&mut file, before, after)?;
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
    // One byte more than the longer text shows a file that grew since its length was asked. One
    // more than that length is too few: a file that had the length of the shorter text then, and
    // now holds the longer one and more, would pass for the longer one.
    let most = length(before).max(length(after)).saturating_add(1);
    let mut bytes = Vec::new();
    let room = usize::try_from(most).unwrap_or(usize::MAX);
    bytes
        .try_reserve_exact(room)
        .map_err(|_| WriteFailure::Other)?;
    file.take(most).read_to_end(&mut bytes).map_err(failed)?;
    Ok(if bytes == before {
        Held::Before
    } else if bytes == after {
        Held::After
    } else {
        Held::Other
    })
}

/// Puts `after` in the place of `before`, which `file` holds, or leaves `before` there.
fn replace(file: &mut impl Opened, before: &[u8], after: &[u8]) -> Result<(), WriteError> {
    let (over, longer) = after.split_at(before.len().min(after.len()));
    // A full disk is the likeliest reason to stop, and it nearly always stops this step. No old byte is touched yet,
    // so to undo it is to cut off what was added.
    if !longer.is_empty()
        && let Err(error) = write_at(file, length(before), longer)
    {
        let undo = file.set_len(length(before));
        return Err(undone(file, before, &error, &undo));
    }
    let shorter = after.len() < before.len();
    let written = write_at(file, 0, over).and_then(|()| {
        if shorter {
            file.set_len(length(after))?;
        }
        Ok(())
    });
    written.map_err(|error| {
        // The length goes first: cutting off what was added can free the room that a disk needs to
        // write the old bytes, where it never writes over a byte in its place. Each is tried even when
        // the other fails, so that as little as possible is wrong.
        let len = file.set_len(length(before));
        let bytes = write_at(file, 0, before);
        undone(file, before, &error, &len.and(bytes))
    })
}

/// The error for a write that stopped with `error`, where `undo` says how putting `before` back
/// went.
fn undone(
    file: &mut impl Opened,
    before: &[u8],
    error: &io::Error,
    undo: &io::Result<()>,
) -> WriteError {
    let failure = write_failure(error);
    // A step of the undoing can fail where it had nothing to do, and the file then holds the old
    // text all the same. So the file is read before damage is reported. A file that cannot be read
    // either is taken for damaged.
    if undo.is_ok() || holds(file, before) {
        WriteError::Failed(failure)
    } else {
        WriteError::Damaged(failure)
    }
}

/// Whether `file` holds `text` and nothing else, as far as reading it says.
fn holds(file: &mut impl Opened, text: &[u8]) -> bool {
    let from_the_start = file.seek(SeekFrom::Start(0)).is_ok();
    from_the_start && matches!(held(file, text, text), Ok(Held::Before))
}

fn write_at(file: &mut impl Opened, start: u64, bytes: &[u8]) -> io::Result<()> {
    file.seek(SeekFrom::Start(start))?;
    file.write_all(bytes)
}

fn length(bytes: &[u8]) -> u64 {
    u64::try_from(bytes.len()).unwrap_or(u64::MAX)
}

#[cfg(test)]
mod tests {
    use std::io::{Cursor, Seek, Write};
    use std::sync::mpsc;
    use std::thread;
    use std::time::Duration;

    use super::*;
    use crate::stop::StopFlag;
    use crate::workspace::ReadError;

    /// A file in memory. Each byte that is written, each read, each change of the place in the file and
    /// each change of its length is one step, and the steps in `fail_at` fail.
    struct Fails<'a> {
        file: Cursor<&'a mut Vec<u8>>,
        fail_at: Vec<usize>,
        step: usize,
        /// How many steps have failed.
        failed: &'a mut usize,
        /// What the file answers when it is asked for its length.
        says_len: SaysLen,
        /// The old text, for a disk that is full from the moment the file no longer starts with it.
        /// Such a disk writes nothing more while the file is longer than that text.
        full_once_changed: Option<&'static str>,
    }

    /// What a file answers when it is asked for its length.
    #[derive(Clone, Copy)]
    enum SaysLen {
        /// The length that it has.
        Truth,
        /// A length that it had before.
        Was(usize),
        /// Nothing, as what is no file does.
        NoFile,
    }

    impl Fails<'_> {
        fn step(&mut self) -> io::Result<()> {
            let fails = self.fail_at.contains(&self.step);
            self.step += 1;
            if fails {
                *self.failed += 1;
                // The first failure is the reason, whatever happens after it.
                return Err(if *self.failed == 1 {
                    io::ErrorKind::StorageFull.into()
                } else {
                    io::ErrorKind::PermissionDenied.into()
                });
            }
            Ok(())
        }
    }

    impl Read for Fails<'_> {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            self.step()?;
            self.file.read(buffer)
        }
    }

    impl Seek for Fails<'_> {
        fn seek(&mut self, to: SeekFrom) -> io::Result<u64> {
            self.step()?;
            self.file.seek(to)
        }
    }

    impl Write for Fails<'_> {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            // One byte at a time, so that a failure can come after each.
            self.step()?;
            let held = self.file.get_ref();
            if let Some(old) = self.full_once_changed
                && held.len() > old.len()
                && !held.starts_with(old.as_bytes())
            {
                return Err(io::ErrorKind::StorageFull.into());
            }
            self.file.write(&bytes[..1])
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl Opened for Fails<'_> {
        fn len(&self) -> io::Result<Option<u64>> {
            Ok(match self.says_len {
                SaysLen::Truth => Some(length(self.file.get_ref())),
                SaysLen::Was(len) => Some(u64::try_from(len).unwrap()),
                SaysLen::NoFile => None,
            })
        }

        fn set_len(&mut self, len: u64) -> io::Result<()> {
            self.step()?;
            self.file.get_mut().resize(usize::try_from(len).unwrap(), 0);
            Ok(())
        }
    }

    /// Texts that share no byte at any place, so that each byte says which text it is of.
    const TEXTS: [(&str, &str); 6] = [
        ("abcdef", "uvwxyz"),
        ("abc", "uvwxyz"),
        ("abcdef", "xyz"),
        ("", "xyz"),
        ("abc", ""),
        ("a", "xy"),
    ];

    /// More steps than any write of the texts takes, with its undoing.
    const STEPS: usize = 40;

    /// Writes with failures at these steps. It gives the result, what the file then holds, and how many
    /// steps failed.
    fn write(
        before: &str,
        after: &str,
        fail_at: Vec<usize>,
    ) -> (Result<Written, WriteError>, String, usize) {
        let mut held = before.as_bytes().to_vec();
        let mut failed = 0;
        let file = Fails {
            file: Cursor::new(&mut held),
            fail_at,
            step: 0,
            failed: &mut failed,
            says_len: SaysLen::Truth,
            full_once_changed: None,
        };
        let before = SourceText::from_string(before.to_owned()).unwrap();
        let result = Workspace::new(None).write_opened(&before, after, || Ok(file));
        (result, String::from_utf8(held).unwrap(), failed)
    }

    /// Writes into a file that holds `holds`, and that answers `says_len` when it is asked for its
    /// length. It gives the result, and what the file then holds.
    fn write_into(
        holds: &str,
        says_len: SaysLen,
        before: &str,
        after: &str,
    ) -> (Result<Written, WriteError>, String) {
        let mut held = holds.as_bytes().to_vec();
        let mut failed = 0;
        let file = Fails {
            file: Cursor::new(&mut held),
            fail_at: Vec::new(),
            step: 0,
            failed: &mut failed,
            says_len,
            full_once_changed: None,
        };
        let before = SourceText::from_string(before.to_owned()).unwrap();
        let result = Workspace::new(None).write_opened(&before, after, || Ok(file));
        (result, String::from_utf8(held).unwrap())
    }

    #[test]
    fn a_file_that_grew_while_it_was_checked_is_left_alone() {
        // The file had the length of one of the texts when it was asked, and holds more when it is
        // read. Texts that are one byte apart are those where a read of one byte past that length
        // ends right after the longer text.
        for (before, after) in [
            ("abc\n\n", "abc\n"),
            ("abc\n", "abc\n\n"),
            ("abcdef", "xyz"),
            ("abc", "uvwxyz"),
            ("", "x"),
            ("x", ""),
        ] {
            for start in [before, after] {
                for said in [before.len(), after.len()] {
                    let grown = format!("{start}saved since");
                    let (result, held) = write_into(&grown, SaysLen::Was(said), before, after);
                    let expected = (Err(WriteError::ChangedSinceRead), grown.as_str());
                    assert_eq!((result, held.as_str()), expected, "{before:?} to {after:?}");
                }
            }
        }
    }

    #[test]
    fn what_is_no_file_once_it_is_open_is_not_written() {
        let (result, held) = write_into("abc", SaysLen::NoFile, "abc", "uvwxyz");
        let error = WriteError::Failed(WriteFailure::WrongKind);
        assert_eq!((result, held.as_str()), (Err(error), "abc"));
    }

    #[test]
    fn a_write_that_fails_at_any_step_leaves_the_old_text() {
        for (before, after) in TEXTS {
            for step in 0..STEPS {
                let (result, held, failed) = write(before, after, vec![step]);
                if failed == 0 {
                    assert_eq!((result, held.as_str()), (Ok(Written::Changed), after));
                    assert!(step > after.len(), "a write takes a step for each byte");
                } else {
                    let error = WriteError::Failed(WriteFailure::NoSpace);
                    assert_eq!((result, held.as_str()), (Err(error), before), "{step}");
                }
            }
            assert_eq!(write(before, after, vec![STEPS]).2, 0);
        }
    }

    #[test]
    fn an_undoing_that_fails_too_is_the_one_error_that_reports_damage() {
        let (mut damaged, mut intact_though_the_undoing_failed) = (0, 0);
        for (before, after) in TEXTS {
            for first in 0..STEPS {
                // Two failures, three, and every step from the first one on. The third of three
                // can be the reading that says whether the file is as it was.
                let and_another = (first + 1..STEPS).map(|second| vec![first, second]);
                let and_two_more = (first + 1..STEPS).flat_map(|second| {
                    (second + 1..STEPS).map(move |third| vec![first, second, third])
                });
                let and_all_after = (first..STEPS).collect();
                for fail_at in and_another.chain(and_two_more).chain([and_all_after]) {
                    let (result, held, failed) = write(before, after, fail_at.clone());
                    match result {
                        Ok(_) => assert_eq!((held.as_str(), failed), (after, 0)),
                        Err(WriteError::Failed(WriteFailure::NoSpace)) => {
                            assert_eq!(held, before, "{fail_at:?}");
                            intact_though_the_undoing_failed += usize::from(failed == 2);
                        }
                        Err(WriteError::Damaged(WriteFailure::NoSpace)) => {
                            assert!(failed > 1);
                            // With two failures the file could be read after them, and it does
                            // not hold the old text. With more, the reading may have failed.
                            assert!(failed > 2 || held != before, "{fail_at:?}");
                            damaged += usize::from(held != before);
                        }
                        Err(error) => panic!("{error:?}"),
                    }
                }
            }
        }
        assert!(damaged > 0);
        // A step of the undoing that had nothing to do failed, and the file was as before.
        assert!(intact_though_the_undoing_failed > 0);
    }

    #[test]
    fn the_undoing_cuts_the_file_before_it_writes_the_old_bytes() {
        // The disk fills up once the first old byte is written over. It has room for the old bytes
        // again only when what was added to the file is cut off.
        let (before, after) = ("abc", "uvwxyz");
        let mut held = before.as_bytes().to_vec();
        let mut failed = 0;
        let file = Fails {
            file: Cursor::new(&mut held),
            fail_at: Vec::new(),
            step: 0,
            failed: &mut failed,
            says_len: SaysLen::Truth,
            full_once_changed: Some(before),
        };
        let source = SourceText::from_string(before.to_owned()).unwrap();
        let result = Workspace::new(None).write_opened(&source, after, || Ok(file));
        let error = WriteError::Failed(WriteFailure::NoSpace);
        assert_eq!(
            (result, String::from_utf8(held).unwrap().as_str()),
            (Err(error), before)
        );
    }

    #[test]
    fn a_disk_that_is_full_stops_a_write_before_any_old_byte_changes() {
        // The steps of the check are over when the file is first written, and from the first failure on
        // everything fails, so nothing is put back.
        let (before, after) = ("abc", "uvwxyz");
        let mut stopped_before_an_old_byte = 0;
        for first in 0..STEPS {
            let (_, held, _) = write(before, after, (first..STEPS).collect());
            if held.starts_with(before) && held.len() > before.len() {
                stopped_before_an_old_byte += 1;
            } else if !held.starts_with(before) {
                assert!(held.ends_with("xyz"), "{held}");
            }
        }
        assert!(stopped_before_an_old_byte > 0);
    }

    #[test]
    fn a_file_is_not_cut_off_before_the_new_text_is_in_it() {
        let (before, after) = ("abcdef", "xyz");
        for first in 0..STEPS {
            let (_, held, _) = write(before, after, (first..STEPS).collect());
            assert!(held == after || held.len() == before.len(), "{held}");
        }
    }

    #[test]
    fn each_half_of_the_undoing_is_done_when_the_other_fails() {
        let (before, after) = ("abc", "uvwxyz");
        let (mut only_the_length, mut only_the_bytes) = (0, 0);
        for first in 0..STEPS {
            for second in first + 1..STEPS {
                let (result, held, _) = write(before, after, vec![first, second]);
                if result == Err(WriteError::Damaged(WriteFailure::NoSpace)) {
                    let has_length = held.len() == before.len();
                    let has_bytes = held.starts_with(before);
                    assert!(has_length || has_bytes, "{held}");
                    only_the_length += usize::from(!has_bytes);
                    only_the_bytes += usize::from(!has_length);
                }
            }
        }
        assert!(only_the_length > 0 && only_the_bytes > 0);
    }

    #[test]
    fn a_stop_finishes_the_write_that_has_begun_and_starts_no_other() {
        let stop = StopFlag::default();
        let workspace = Workspace::new(None).stopped_by(stop.clone());
        let before = SourceText::from_string("abc".to_owned()).unwrap();
        let (mut first, mut second) = (b"abc".to_vec(), b"abc".to_vec());
        let mut failed = [0; 2];
        let [first_failed, second_failed] = &mut failed;
        let file = |held, failed| Fails {
            file: Cursor::new(held),
            fail_at: Vec::new(),
            step: 0,
            failed,
            says_len: SaysLen::Truth,
            full_once_changed: None,
        };
        let first_file = file(&mut first, first_failed);
        let second_file = file(&mut second, second_failed);
        thread::scope(|scope| {
            let (started, wait) = mpsc::channel();
            let (workspace, before) = (&workspace, &before);
            let mut waiting = None;
            let result = workspace.write_opened(before, "uvwxyz", || {
                let second = scope.spawn(move || {
                    started.send(()).unwrap();
                    workspace.write_opened(before, "uvwxyz", || Ok(second_file))
                });
                wait.recv().unwrap();
                // By now the second write most likely waits for this one, before the flag is set.
                thread::sleep(Duration::from_millis(50));
                stop.set();
                assert!(!second.is_finished());
                waiting = Some(second);
                Ok(first_file)
            });
            assert_eq!(result, Ok(Written::Changed));
            let second = waiting.unwrap().join().unwrap();
            assert_eq!(second, Err(WriteError::Stopped));
        });
        assert_eq!(first, b"uvwxyz");
        assert_eq!(second, b"abc");
    }

    #[test]
    fn a_read_waits_for_the_write_that_is_going_on() {
        let workspace = Workspace::new(None);
        let before = SourceText::from_string("abc".to_owned()).unwrap();
        let (mut held, mut failed) = (b"abc".to_vec(), 0);
        let file = Fails {
            file: Cursor::new(&mut held),
            fail_at: Vec::new(),
            step: 0,
            failed: &mut failed,
            says_len: SaysLen::Truth,
            full_once_changed: None,
        };
        // Any path will do, because the read waits before it looks at one.
        let path = FilePath::new(&std::env::temp_dir().join("ferrocup-no-file"), None).unwrap();
        thread::scope(|scope| {
            let (started, wait) = mpsc::channel();
            let (workspace, path) = (&workspace, &path);
            let mut waiting = None;
            let result = workspace.write_opened(&before, "uvwxyz", || {
                let reading = scope.spawn(move || {
                    started.send(()).unwrap();
                    workspace.read(path)
                });
                wait.recv().unwrap();
                thread::sleep(Duration::from_millis(50));
                assert!(!reading.is_finished());
                waiting = Some(reading);
                Ok(file)
            });
            assert_eq!(result, Ok(Written::Changed));
            let read = waiting.unwrap().join().unwrap();
            assert_eq!(read, Err(ReadError::Failed(ReadFailure::NotFound)));
        });
    }
}
