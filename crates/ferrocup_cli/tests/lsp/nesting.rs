//! Input that nests as deep as the parser follows it, and one level deeper.
//!
//! The rule of `docs/architecture.md` is that every thread which parses or formats is started with one
//! stack size. A worker with a smaller stack overflows on these inputs, and that ends `ferr lsp`.

use serde_json::Value;

use crate::client::Client;
use crate::nested::{NESTED, deepest, nested};
use crate::project::Project;

#[test]
fn a_document_is_formatted_at_the_limit_of_nesting_and_left_past_it() {
    let project = Project::new(&[]);
    let mut client = Client::start(&Value::Null);
    for code in NESTED {
        let levels = deepest(code);
        assert!(levels > 100);
        let (right, wrong) = (nested(code, levels), nested(code, levels + 1));
        let answer = client.formatted(&project, "Right.java", &right, None);
        project.file("Right.java", &right);
        assert_eq!(project.run(&["Right.java"]).exit, 0);
        // No message shows the texts, because they are thousands of characters long.
        assert!(answer == Some(project.text("Right.java")), "{code:?}");
        assert_eq!(client.formatted(&project, "Wrong.java", &wrong, None), None);
    }
    assert_eq!(client.request("shutdown", &Value::Null).0, Value::Null);
    assert_eq!(client.stop(true), 0);
}
