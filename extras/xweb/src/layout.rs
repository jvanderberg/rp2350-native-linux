// SPDX-License-Identifier: MIT
//! Lay a `Doc` out for a width: blocks one under another, their inline
//! items filled into lines and wrapped at spaces. The result is a list of
//! positioned items, in order down the page, that the window draws and
//! hit-tests.

use crate::doc::*;

/// Text measurement, from the fonts the window has.
pub trait Measure {
    fn width(&mut self, style: Style, s: &str) -> i32;
    fn ascent(&mut self, style: Style) -> i32;
    fn descent(&mut self, style: Style) -> i32;
}

pub const MARGIN: i32 = 10;
const LEADING: i32 = 2;
const GAP: i32 = 14;

#[derive(Debug, Clone)]
pub enum Item {
    /// `y` is the baseline
    Text {
        x: i32,
        y: i32,
        w: i32,
        style: Style,
        link: u32,
        s: String,
    },
    Image {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        idx: u32,
        link: u32,
    },
    Field {
        x: i32,
        y: i32,
        w: i32,
        h: i32,
        idx: u32,
    },
    /// A list marker; `y` is the baseline of the item's first line
    Marker {
        x: i32,
        y: i32,
        marker: Marker,
    },
    Rule {
        x: i32,
        y: i32,
        w: i32,
    },
    /// A blockquote's bar
    Bar {
        x: i32,
        y: i32,
        h: i32,
    },
}

#[derive(Debug, Clone)]
pub struct Placed {
    pub top: i32,
    pub bottom: i32,
    pub item: Item,
}

pub struct Layout {
    pub items: Vec<Placed>,
    pub height: i32,
    pub width: i32,
    /// The y of each of the document's anchors
    pub anchors: Vec<i32>,
    /// The tallest item, for finding what's in a band of the page
    pub tallest: i32,
}

impl Layout {
    /// Indexes of the items that overlap rows [y0, y1).
    pub fn visible(&self, y0: i32, y1: i32) -> impl Iterator<Item = usize> + '_ {
        let from = y0 - self.tallest;
        let start = self.items.partition_point(|p| p.top < from);
        (start..self.items.len())
            .take_while(move |&i| self.items[i].top < y1)
            .filter(move |&i| self.items[i].bottom > y0)
    }

    /// The link (index + 1) at a point on the page, or 0.
    pub fn link_at(&self, x: i32, y: i32) -> u32 {
        for i in self.visible(y, y + 1) {
            let p = &self.items[i];
            match p.item {
                Item::Text { x: tx, w, link, .. } if link != 0 && x >= tx && x < tx + w => {
                    return link
                }
                Item::Image { x: ix, w, link, .. } if link != 0 && x >= ix && x < ix + w => {
                    return link
                }
                _ => {}
            }
        }
        0
    }

    /// The form field at a point on the page.
    pub fn field_at(&self, x: i32, y: i32) -> Option<u32> {
        for i in self.visible(y, y + 1) {
            if let Item::Field { x: fx, w, idx, .. } = self.items[i].item {
                if x >= fx && x < fx + w {
                    return Some(idx);
                }
            }
        }
        None
    }
}

/// Fit w x h into max_w x max_h, keeping the shape; never larger.
pub fn fit(w: i32, h: i32, max_w: i32, max_h: i32) -> (i32, i32) {
    let (w, h) = (w.max(1), h.max(1));
    let (mut tw, mut th) = (w, h);
    if tw > max_w {
        th = (h as i64 * max_w as i64 / w as i64) as i32;
        tw = max_w;
    }
    if th > max_h {
        tw = (tw as i64 * max_h as i64 / th as i64) as i32;
        th = max_h;
    }
    (tw.max(1), th.max(1))
}

pub struct Limits {
    /// Images are shown no bigger than this
    pub img_w: i32,
    pub img_h: i32,
}

/// The size an image takes on the page.
pub fn image_size(img: &Image, m: &mut dyn Measure, avail: i32, lim: &Limits) -> (i32, i32) {
    let max_w = avail.min(lim.img_w).max(16);
    let st = Style::NORMAL;
    let lh = m.ascent(st) + m.descent(st);
    match (&img.state, img.attr_w.zip(img.attr_h)) {
        (
            ImgState::Ready { w, h, .. }
            | ImgState::Evicted { w, h }
            | ImgState::Reloading { w, h },
            _,
        ) => (*w, *h),
        // not here yet: the room its tag asks for
        (ImgState::Pending | ImgState::Loading, Some((w, h))) => fit(w, h, max_w, lim.img_h),
        // a box with its alt text, or why it isn't shown
        _ => {
            let label = img.label();
            if label.is_empty() {
                (16, 16)
            } else {
                ((m.width(st, &label) + 10).min(max_w), lh + 6)
            }
        }
    }
}

