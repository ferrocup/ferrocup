//! What the engine makes of the two texts, in words that the page shows as they are.

use std::sync::Arc;

use ferrocup_config::{
    Kind as PathKind, NoSettings, PathFacts, Settings, TextPath, left_out, read,
};
use ferrocup_diagnostics::to_text;
use ferrocup_engine::{Admission, FileResult, Part, Reported, admit};
use ferrocup_text::{SourceText, TextError, apply_edits};

use crate::{Answer, Kind};

/// The path of the Java file, as a diagnostic shows it and as the patterns of the configuration are
/// matched against it.
const JAVA_FILE: &str = "Playground.java";
/// The path of the configuration, in the folder of the Java file.
const CONFIGURATION: &str = "ferrocup.toml";

pub(crate) fn format(java: String, configuration: String) -> Answer {
    // The two files are in this folder, and every path is relative to it.
    let folder = TextPath::TOP;
    let Some(path) = TextPath::new(JAVA_FILE) else {
        return failed("the path of the Java file is no path");
    };
    let settings = settings(configuration);
    let settings = settings.as_ref();
    let facts = PathFacts {
        settings,
        settings_from: Some(&folder),
        left_out: left_out(
            settings.ok().map(|settings| (&folder, settings)),
            &path,
            PathKind::File,
            &[],
        ),
    };
    match admit(&facts) {
        Admission::Skip(_) => answer(Kind::LeftOut, String::new()),
        Admission::Report(reported) => report(&reported, None),
        Admission::Read(settings) => {
            let text = SourceText::from_string(java).map(Arc::new);
            format_text(text.as_ref(), settings)
        }
    }
}

/// The settings of a `ferrocup.toml` with this text.
fn settings(text: String) -> Result<Settings, NoSettings> {
    let path = CONFIGURATION.to_owned();
    let text = match SourceText::from_string(text) {
        Ok(text) => Arc::new(text),
        Err(error) => return Err(NoSettings::Refused { path, error }),
    };
    let file = read(&text);
    match file.settings() {
        Some(settings) => Ok(settings.clone()),
        None => Err(NoSettings::Problems {
            path,
            text,
            problems: file.problems().to_vec(),
        }),
    }
}

fn format_text(text: Result<&Arc<SourceText>, &TextError>, settings: &Settings) -> Answer {
    match (
        ferrocup_engine::format(text, settings, Part::WholeFile),
        text,
    ) {
        (FileResult::Formatted { edits }, Ok(text)) => match apply_edits(text.as_str(), &edits) {
            Ok(formatted) => answer(Kind::Formatted, formatted),
            Err(error) => failed(&error),
        },
        (FileResult::Formatted { .. }, Err(_)) => failed("a text that was refused was formatted"),
        (FileResult::Reported(reported), text) => report(&reported, text.ok()),
        (FileResult::Skipped(_), _) => failed("a file that is read was left out"),
        (FileResult::Failed(failure), _) => failed(&failure),
    }
}

/// The diagnostics, as `ferr fmt` prints them where it uses no color.
fn report(reported: &Reported, text: Option<&Arc<SourceText>>) -> Answer {
    let subject = reported.subject(JAVA_FILE, text.map(Arc::as_ref));
    match to_text(subject, reported.diagnostics(), reported.left_out()) {
        Ok(shown) => answer(Kind::Reported, shown.text),
        Err(error) => failed(&error),
    }
}

fn failed(error: &(impl ToString + ?Sized)) -> Answer {
    answer(Kind::Failed, error.to_string())
}

fn answer(kind: Kind, text: String) -> Answer {
    Answer { kind, text }
}
