//! Prints the pinned graph's dishes as JSON for `scripts/photos`: each recipe's fingerprint and the foods its photo
//! may show, worked out by the same code the server checks a photo with.

use tomi_api::config::GraphConfig;
use tomi_api::dish_photos::dishes;
use tomi_api::graph::files;

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = GraphConfig { dir: Some("graph".into()), allow_draft: true, required: true };
    let graph = files::start(include_str!("../graph.lock"), &config)?.ok_or("no graph is pinned")?;
    serde_json::to_writer(std::io::stdout().lock(), &dishes(&graph))?;
    Ok(())
}
