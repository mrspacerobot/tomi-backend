//! Shared graph fixtures for unit tests.

use super::Graph;
use crate::config::GraphConfig;
use crate::graph::files;

pub(crate) fn fixture_graph() -> Graph {
    let config = GraphConfig { dir: Some("tests/fixtures/graph".to_string()), allow_draft: true, required: true };
    files::start(include_str!("../../tests/fixtures/graph/graph.lock"), &config).unwrap().unwrap()
}

/// Changes one thing of the graph, to test what happens when the artifact is not what a rule expects.
pub(crate) fn change_thing(graph: &mut Graph, id: &str, change: impl FnOnce(&mut serde_json::Value)) {
    change(graph.things.get_mut(id).unwrap());
}

/// The fixture graph with its artifact changed before it is loaded and repinned, so what the graph derives at
/// load time sees the change.
pub(crate) fn changed_fixture(change: impl FnOnce(&mut serde_json::Value)) -> Graph {
    let text = include_str!("../../tests/fixtures/graph/graph-artifact.json");
    let mut body: serde_json::Value = serde_json::from_str(text).unwrap();
    change(&mut body);
    let artifact = body.to_string();
    let sha256 = super::sha256_hex(&artifact);
    let manifest = serde_json::json!({"artifactSchemaVersion": 3, "channel": body["channel"],
        "contentSha256": sha256, "graphVersion": "fixture", "sourceCommit": "fixture"});
    let pin = super::GraphPin { version: "fixture".into(), sha256 };
    let files = super::GraphFiles { manifest: manifest.to_string(), artifact };
    Graph::load(&files, &pin, &super::GraphPolicy { allow_draft: true }).unwrap()
}
