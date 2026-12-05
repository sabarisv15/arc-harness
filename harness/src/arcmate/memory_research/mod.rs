//! ArcMate area `memory_research` (inventory items 30-39, 84-86, 89). Owned by its builder; plugs in through `super::ext`.

use super::ext::{Extension, ExtTool};

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        "memory_research"
    }
    fn tools(&self) -> Vec<ExtTool> {
        vec![]
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
