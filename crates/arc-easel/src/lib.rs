use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EaselViewport {
    pub pan_x: f32,
    pub pan_y: f32,
    pub zoom: f32,
}

impl Default for EaselViewport {
    fn default() -> Self {
        Self {
            pan_x: 0.0,
            pan_y: 0.0,
            zoom: 1.0,
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum EaselNodeKind {
    Text {
        content: String,
        font_size: f32,
        color: u32,
    },
    Rect {
        fill: u32,
        stroke: u32,
        radius: f32,
    },
    Freehand {
        points: Vec<Point>,
        color: u32,
        stroke_width: f32,
    },
    /// A live webpage clip linked to its source URL (Arc Easels signature feature).
    LiveWebCapture {
        source_url: String,
        title: String,
        crop_x: f32,
        crop_y: f32,
        crop_w: f32,
        crop_h: f32,
    },
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct EaselNode {
    pub id: Uuid,
    pub x: f32,
    pub y: f32,
    pub width: f32,
    pub height: f32,
    pub kind: EaselNodeKind,
}

/// Shared Easel infinite canvas document model (renders natively in GPUI & Jetpack Compose).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Easel {
    pub id: Uuid,
    pub title: String,
    pub viewport: EaselViewport,
    pub nodes: Vec<EaselNode>,
}

impl Easel {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            viewport: EaselViewport::default(),
            nodes: Vec::new(),
        }
    }

    pub fn add_note_card(&mut self, x: f32, y: f32, text: impl Into<String>) -> Uuid {
        let id = Uuid::new_v4();
        self.nodes.push(EaselNode {
            id,
            x,
            y,
            width: 240.0,
            height: 120.0,
            kind: EaselNodeKind::Text {
                content: text.into(),
                font_size: 14.0,
                color: 0xF3F4FAFF,
            },
        });
        id
    }

    pub fn add_web_capture(
        &mut self,
        x: f32,
        y: f32,
        width: f32,
        height: f32,
        source_url: impl Into<String>,
        title: impl Into<String>,
    ) -> Uuid {
        let id = Uuid::new_v4();
        self.nodes.push(EaselNode {
            id,
            x,
            y,
            width,
            height,
            kind: EaselNodeKind::LiveWebCapture {
                source_url: source_url.into(),
                title: title.into(),
                crop_x: 0.0,
                crop_y: 0.0,
                crop_w: width,
                crop_h: height,
            },
        });
        id
    }
}

/// Lightweight Note document living inside Spaces or the Library.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct NoteDoc {
    pub id: Uuid,
    pub title: String,
    pub markdown: String,
}

impl NoteDoc {
    pub fn new(title: impl Into<String>) -> Self {
        Self {
            id: Uuid::new_v4(),
            title: title.into(),
            markdown: String::new(),
        }
    }
}
