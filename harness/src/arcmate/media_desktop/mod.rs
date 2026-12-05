//! ArcMate area `media_desktop` (inventory items 18-22, 27, 50, 74-77, 80). Owned by its builder; plugs in through `super::ext`.

use super::ext::{Extension, ExtTool};

pub struct Area;

impl Extension for Area {
    fn name(&self) -> &'static str {
        "media_desktop"
    }
    fn tools(&self) -> Vec<ExtTool> {
        vec![]
    }
}

pub fn extension() -> Box<dyn Extension> {
    Box::new(Area)
}
