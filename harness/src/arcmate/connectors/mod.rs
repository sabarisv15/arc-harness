//! ArcMate area `connectors` (inventory items 15, 16, 25, 51, 52, 81, 82, 83). Owned by its builder; plugs in through `super::ext`.

use super::ext::{Extension, ExtTool};

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        "connectors"
    }
    fn tools(&self) -> Vec<ExtTool> {
        vec![]
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
