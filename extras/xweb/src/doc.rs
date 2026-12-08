// SPDX-License-Identifier: MIT
//! The document: what's left of a page once the HTML is read. Blocks of
//! inline items (text runs, images, form fields), each laid out on its own
//! lines. There is no CSS: `html.rs` gives each element a fixed style.

use crate::url::Url;
use crate::x11::Canvas;

/// Font and decoration of a text run, packed in a byte:
/// bits 0-2 size, 3 bold, 4 italic, 5 monospace, 6 underline, 7 strike.
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug, Default)]
pub struct Style(pub u8);

pub const SIZE_SMALL: u8 = 0;
pub const SIZE_NORMAL: u8 = 1;
pub const SIZE_H3: u8 = 2;
pub const SIZE_H2: u8 = 3;
pub const SIZE_H1: u8 = 4;

impl Style {
    pub const NORMAL: Style = Style(SIZE_NORMAL);
    pub fn size(self) -> u8 {
        self.0 & 7
    }
    pub fn bold(self) -> bool {
        self.0 & 8 != 0
    }
    pub fn italic(self) -> bool {
        self.0 & 16 != 0
    }
    pub fn mono(self) -> bool {
        self.0 & 32 != 0
    }
    pub fn underline(self) -> bool {
        self.0 & 64 != 0
    }
    pub fn strike(self) -> bool {
        self.0 & 128 != 0
    }
    pub fn with_size(self, s: u8) -> Style {
        Style(self.0 & !7 | s.min(4))
    }
    pub fn with(self, bit: u8) -> Style {
        Style(self.0 | bit)
    }
}
pub const BOLD: u8 = 8;
pub const ITALIC: u8 = 16;
pub const MONO: u8 = 32;
pub const UNDERLINE: u8 = 64;
pub const STRIKE: u8 = 128;

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Align {
    Left,
    Center,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Marker {
    None,
    /// A list bullet, by nesting depth
    Bullet(u8),
    Number(u32),
    /// A horizontal rule (the block has no items)
    Rule,
}

#[derive(Debug)]
pub enum Inline {
    /// `link` is 0 for none, else an index into `Doc::links` plus one
    Text {
        text: String,
        style: Style,
        link: u32,
    },
    Image {
        idx: u32,
        link: u32,
    },
    Field(u32),
    Break,
    /// An id or name to jump to (index into `Doc::anchors`)
    Anchor(u32),
    /// Space between table cells
    Gap,
}

#[derive(Debug)]
pub struct Block {
    pub indent: i32,
    /// Pixels above, the larger of the margins that meet here
    pub space: i32,
    pub align: Align,
    pub pre: bool,
    /// A bar at the left (blockquote)
    pub quote: bool,
    pub marker: Marker,
    pub items: Vec<Inline>,
}

pub enum ImgState {
    Pending,
    Loading,
    Ready {
        canvas: Canvas,
        w: i32,
        h: i32,
    },
    /// Shown, then given back to make room for images nearer the view
    /// (-imgnear); loaded again when it comes near. Its size stays, so
    /// the page doesn't move.
    Evicted {
        w: i32,
        h: i32,
    },
    /// Evicted, and loading again: its size stays meanwhile.
    Reloading {
        w: i32,
        h: i32,
    },
    Failed(String),
}

pub struct Image {
    pub url: Option<Url>,
    pub alt: String,
    /// width and height attributes, if numbers
    pub attr_w: Option<i32>,
    pub attr_h: Option<i32>,
    pub state: ImgState,
}

impl Image {
    /// What stands in for the picture: its alt text, or why it isn't shown.
    pub fn label(&self) -> String {
        if !self.alt.is_empty() {
            return self.alt.clone();
        }
        match &self.state {
            ImgState::Failed(why) => format!("[image: {why}]"),
            _ => String::new(),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum FieldKind {
    Text,
    Password,
    Hidden,
    Submit,
    /// <button type=button> and <input type=button/reset>: shown, does nothing
    Button,
    Checkbox,
    Radio,
    Select,
    TextArea,
}

pub struct Field {
    pub form: Option<u32>,
    pub kind: FieldKind,
    pub name: String,
    pub value: String,
    /// The label of a button
    pub label: String,
    pub checked: bool,
    /// <select>: (label, value)
    pub options: Vec<(String, String)>,
    pub selected: usize,
    /// Width in characters, for text fields
    pub size: u32,
}

pub struct Form {
    pub action: Url,
    pub post: bool,
}

pub struct Doc {
    pub url: Url,
    pub title: String,
    pub blocks: Vec<Block>,
    /// Where each link goes, as text: parsed when followed (a parsed URL
    /// is four strings, and a page has hundreds of links)
    pub links: Vec<Box<str>>,
    pub images: Vec<Image>,
    pub fields: Vec<Field>,
    pub forms: Vec<Form>,
    pub anchors: Vec<String>,
    /// <meta http-equiv=refresh>: seconds and where to
    pub refresh: Option<(u32, Url)>,
}

impl Doc {
    /// Every list and string no bigger than what it holds: built a push at a
    /// time, they have up to twice that, and a page is kept as long as it's
    /// shown (on the board, out of the few MB all programs share).
    pub fn shrink(&mut self) {
        for b in &mut self.blocks {
            for it in &mut b.items {
                if let Inline::Text { text, .. } = it {
                    text.shrink_to_fit();
                }
            }
            b.items.shrink_to_fit();
        }
        self.blocks.shrink_to_fit();
        self.links.shrink_to_fit();
        for i in &mut self.images {
            i.alt.shrink_to_fit();
            if let Some(u) = &mut i.url {
                u.shrink();
            }
        }
        self.images.shrink_to_fit();
        self.fields.shrink_to_fit();
        self.forms.shrink_to_fit();
        for a in &mut self.anchors {
            a.shrink_to_fit();
        }
        self.anchors.shrink_to_fit();
    }

    pub fn empty(url: Url) -> Doc {
        Doc {
            url,
            title: String::new(),
            blocks: Vec::new(),
            links: Vec::new(),
            images: Vec::new(),
            fields: Vec::new(),
            forms: Vec::new(),
            anchors: Vec::new(),
            refresh: None,
        }
    }

    /// The name and value pairs a form sends, with the button pressed.
    pub fn form_data(&self, form: u32, submit: Option<u32>) -> Vec<(String, String)> {
        let mut out = Vec::new();
        for (i, f) in self.fields.iter().enumerate() {
            if f.form != Some(form) || f.name.is_empty() {
                continue;
            }
            match f.kind {
                FieldKind::Text | FieldKind::Password | FieldKind::Hidden | FieldKind::TextArea => {
                    out.push((f.name.clone(), f.value.clone()))
                }
                FieldKind::Checkbox | FieldKind::Radio if f.checked => {
                    let v = if f.value.is_empty() {
                        "on".to_string()
                    } else {
                        f.value.clone()
                    };
                    out.push((f.name.clone(), v))
                }
                FieldKind::Select => {
                    if let Some((_, v)) = f.options.get(f.selected) {
                        out.push((f.name.clone(), v.clone()))
                    }
                }
                FieldKind::Submit if submit == Some(i as u32) => {
                    out.push((f.name.clone(), f.value.clone()))
                }
                _ => {}
            }
        }
        out
    }
}
