//! Reads the list of projects. The top of `projects.txt` describes its form.

use std::collections::HashSet;

/// A project of the corpus.
#[derive(Debug, PartialEq, Eq)]
pub(crate) struct Project<'a> {
    pub(crate) name: &'a str,
    pub(crate) repository: &'a str,
    pub(crate) release: &'a str,
    pub(crate) commit: &'a str,
}

const KEYS: [&str; 5] = ["name", "repository", "release", "commit", "license"];

/// The projects of a list, in its order.
///
/// # Errors
///
/// When a project lacks a key or has one that is wrong, or when the list has no project. The message
/// names the line.
pub(crate) fn read(text: &str) -> Result<Vec<Project<'_>>, String> {
    let mut projects: Vec<Project<'_>> = Vec::new();
    let mut names = HashSet::new();
    let mut values = [None; KEYS.len()];
    let mut start = 0;
    // An empty line at the end closes the last project.
    for (index, line) in text.lines().chain([""]).enumerate() {
        let number = index + 1;
        if line.starts_with('#') {
            continue;
        }
        if line.is_empty() {
            if values.iter().any(Option::is_some) {
                let project = project(values)
                    .map_err(|key| format!("the project at line {start} has no {key}"))?;
                if !names.insert(project.name) {
                    return Err(format!("line {start}: {} is listed twice", project.name));
                }
                projects.push(project);
                values = [None; KEYS.len()];
            }
            continue;
        }
        let (key, value) = line
            .split_once(' ')
            .filter(|(key, value)| !key.is_empty() && !value.is_empty() && value.trim() == *value)
            .ok_or_else(|| format!("line {number}: `{line}` is not a key, a space and a value"))?;
        if !is_valid(key, value) {
            return Err(format!("line {number}: `{value}` is not a {key}"));
        }
        let place = KEYS
            .iter()
            .zip(&mut values)
            .find_map(|(name, place)| (*name == key).then_some(place))
            .ok_or_else(|| format!("line {number}: `{key}` is no key of a project"))?;
        if place.replace(value).is_some() {
            return Err(format!("line {number}: the project already has a {key}"));
        }
        if values.iter().flatten().count() == 1 {
            start = number;
        }
    }
    if projects.is_empty() {
        return Err("no project is listed".to_owned());
    }
    Ok(projects)
}

/// The project with these values, or the first key that has none.
fn project(values: [Option<&str>; 5]) -> Result<Project<'_>, &'static str> {
    let [name, repository, release, commit, license] = values;
    // The license is for a person who reads the list, and has to be there.
    license.ok_or("license")?;
    Ok(Project {
        name: name.ok_or("name")?,
        repository: repository.ok_or("repository")?,
        release: release.ok_or("release")?,
        commit: commit.ok_or("commit")?,
    })
}

fn is_valid(key: &str, value: &str) -> bool {
    match key {
        // It is the name of a folder.
        "name" => {
            value
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte.is_ascii_digit() || byte == b'-')
                && !value.starts_with('-')
        }
        "repository" => value.starts_with("https://") && !value.contains([' ', '@']),
        // A short hash or a name could come to mean another commit.
        "commit" => {
            value.len() == 40
                && value
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        }
        _ => true,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "name one\nrepository https://example.com/one.git\nrelease 1.0\n\
                       commit 0123456789abcdef0123456789abcdef01234567\nlicense MIT OR Apache-2.0\n";

    #[test]
    fn a_list_gives_its_projects_in_order() {
        let two = ONE.replace("one", "two-2");
        let text = format!("# A comment.\n\n{ONE}# Another.\n\n\n{two}");
        let projects = read(&text).unwrap();
        let names: Vec<_> = projects.iter().map(|project| project.name).collect();
        assert_eq!(names, ["one", "two-2"]);
        assert_eq!(
            projects[0],
            Project {
                name: "one",
                repository: "https://example.com/one.git",
                release: "1.0",
                commit: "0123456789abcdef0123456789abcdef01234567",
            }
        );
    }

    #[test]
    fn the_committed_list_can_be_read() {
        read(include_str!("../projects.txt")).unwrap();
    }

    #[test]
    fn a_mistake_is_refused_and_named() {
        let refused = |text: &str, message: &str| {
            assert_eq!(read(text).unwrap_err(), message, "{text}");
        };
        refused("# Nothing.\n", "no project is listed");
        for key in KEYS {
            let lines = ONE.lines().filter(|line| !line.starts_with(key));
            let text = format!("\n{}", lines.collect::<Vec<_>>().join("\n"));
            refused(&text, &format!("the project at line 2 has no {key}"));
        }
        refused(&format!("{ONE}\n{ONE}"), "line 7: one is listed twice");
        refused(
            &format!("{ONE}name two\n"),
            "line 6: the project already has a name",
        );
        refused(
            &format!("{ONE}size 3\n"),
            "line 6: `size` is no key of a project",
        );
        for line in ["name", "name ", "name  one", "name one ", " name one"] {
            refused(
                line,
                &format!("line 1: `{line}` is not a key, a space and a value"),
            );
        }
        for (key, value) in [
            ("name", "../one"),
            ("name", "One"),
            ("name", "-one"),
            ("repository", "http://example.com/one.git"),
            ("repository", "https://person@example.com/one.git"),
            ("repository", "--upload-pack=x"),
            ("commit", "0123456"),
            ("commit", "main"),
            ("commit", "0123456789ABCDEF0123456789ABCDEF01234567"),
        ] {
            refused(
                &format!("{key} {value}"),
                &format!("line 1: `{value}` is not a {key}"),
            );
        }
    }
}
