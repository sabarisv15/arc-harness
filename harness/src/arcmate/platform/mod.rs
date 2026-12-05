//! ArcMate area `platform` (inventory items 17, 23, 24, 26, 40-47, 53, 54, 56, 61, 66, 70-73, 78, 79, 87, 88, 90). Owned by its builder; plugs in through `super::ext`.

use super::ext::{Extension, ExtTool};

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        "platform"
    }
    fn tools(&self) -> Vec<ExtTool> {
        vec![]
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