pub fn field_size(f: &Field, m: &mut dyn Measure, avail: i32) -> (i32, i32) {
    let st = Style::NORMAL;
    let lh = m.ascent(st) + m.descent(st);
    match f.kind {
        FieldKind::Checkbox | FieldKind::Radio => (13, 13),
        FieldKind::Submit | FieldKind::Button => {
            let label = if f.label.is_empty() {
                "Submit"
            } else {
                f.label.as_str()
            };
            ((m.width(st, label) + 18).min(avail), lh + 8)
        }
        FieldKind::Select => {
            let w = f
                .options
                .iter()
                .map(|(l, _)| m.width(st, l))
                .max()
                .unwrap_or(40);
            ((w + 28).min(avail), lh + 8)
        }
        _ => {
            let cw = m.width(st, "0").max(5);
            (
                (f.size.clamp(4, 60) as i32 * cw + 10).clamp(60, avail.max(60)),
                lh + 8,
            )
        }
    }
}

struct LineItem {
    dx: i32,
    w: i32,
    asc: i32,
    desc: i32,
    kind: LK,
}

enum LK {
    Text { style: Style, link: u32, s: String },
    Image { idx: u32, link: u32, h: i32 },
    Field { idx: u32, h: i32 },
}

struct Liner<'a> {
    m: &'a mut dyn Measure,
    out: Vec<Placed>,
    line: Vec<LineItem>,
    line_w: i32,
    y: i32,
    left: i32,
    avail: i32,
    align: Align,
    first_baseline: Option<i32>,
    tallest: i32,
    /// After a table cell's gap: the next text is a piece of its own
    no_merge: bool,
}

impl Liner<'_> {
    fn end_line(&mut self, empty_style: Option<Style>) {
        if self.line.is_empty() {
            if let Some(st) = empty_style {
                self.y += self.m.ascent(st) + self.m.descent(st) + LEADING;
            }
            return;
        }
        let asc = self.line.iter().map(|i| i.asc).max().unwrap_or(0);
        let desc = self.line.iter().map(|i| i.desc).max().unwrap_or(0);
        let base = self.y + asc;
        if self.first_baseline.is_none() {
            let st = Style::NORMAL;
            let a = self.m.ascent(st);
            // markers sit on the first text line, or level with the top of an image
            self.first_baseline = Some(
                if self.line.iter().any(|i| matches!(i.kind, LK::Text { .. })) {
                    base
                } else {
                    self.y + a
                },
            );
        }
        let shift = if self.align == Align::Center {
            ((self.avail - self.line_w) / 2).max(0)
        } else {
            0
        };
        for li in self.line.drain(..) {
            let x = self.left + shift + li.dx;
            let p = match li.kind {
                LK::Text { style, link, s } => Placed {
                    top: base - li.asc,
                    bottom: base + li.desc,
                    item: Item::Text {
                        x,
                        y: base,
                        w: li.w,
                        style,
                        link,
                        s,
                    },
                },
                LK::Image { idx, link, h } => Placed {
                    top: base - h,
                    bottom: base,
                    item: Item::Image {
                        x,
                        y: base - h,
                        w: li.w,
                        h,
                        idx,
                        link,
                    },
                },
                LK::Field { idx, h } => Placed {
                    top: base - li.asc,
                    bottom: base - li.asc + h,
                    item: Item::Field {
                        x,
                        y: base - li.asc,
                        w: li.w,
                        h,
                        idx,
                    },
                },
            };
            self.tallest = self.tallest.max(p.bottom - p.top);
            self.out.push(p);
        }
        self.y = base + desc + LEADING;
        self.line_w = 0;
    }

    /// Add a piece of text with no breaks in it, at dx; merges with the
    /// previous piece when the style matches.
    fn put_text(&mut self, s: &str, style: Style, link: u32, space: bool) {
        let sw = if space && !self.line.is_empty() {
            self.m.width(style, " ")
        } else {
            0
        };
        let w = self.m.width(style, s);
        let merge = !std::mem::take(&mut self.no_merge);
        if let Some(LineItem {
            kind:
                LK::Text {
                    style: ps,
                    link: pl,
                    s: prev,
                },
            w: pw,
            ..
        }) = self.line.last_mut()
        {
            if merge && *ps == style && *pl == link && prev.len() + s.len() < 200 {
                if sw > 0 {
                    prev.push(' ');
                }
                prev.push_str(s);
                *pw += sw + w;
                self.line_w += sw + w;
                return;
            }
        }
        let asc = self.m.ascent(style);
        let desc = self.m.descent(style);
        let dx = self.line_w + sw;
        self.line.push(LineItem {
            dx,
            w,
            asc,
            desc,
            kind: LK::Text {
                style,
                link,
                s: s.to_string(),
            },
        });
        self.line_w = dx + w;
    }

    /// A word, wrapped onto the next line if it doesn't fit, and broken up
    /// if it doesn't fit on a line of its own.
    fn word(&mut self, word: &str, style: Style, link: u32, space: bool) {
        let sw = if space && !self.line.is_empty() {
            self.m.width(style, " ")
        } else {
            0
        };
        let w = self.m.width(style, word);
        if self.line_w + sw + w <= self.avail {
            self.put_text(word, style, link, space);
            return;
        }
        if !self.line.is_empty() {
            self.end_line(None);
        }
        if w <= self.avail {
            self.put_text(word, style, link, false);
            return;
        }
        // too long for any line: break it where it fills one
        let mut rest = word;
        while !rest.is_empty() {
            let room = self.avail - self.line_w;
            let n = self
                .fit_chars(rest, style, room)
                .max(if self.line.is_empty() { 1 } else { 0 });
            if n == 0 {
                self.end_line(None);
                continue;
            }
            let (a, b) = split_at_char(rest, n);
            self.put_text(a, style, link, false);
            rest = b;
            if !rest.is_empty() {
                self.end_line(None);
            }
        }
    }

    /// How many characters of s fit in w pixels.
    fn fit_chars(&mut self, s: &str, style: Style, w: i32) -> usize {
        let n = s.chars().count();
        let (mut lo, mut hi) = (0, n);
        while lo < hi {
            let mid = (lo + hi).div_ceil(2);
            let (a, _) = split_at_char(s, mid);
            if self.m.width(style, a) <= w {
                lo = mid;
            } else {
                hi = mid - 1;
            }
        }
        lo
    }

    fn boxed(&mut self, w: i32, h: i32, asc: i32, desc: i32, kind: LK, space: bool) {
        let sw = if space && !self.line.is_empty() {
            self.m.width(Style::NORMAL, " ")
        } else {
            0
        };
        if self.line_w + sw + w > self.avail && !self.line.is_empty() {
            self.end_line(None);
        }
        let dx = self.line_w + if self.line.is_empty() { 0 } else { sw };
        let _ = h;
        self.line.push(LineItem {
            dx,
            w,
            asc,
            desc,
            kind,
        });
        self.line_w = dx + w;
    }
}

