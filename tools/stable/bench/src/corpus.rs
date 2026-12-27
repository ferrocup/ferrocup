//! The corpus as an input: the files of each project that `just corpus` fetched.
#![expect(
    clippy::disallowed_methods,
    reason = "the corpus is files, which are read before the clock starts"
)]

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::{fs, io};

use ferrocup_text::SourceText;

/// A project of the corpus.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Project {
    /// The name of its folder.
    pub name: String,
    /// That folder.
    pub folder: PathBuf,
    /// Its Java files, in the order in which every check of the corpus reads them.
    pub files: Vec<PathBuf>,
}

/// The files of a project that Ferrocup reads, and how many it refuses.
pub struct Files {
    /// The text of each file.
    pub texts: Vec<Arc<SourceText>>,
    /// How many files are no text that Ferrocup reads.
    pub refused: u64,
}

/// The projects of the corpus in a folder, or `None` where nothing was fetched.
///
/// # Errors
///
/// When the list of the files is there and cannot be used.
pub fn projects(folder: &Path) -> Result<Option<Vec<Project>>, String> {
    let list = folder.join("files.txt");
    match fs::read_to_string(&list) {
        Ok(text) => read_list(folder, &text).map(Some),
        Err(error) if error.kind() == io::ErrorKind::NotFound => Ok(None),
        Err(error) => Err(format!("cannot read {}: {error}", list.display())),
    }
}

/// Reads the list, which has a path on each line. A path starts with the name of its project.
fn read_list(folder: &Path, text: &str) -> Result<Vec<Project>, String> {
    let mut projects: Vec<Project> = Vec::new();
    for path in text.lines() {
        let (name, _) = path
            .split_once('/')
            .ok_or_else(|| format!("`{path}` in the list of the corpus is in no project"))?;
        let file = folder.join(path);
        match projects.iter_mut().find(|project| project.name == name) {
            Some(project) => project.files.push(file),
            None => projects.push(Project {
                name: name.into(),
                folder: folder.join(name),
                files: vec![file],
            }),
        }
    }
    if projects.is_empty() {
        return Err("the list of the corpus has no file".into());
    }
    Ok(projects)
}

impl Project {
    /// Reads the files.
    ///
    /// # Errors
    ///
    /// When a file cannot be read from the disk.
    pub fn read(&self) -> Result<Files, String> {
        let mut files = Files {
            texts: Vec::new(),
            refused: 0,
        };
        for path in &self.files {
            let bytes = fs::read(path)
                .map_err(|error| format!("cannot read {}: {error}", path.display()))?;
            match SourceText::from_bytes(bytes) {
                Ok(text) => files.texts.push(Arc::new(text)),
                Err(_) => files.refused += 1,
            }
        }
        Ok(files)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_list_gives_each_project_with_its_files_in_order() {
        let folder = Path::new("corpus");
        let projects = read_list(folder, "one/b/B.java\none/A.java\ntwo/C.java\n").unwrap();
        let one = Project {
            name: "one".into(),
            folder: folder.join("one"),
            files: vec![folder.join("one/b/B.java"), folder.join("one/A.java")],
        };
        let two = Project {
            name: "two".into(),
            folder: folder.join("two"),
            files: vec![folder.join("two/C.java")],
        };
        assert_eq!(projects, [one, two]);
        read_list(folder, "A.java\n").unwrap_err();
        read_list(folder, "").unwrap_err();
    }

    #[test]
    fn a_folder_with_no_list_has_no_corpus() {
        let nowhere = Path::new(env!("CARGO_MANIFEST_DIR")).join("no-such-folder");
        assert_eq!(projects(&nowhere), Ok(None));
    }

    #[test]
    fn a_file_that_is_no_text_is_left_out_and_counted() {
        let folder = std::env::temp_dir().join(format!("ferrocup-bench-{}", std::process::id()));
        fs::create_dir(&folder).unwrap();
        let files = ["A.java", "B.java"].map(|name| folder.join(name));
        fs::write(&files[0], "class A {}").unwrap();
        fs::write(&files[1], [0xff, 0xfe]).unwrap();
        let mut project = Project {
            name: "one".into(),
            folder: folder.clone(),
            files: files.to_vec(),
        };
        let read = project.read().unwrap();
        project.files.push(folder.join("C.java"));
        let missing = project.read();
        fs::remove_dir_all(&folder).unwrap();
        assert_eq!((read.texts.len(), read.refused), (1, 1));
        assert!(missing.is_err());
    }
}