fn split_at_char(s: &str, n: usize) -> (&str, &str) {
    let i = s.char_indices().nth(n).map_or(s.len(), |(i, _)| i);
    s.split_at(i)
}

pub fn layout(doc: &Doc, width: i32, m: &mut dyn Measure, lim: &Limits) -> Layout {
    let mut anchors = vec![0; doc.anchors.len()];
    let mut l = Liner {
        m,
        out: Vec::new(),
        line: Vec::new(),
        line_w: 0,
        y: 8,
        left: MARGIN,
        avail: 100,
        align: Align::Left,
        first_baseline: None,
        tallest: 0,
        no_merge: false,
    };
    for b in &doc.blocks {
        let indent = b.indent.min(width / 3);
        l.left = MARGIN + indent;
        l.avail = (width - MARGIN - l.left).max(40);
        l.align = b.align;
        l.y += b.space;
        l.first_baseline = None;
        let top = l.y;
        if b.marker == Marker::Rule {
            l.out.push(Placed {
                top: l.y,
                bottom: l.y + 2,
                item: Item::Rule {
                    x: l.left,
                    y: l.y,
                    w: l.avail,
                },
            });
            l.y += 3;
            continue;
        }
        let mut space = false;
        let mut last_style = Style::NORMAL;
        for it in &b.items {
            match it {
                Inline::Text { text, style, link } => {
                    last_style = *style;
                    if b.pre {
                        let mut first = true;
                        for seg in text.split('\n') {
                            if !first {
                                l.end_line(Some(*style));
                            }
                            first = false;
                            if seg.is_empty() {
                                continue;
                            }
                            // keep the spaces: a pre line is one piece, broken where it must
                            let mut rest = seg;
                            while !rest.is_empty() {
                                let room = l.avail - l.line_w;
                                let n = l.fit_chars(rest, *style, room);
                                let n = if n == 0 && l.line.is_empty() { 1 } else { n };
                                if n == 0 {
                                    l.end_line(None);
                                    continue;
                                }
                                let (a, r) = split_at_char(rest, n);
                                l.put_text(a, *style, *link, false);
                                rest = r;
                                if !rest.is_empty() {
                                    l.end_line(None);
                                }
                            }
                        }
                        continue;
                    }
                    if text.starts_with(' ') {
                        space = true;
                    }
                    let mut words = text.split(' ').filter(|w| !w.is_empty()).peekable();
                    while let Some(w) = words.next() {
                        l.word(w, *style, *link, space);
                        space = words.peek().is_some();
                    }
                    if text.ends_with(' ') {
                        space = true;
                    }
                }
                Inline::Image { idx, link } => {
                    let img = &doc.images[*idx as usize];
                    let (w, h) = image_size(img, l.m, l.avail, lim);
                    l.boxed(
                        w,
                        h,
                        h,
                        0,
                        LK::Image {
                            idx: *idx,
                            link: *link,
                            h,
                        },
                        space,
                    );
                    space = false;
                }
                Inline::Field(idx) => {
                    let f = &doc.fields[*idx as usize];
                    let (w, h) = field_size(f, l.m, l.avail);
                    let asc = l.m.ascent(Style::NORMAL) + 4;
                    let asc = if matches!(f.kind, FieldKind::Checkbox | FieldKind::Radio) {
                        11
                    } else {
                        asc
                    };
                    l.boxed(w, h, asc, h - asc, LK::Field { idx: *idx, h }, space);
                    space = true;
                }
                Inline::Break => {
                    if l.line.is_empty() {
                        l.end_line(Some(last_style));
                    } else {
                        l.end_line(None);
                    }
                    space = false;
                }
                Inline::Anchor(i) => anchors[*i as usize] = l.y,
                Inline::Gap => {
                    if !l.line.is_empty() {
                        l.line_w += GAP;
                        l.no_merge = true;
                    }
                    space = false;
                }
            }
        }
        l.end_line(None);
        if let Some(base) = l.first_baseline {
            match b.marker {
                Marker::Bullet(_) => l.out.push(Placed {
                    top: base - 8,
                    bottom: base,
                    item: Item::Marker {
                        x: l.left - 12,
                        y: base,
                        marker: b.marker,
                    },
                }),
                Marker::Number(n) => {
                    let s = format!("{n}.");
                    let w = l.m.width(Style::NORMAL, &s);
                    let a = l.m.ascent(Style::NORMAL);
                    l.out.push(Placed {
                        top: base - a,
                        bottom: base + 2,
                        item: Item::Marker {
                            x: l.left - w - 5,
                            y: base,
                            marker: b.marker,
                        },
                    })
                }
                _ => {}
            }
        }
        if b.quote && l.y > top {
            l.out.push(Placed {
                top,
                bottom: l.y,
                item: Item::Bar {
                    x: l.left - 10,
                    y: top,
                    h: l.y - top - LEADING,
                },
            });
        }
    }
    let tallest = l.tallest.max(64);
    let height = l.y + 12;
    let mut items = l.out;
    // markers and bars are added after their lines: keep the list in order of top
    items.sort_by_key(|p| p.top);
    // no room to spare (they were built a push at a time); kept as long as
    // the page is shown
    for p in &mut items {
        if let Item::Text { s, .. } = &mut p.item {
            s.shrink_to_fit();
        }
    }
    items.shrink_to_fit();
    Layout {
        items,
        height,
        width,
        anchors,
        tallest,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::url::Url;

    struct Fixed;
    impl Measure for Fixed {
        fn width(&mut self, _: Style, s: &str) -> i32 {
            s.chars().count() as i32 * 6
        }
        fn ascent(&mut self, _: Style) -> i32 {
            10
        }
        fn descent(&mut self, _: Style) -> i32 {
            3
        }
    }

    #[test]
    fn wraps() {
        let u = Url::parse("http://x/").unwrap();
        let d = crate::html::parse("<p>aaaa bbbb cccc dddd</p><p>x</p>", &u);
        let lim = Limits {
            img_w: 100,
            img_h: 100,
        };
        // 20 + 10 margins, room for 10 characters a line
        let l = layout(&d, 6 * 10 + 2 * MARGIN, &mut Fixed, &lim);
        let lines: Vec<(i32, String)> = l
            .items
            .iter()
            .filter_map(|p| match &p.item {
                Item::Text { y, s, .. } => Some((*y, s.clone())),
                _ => None,
            })
            .collect();
        assert_eq!(lines[0].1, "aaaa bbbb");
        assert_eq!(lines[1].1, "cccc dddd");
        assert!(lines[1].0 > lines[0].0);
        assert_eq!(lines[2].1, "x");
    }
}
