// SPDX-License-Identifier: MIT
//! The window: a toolbar (back, forward, reload or stop, the address), the
//! page, a scroll bar and a status line, and the loop that loads pages and
//! their images while it handles input.
//!
//! The page is drawn into a canvas on the X server the size of the view.
//! Scrolling copies the canvas onto itself and draws only the strip that
//! came into view, so a scroll costs a few hundred bytes, not a page.
//! Images are sent to the server once, into canvases of their own.

use crate::doc::*;
use crate::html;
use crate::image::{self, Img};
use crate::layout::{self, Item, Layout, Measure};
use crate::net::{self, Fetch, Net, Poll, Request, Response};
use crate::url::{self, Url};
use crate::x11::{self, key, Canvas, Cursor, Event, Font, MOD_ALT, MOD_CTRL, MOD_SHIFT, X11};
use crate::Opts;
use std::collections::HashSet;
use std::time::{Duration, Instant};

const TB_H: i32 = 32;
const ST_H: i32 = 18;
const SB_W: i32 = 11;
const BTN: i32 = 26;
const URL_X: i32 = 3 * (BTN + 2) + 6;
const LINE_STEP: i32 = 40;

const ACCEPT_HTML: &str = "text/html,application/xhtml+xml,text/plain;q=0.9,*/*;q=0.5";
const ACCEPT_IMG: &str = "image/png,image/jpeg,image/gif;q=0.9,*/*;q=0.1";
/// An image the share of the server (-imgkeep) had no room for.
const NO_ROOM: &str = "no room";

const START: &str = r#"<html><head><title>xweb</title></head><body>
<h1>xweb</h1>
<p>A small web browser for an X11 window. It reads pages over HTTP and
HTTPS, never runs JavaScript or loads style sheets, and shows every page in
its own plain style. Images are off by default to save memory; click the
picture icon on the right of the toolbar or press <b>Ctrl+I</b> to load them
as dithered 16-bit pictures.</p>
<h3>Try</h3>
<ul>
<li><a href="https://lite.duckduckgo.com/lite/">DuckDuckGo Lite</a> (search)</li>
<li><a href="https://en.m.wikipedia.org/wiki/RP2350">Wikipedia: RP2350</a></li>
<li><a href="https://news.ycombinator.com/">Hacker News</a></li>
<li><a href="https://text.npr.org/">NPR text</a></li>
<li><a href="https://lite.cnn.com/">CNN lite</a></li>
<li><a href="https://example.com/">example.com</a></li>
</ul>
<h3>Keys &amp; mouse</h3>
<table>
<tr><td><b>Ctrl+L</b>, F6</td><td>type an address, or words to search for</td></tr>
<tr><td><b>Space</b>, PgDn, PgUp, arrows</td><td>scroll</td></tr>
<tr><td><b>Tab</b>, Shift+Tab, Return</td><td>move between links and follow one</td></tr>
<tr><td><b>Backspace</b>, Alt+Left, Alt+Right</td><td>back and forward</td></tr>
<tr><td><b>F5</b>, Ctrl+R</td><td>reload</td></tr>
<tr><td><b>Escape</b></td><td>stop loading</td></tr>
<tr><td><b>Ctrl+I</b>, picture icon</td><td>images on or off</td></tr>
<tr><td><b>Double-click / right-click / middle-click</b></td><td>copy address bar URL (right/middle-click also copies a link)</td></tr>
<tr><td><b>Ctrl+Q</b></td><td>quit</td></tr>
</table>
</body></html>"#;

struct Colors {
    bg: u32,
    text: u32,
    link: u32,
    visited: u32,
    faint: u32,
    rule: u32,
    chrome: u32,
    chrome_edge: u32,
    icon: u32,
    icon_off: u32,
    hover: u32,
    field_edge: u32,
    focus: u32,
    select_bg: u32,
    button: u32,
    error: u32,
    placeholder: u32,
    thumb: u32,
    track: u32,
}

/// Core fonts by style, opened when first used.
struct Fonts {
    slots: [Option<(Font, i32, i32)>; 64],
    opened: usize,
}

impl Fonts {
    fn key(st: Style) -> (u8, bool, bool, bool) {
        let mono = st.mono();
        let mut size = st.size();
        let mut italic = st.italic();
        if mono && size > SIZE_NORMAL {
            size = SIZE_NORMAL;
        }
        if size >= SIZE_H3 {
            italic = false;
        }
        (size, st.bold() || size >= SIZE_H3, italic, mono)
    }

    fn get(&mut self, x: &mut X11, st: Style) -> (Font, i32, i32) {
        let (size, bold, italic, mono) = Fonts::key(st);
        let slot =
            (size as usize) | (bold as usize) << 3 | (italic as usize) << 4 | (mono as usize) << 5;
        if let Some(f) = self.slots[slot] {
            return f;
        }
        // the X library holds 16 fonts: past a dozen, make do with a plainer one
        let f = if self.opened >= 12 && slot != SIZE_NORMAL as usize {
            let plainer = if italic {
                Style(st.0 & !ITALIC)
            } else if bold && size < SIZE_H3 {
                Style(st.0 & !BOLD)
            } else {
                Style::NORMAL
            };
            self.get(x, plainer)
        } else {
            self.open(x, size, bold, italic, mono)
        };
        self.slots[slot] = Some(f);
        f
    }

    fn open(
        &mut self,
        x: &mut X11,
        size: u8,
        bold: bool,
        italic: bool,
        mono: bool,
    ) -> (Font, i32, i32) {
        let px = [10, 12, 14, 18, 24][size as usize];
        let fam = if mono { "courier" } else { "helvetica" };
        let wt = if bold { "bold" } else { "medium" };
        let mut pats = Vec::new();
        for sl in if italic { ["o", "i"] } else { ["r", "r"] } {
            pats.push(format!(
                "-*-{fam}-{wt}-{sl}-normal--{px}-*-*-*-*-*-iso8859-1"
            ));
        }
        if mono {
            pats.push(format!("-*-*-{wt}-r-normal--{px}-*-*-*-m-*-iso8859-1"));
            pats.push(format!("-*-*-*-r-normal--{px}-*-*-*-c-*-iso8859-1"));
        }
        pats.push(format!("-*-*-{wt}-r-normal--{px}-*-*-*-p-*-iso8859-1"));
        pats.push(format!("-*-*-*-*-*--{px}-*-*-*-*-*-iso8859-1"));
        pats.dedup();
        let mut f = Font::FIXED;
        for p in &pats {
            f = x.font(p);
            if f != Font::FIXED {
                self.opened += 1;
                break;
            }
        }
        (f, x.font_ascent(f), x.font_descent(f))
    }
}

struct Meas<'a> {
    x: &'a mut X11,
    f: &'a mut Fonts,
}

impl Measure for Meas<'_> {
    fn width(&mut self, st: Style, s: &str) -> i32 {
        let f = self.f.get(self.x, st).0;
        self.x.text_width(f, s)
    }
    fn ascent(&mut self, st: Style) -> i32 {
        self.f.get(self.x, st).1
    }
    fn descent(&mut self, st: Style) -> i32 {
        self.f.get(self.x, st).2
    }
}

/// For -dump: every character 6 pixels wide.
struct FixedMeasure;

impl Measure for FixedMeasure {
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

struct Page {
    doc: Doc,
    lay: Layout,
    scroll: i32,
}

struct Hist {
    url: Url,
    post: Option<(String, Vec<u8>)>,
    scroll: i32,
}

struct PageLoad {
    fetch: Fetch,
    url: Url,
    post: Option<(String, Vec<u8>)>,
    redirects: u32,
    restore: Option<i32>,
}

struct Popup {
    field: u32,
    x: i32,
    y: i32,
    w: i32,
    row: i32,
    top: usize,
    rows: usize,
    hover: usize,
}

#[derive(Clone, Copy, PartialEq)]
enum Btn {
    Back,
    Forward,
    Reload,
    Images,
}

pub struct App {
    x: X11,
    /// a palette screen's colours, for reducing images to its entries
    /// (made at the first image)
    pal: Option<image::Palette>,
    fonts: Fonts,
    net: Net,
    o: Opts,
    c: Colors,
    page: Option<Page>,
    hist: Vec<Hist>,
    hpos: usize,
    loading: Option<PageLoad>,
    img: Option<(Fetch, u32)>,
    status: String,
    status_err: bool,
    url_text: String,
    url_cursor: usize,
    url_focus: bool,
    url_all: bool,
    field: Option<u32>,
    focus_item: Option<usize>,
    hover_link: u32,
    hover_btn: Option<Btn>,
    last_mouse: Option<(i32, i32)>,
    last_url_click: Option<(Instant, i32)>,
    visited: HashSet<String>,
    canvas: Option<(Canvas, i32, i32)>,
    drawn_scroll: Option<i32>,
    bands: Vec<(i32, i32)>,
    dirty_chrome: bool,
    dirty_status: bool,
    resize_at: Option<Instant>,
    drag: Option<i32>,
    refresh_at: Option<(Instant, Url)>,
    popup: Option<Popup>,
    quit: bool,
    last_progress: (Instant, usize),
}

fn now() -> Instant {
    Instant::now()
}

impl App {
    pub fn new(mut x: X11, o: Opts) -> App {
        let c = Colors {
            bg: x.rgb(255, 255, 255),
            text: x.rgb(26, 26, 26),
            link: x.rgb(20, 70, 200),
            visited: x.rgb(110, 50, 160),
            faint: x.rgb(110, 110, 110),
            rule: x.rgb(200, 200, 200),
            chrome: x.rgb(236, 236, 236),
            chrome_edge: x.rgb(190, 190, 190),
            icon: x.rgb(60, 60, 60),
            icon_off: x.rgb(175, 175, 175),
            hover: x.rgb(218, 218, 218),
            field_edge: x.rgb(150, 150, 150),
            focus: x.rgb(60, 120, 230),
            select_bg: x.rgb(190, 215, 250),
            button: x.rgb(228, 228, 228),
            error: x.rgb(190, 30, 30),
            placeholder: x.rgb(238, 238, 238),
            thumb: x.rgb(170, 170, 170),
            track: x.rgb(245, 245, 245),
        };
        x.background(c.bg);
        x.window("xweb", o.width, o.height);
        x.min_size(320, 200);
        let net = Net::new(&o.user_agent);
        let mut a = App {
            x,
            pal: None,
            fonts: Fonts {
                slots: [None; 64],
                opened: 0,
            },
            net,
            c,
            page: None,
            hist: Vec::new(),
            hpos: 0,
            loading: None,
            img: None,
            status: String::new(),
            status_err: false,
            url_text: String::new(),
            url_cursor: 0,
            url_focus: false,
            url_all: false,
            field: None,
            focus_item: None,
            hover_link: 0,
            hover_btn: None,
            last_mouse: None,
            last_url_click: None,
            visited: HashSet::new(),
            canvas: None,
            drawn_scroll: None,
            bands: Vec::new(),
            dirty_chrome: true,
            dirty_status: true,
            resize_at: None,
            drag: None,
            refresh_at: None,
            popup: None,
            quit: false,
            last_progress: (now(), 0),
            o,
        };
        // the UI font first, so it always has a slot
        a.fonts.get(&mut a.x, Style::NORMAL);
        let start = a.o.url.clone();
        match start.as_deref().and_then(url::from_address_bar) {
            Some(u) => a.navigate(u, None, true),
            None => a.navigate(Url::parse("about:start").unwrap(), None, true),
        }
        if start.is_some() && a.page.is_none() && a.loading.is_none() {
            // a bad address on the command line: still show the start page
            a.navigate(Url::parse("about:start").unwrap(), None, false);
        }
        a
    }

    // ------------------------------------------------------------ geometry

    fn view_h(&self) -> i32 {
        (self.x.height() - TB_H - ST_H).max(1)
    }

    fn view_w(&self) -> i32 {
        (self.x.width() - SB_W).max(1)
    }

    fn max_scroll(&self) -> i32 {
        self.page
            .as_ref()
            .map_or(0, |p| (p.lay.height - self.view_h()).max(0))
    }

    fn lim(&self) -> layout::Limits {
        layout::Limits {
            img_w: self.o.img_w,
            img_h: self.o.img_h,
        }
    }

    fn relayout(&mut self) {
        let w = self.view_w();
        let vh = self.view_h();
        let lim = self.lim();
        let Some(p) = self.page.as_mut() else { return };
        let mut m = Meas {
            x: &mut self.x,
            f: &mut self.fonts,
        };
        p.lay = layout::layout(&p.doc, w, &mut m, &lim);
        let max = (p.lay.height - vh).max(0);
        p.scroll = p.scroll.clamp(0, max);
        self.focus_item = None;
        self.drawn_scroll = None;
        self.refresh_hover();
    }

    // --------------------------------------------------------- navigation

    fn set_status(&mut self, s: impl Into<String>, err: bool) {
        self.status = s.into();
        self.status_err = err;
        self.dirty_status = true;
    }

    fn cancel_loads(&mut self) {
        self.loading = None;
        if let Some((_, idx)) = self.img.take() {
            if let Some(p) = self.page.as_mut() {
                if let Some(i) = p.doc.images.get_mut(idx as usize) {
                    i.state = ImgState::Pending;
                }
            }
        }
        self.refresh_at = None;
    }

    /// Open a URL. `push`: a new history entry (else the current one is
    /// being reloaded or revisited).
    fn navigate(&mut self, u: Url, post: Option<(String, Vec<u8>)>, push: bool) {
        self.navigate_restore(u, post, push, None)
    }

    fn navigate_restore(
        &mut self,
        u: Url,
        post: Option<(String, Vec<u8>)>,
        push: bool,
        restore: Option<i32>,
    ) {
        self.url_focus = false;
        self.field = None;
        self.popup = None;
        // a jump within the page
        if post.is_none() && restore.is_none() && push && u.fragment.is_some() {
            if let Some(p) = &self.page {
                if p.doc.url.without_fragment() == u.without_fragment() {
                    self.save_scroll();
                    self.push_hist(u.clone(), None);
                    self.jump_to_fragment(&u);
                    self.visited.insert(u.to_string());
                    self.drawn_scroll = None;
                    self.set_url_text(&u);
                    return;
                }
            }
        }
        self.cancel_loads();
        if push {
            self.save_scroll();
            self.push_hist(u.clone(), post.clone());
        }
        self.set_url_text(&u);
        self.dirty_chrome = true;
        if u.scheme == "about" {
            let html = match u.path.as_str() {
                "blank" => "<html></html>".to_string(),
                _ => START.to_string(),
            };
            let doc = html::parse(&html, &u);
            self.show_doc(doc, restore, None);
            self.set_status("", false);
            return;
        }
        if u.scheme == "data" {
            match net::data_url(&u) {
                Some((mime, body)) => {
                    let resp = Response {
                        url: u.clone(),
                        status: 200,
                        headers: vec![("Content-Type".into(), mime)],
                        body,
                        truncated: false,
                    };
                    self.page_loaded(resp, restore);
                }
                None => self.error_page(&u, "That data: URL can't be read."),
            }
            return;
        }
        self.set_status(format!("Connecting to {}...", u.host), false);
        if self.last_mouse.is_none_or(|(_, y)| y >= TB_H) {
            self.x.cursor(Cursor::Wait);
        }
        self.render(); // show it before the connect blocks
        let req = Request {
            url: u.clone(),
            post: post.clone(),
            max_bytes: self.o.page_bytes,
            truncate: true,
            accept: ACCEPT_HTML,
            referer: None,
            save: None,
        };
        match self.net.start(req) {
            Ok(f) => {
                self.loading = Some(PageLoad {
                    fetch: f,
                    url: u.clone(),
                    post,
                    redirects: 0,
                    restore,
                });
                self.last_progress = (now(), 0);
                self.set_status(format!("Loading {}...", u.host), false);
                self.refresh_hover();
            }
            Err(e) => self.error_page(&u, &e),
        }
        self.dirty_chrome = true;
    }

    fn push_hist(&mut self, u: Url, post: Option<(String, Vec<u8>)>) {
        if !self.hist.is_empty() {
            self.hist.truncate(self.hpos + 1);
        }
        self.hist.push(Hist {
            url: u,
            post,
            scroll: 0,
        });
        if self.hist.len() > 100 {
            self.hist.remove(0);
        }
        self.hpos = self.hist.len() - 1;
    }

    fn save_scroll(&mut self) {
        if let (Some(p), Some(h)) = (&self.page, self.hist.get_mut(self.hpos)) {
            h.scroll = p.scroll;
        }
    }

    fn go_history(&mut self, delta: i32) {
        let to = self.hpos as i32 + delta;
        if to < 0 || to as usize >= self.hist.len() {
            return;
        }
        self.save_scroll();
        self.hpos = to as usize;
        let (u, post, scroll) = {
            let h = &self.hist[self.hpos];
            (h.url.clone(), h.post.clone(), h.scroll)
        };
        // the same document, another anchor: no need to load it again
        if let Some(p) = &self.page {
            if p.doc.url.without_fragment() == u.without_fragment()
                && post.is_none()
                && self.loading.is_none()
            {
                self.set_url_text(&u);
                self.set_scroll(scroll);
                self.dirty_chrome = true;
                return;
            }
        }
        self.navigate_restore(u, post, false, Some(scroll));
    }

    fn reload(&mut self) {
        if let Some(h) = self.hist.get(self.hpos) {
            let (u, post) = (h.url.clone(), h.post.clone());
            let s = self.page.as_ref().map_or(0, |p| p.scroll);
            self.navigate_restore(u, post, false, Some(s));
        }
    }

    fn stop(&mut self) {
        let was = self.loading.is_some() || self.img.is_some();
        self.cancel_loads();
        if let Some(p) = self.page.as_mut() {
            for i in &mut p.doc.images {
                match i.state {
                    ImgState::Pending | ImgState::Loading => {
                        i.state = ImgState::Failed("stopped".into())
                    }
                    ImgState::Reloading { w, h } => i.state = ImgState::Evicted { w, h },
                    _ => {}
                }
            }
        }
        if was {
            self.set_status("Stopped", false);
        }
        self.dirty_chrome = true;
        self.refresh_hover();
    }

    fn set_url_text(&mut self, u: &Url) {
        self.url_text = if u.scheme == "about" && u.path == "start" {
            String::new()
        } else {
            u.to_string()
        };
        self.url_cursor = self.url_text.chars().count();
        self.url_all = false;
        self.dirty_chrome = true;
    }

    fn error_page(&mut self, u: &Url, msg: &str) {
        let esc = |s: &str| {
            s.replace('&', "&amp;")
                .replace('<', "&lt;")
                .replace('>', "&gt;")
                .replace('"', "&quot;")
        };
        let html = format!(
            "<html><head><title>Can't open {}</title></head><body><h2>Can't open this page</h2>\
             <p><b>{}</b></p><p>{}</p><p><a href=\"{}\">Try again</a></p></body></html>",
            esc(&u.host),
            esc(&u.to_string()),
            esc(msg),
            esc(&u.to_string())
        );
        let doc = html::parse(&html, u);
        self.show_doc(doc, None, None);
        self.set_status(msg.to_string(), true);
    }

    fn jump_to_fragment(&mut self, u: &Url) {
        let Some(frag) = u.fragment.clone() else {
            return;
        };
        let frag = String::from_utf8_lossy(&url::percent_decode(&frag)).into_owned();
        let y = self.page.as_ref().and_then(|p| {
            let i = p.doc.anchors.iter().position(|a| *a == frag)?;
            Some(p.lay.anchors[i])
        });
        if let Some(y) = y {
            self.set_scroll(y - 4);
        } else if frag.is_empty() || frag == "top" {
            self.set_scroll(0);
        }
    }

    /// The page shown let go of, and its images on the server freed.
    fn drop_page(&mut self) {
        if let Some(old) = self.page.take() {
            for i in old.doc.images {
                if let ImgState::Ready { canvas, .. } = i.state {
                    self.x.free_canvas(canvas);
                }
            }
        }
    }

    fn show_doc(&mut self, doc: Doc, restore: Option<i32>, note: Option<String>) {
        self.drop_page();
        let title: String = doc.title.chars().take(120).fold(String::new(), |mut s, c| {
            html::push_latin1(&mut s, c);
            s
        });
        self.x.set_title(&if title.is_empty() {
            "xweb".to_string()
        } else {
            format!("{title} - xweb")
        });
        if let Some((secs, u)) = &doc.refresh {
            if *secs <= 5 && u.without_fragment() != doc.url.without_fragment() {
                self.refresh_at = Some((now() + Duration::from_secs(*secs as u64), u.clone()));
            }
        }
        let url = doc.url.clone();
        let w = self.view_w();
        let lim = self.lim();
        let mut m = Meas {
            x: &mut self.x,
            f: &mut self.fonts,
        };
        let lay = layout::layout(&doc, w, &mut m, &lim);
        self.page = Some(Page {
            doc,
            lay,
            scroll: 0,
        });
        self.focus_item = None;
        self.hover_link = 0;
        self.drawn_scroll = None;
        self.dirty_chrome = true;
        match restore {
            Some(s) => self.set_scroll(s),
            None => {
                self.set_scroll(0);
                self.jump_to_fragment(&url);
            }
        }
        let n = self.page.as_ref().map_or(0, |p| {
            p.doc.images.iter().filter(|i| i.url.is_some()).count()
        });
        let mut s = note.unwrap_or_default();
        if n > 0 && !self.o.images {
            s = format!(
                "{s}{}{n} images not loaded (Ctrl+I)",
                if s.is_empty() { "" } else { "; " }
            );
        }
        self.set_status(s, false);
        self.refresh_hover();
    }

    /// A page arrived: follow a redirect, or show it.
    fn page_loaded(&mut self, r: Response, restore: Option<i32>) {
        let prev = self.loading.take();
        let redirect = matches!(r.status, 301 | 302 | 303 | 307 | 308);
        if redirect {
            if let Some(to) = r.header("location").and_then(|l| r.url.join(l)) {
                let (redirects, post) = match prev {
                    Some(l) => (l.redirects, l.post),
                    None => (0, None),
                };
                if redirects >= 10 {
                    self.error_page(&r.url, "Too many redirects.");
                    return;
                }
                let keep_post = matches!(r.status, 307 | 308);
                let post = if keep_post { post } else { None };
                let mut to = to;
                if to.fragment.is_none() {
                    to.fragment = r.url.fragment.clone();
                }
                if let Some(h) = self.hist.get_mut(self.hpos) {
                    h.url = to.clone();
                    h.post = post.clone();
                }
                self.set_url_text(&to);
                if !to.is_http() {
                    self.error_page(&to, "The page moved somewhere xweb can't go.");
                    return;
                }
                self.set_status(format!("Connecting to {}...", to.host), false);
                self.render();
                let req = Request {
                    url: to.clone(),
                    post: post.clone(),
                    max_bytes: self.o.page_bytes,
                    truncate: true,
                    accept: ACCEPT_HTML,
                    referer: None,
                    save: None,
                };
                match self.net.start(req) {
                    Ok(f) => {
                        self.loading = Some(PageLoad {
                            fetch: f,
                            url: to,
                            post,
                            redirects: redirects + 1,
                            restore,
                        })
                    }
                    Err(e) => self.error_page(&to, &e),
                }
                return;
            }
        }
        let mut u = r.url.clone();
        if let Some(h) = self.hist.get(self.hpos) {
            if h.url.without_fragment() == u.without_fragment() {
                u.fragment = h.url.fragment.clone();
            }
        }
        self.visited.insert(u.to_string());
        self.visited.insert(u.without_fragment().to_string());
        let ct = r
            .header("content-type")
            .unwrap_or("text/html")
            .to_ascii_lowercase();
        let size_kb = r.body.len().div_ceil(1024);
        let mut note = String::new();
        if r.status >= 400 {
            note = format!("HTTP {}", r.status);
        }
        if r.truncated {
            note = format!(
                "{note}{}cut at {} KB (-pagekb)",
                if note.is_empty() { "" } else { "; " },
                size_kb
            );
        }
        let ct_header = r.header("content-type").map(str::to_string);
        // this replaces the page shown: that one let go of first, so the
        // two are never held at once
        self.drop_page();
        let doc = if ct.starts_with("text/html")
            || ct.starts_with("application/xhtml")
            || ct.is_empty()
        {
            let text = html::decode(r.body, ct_header.as_deref());
            html::parse(&text, &u)
        } else if ct.starts_with("text/") {
            let text = html::decode(r.body, ct_header.as_deref());
            html::plain(&text, &u)
        } else if ct.starts_with("image/") {
            // an image on its own: a page with just the picture
            let mut d = Doc::empty(u.clone());
            d.title = u.path.rsplit('/').next().unwrap_or("").to_string();
            let mut img = crate::doc::Image {
                url: Some(u.clone()),
                alt: String::new(),
                attr_w: None,
                attr_h: None,
                state: ImgState::Loading,
            };
            img.state = self.make_image(r.body, None);
            d.images.push(img);
            d.blocks.push(Block {
                indent: 0,
                space: 0,
                align: Align::Left,
                pre: false,
                quote: false,
                marker: Marker::None,
                items: vec![Inline::Image { idx: 0, link: 0 }],
            });
            d
        } else {
            let html = format!(
                "<html><body><h2>Not a page</h2><p>{} is <b>{}</b>, {} KB, which xweb can't show.</p></body></html>",
                u, ct, size_kb
            );
            html::parse(&html, &u)
        };
        self.show_doc(
            doc,
            restore,
            if note.is_empty() { None } else { Some(note) },
        );
        if let Some(h) = self.hist.get_mut(self.hpos) {
            h.url = u.clone();
        }
        self.set_url_text(&u);
    }

    // -------------------------------------------------------------- images

    /// The pending image nearest the view: those in view first, then below.
    fn next_image(&self) -> Option<u32> {
        let p = self.page.as_ref()?;
        let (top, bottom) = (p.scroll, p.scroll + self.view_h());
        let mut best: Option<(i64, u32)> = None;
        for it in &p.lay.items {
            if let Item::Image { idx, y, h, .. } = it.item {
                let img = &p.doc.images[idx as usize];
                if !matches!(img.state, ImgState::Pending | ImgState::Evicted { .. })
                    || img.url.is_none()
                {
                    continue;
                }
                let d = view_distance(y, h, top, bottom);
                if self.o.img_near && d > (bottom - top) as i64 {
                    continue; // not near: when it comes near
                }
                if best.is_none_or(|(bd, _)| d < bd) {
                    best = Some((d, idx));
                }
            }
        }
        best.map(|(_, i)| i)
    }

    fn start_image(&mut self) {
        if !self.o.images || self.img.is_some() || self.loading.is_some() {
            return;
        }
        while let Some(idx) = self.next_image() {
            let Some(p) = self.page.as_mut() else { return };
            let referer = Some(p.doc.url.without_fragment().to_string());
            let img = &mut p.doc.images[idx as usize];
            let Some(u) = img.url.clone() else { continue };
            // an evicted one keeps its size while it loads again
            img.state = match img.state {
                ImgState::Evicted { w, h } => ImgState::Reloading { w, h },
                _ => ImgState::Loading,
            };
            if u.scheme == "data" {
                let st = match net::data_url(&u) {
                    Some((_, b)) if b.len() <= self.o.img_bytes => self.make_image(b, Some(idx)),
                    Some(_) => ImgState::Failed("too big".into()),
                    None => ImgState::Failed("bad data: URL".into()),
                };
                self.image_done(idx, st);
                continue;
            }
            self.update_image_status();
            self.render();
            let req = Request {
                url: u,
                post: None,
                max_bytes: self.o.img_bytes,
                truncate: false,
                accept: ACCEPT_IMG,
                referer,
                save: None,
            };
            match self.net.start(req) {
                Ok(f) => {
                    self.img = Some((f, idx));
                    return;
                }
                Err(e) => self.image_done(idx, ImgState::Failed(e)),
            }
        }
        self.update_image_status();
    }

    fn update_image_status(&mut self) {
        if self.loading.is_some() || self.status_err {
            return;
        }
        let Some(p) = &self.page else { return };
        let total = p.doc.images.iter().filter(|i| i.url.is_some()).count();
        if total == 0 || !self.o.images {
            return;
        }
        let done = p
            .doc
            .images
            .iter()
            .filter(|i| {
                matches!(
                    i.state,
                    ImgState::Ready { .. } | ImgState::Evicted { .. } | ImgState::Failed(_)
                )
            })
            .count();
        let failed = p
            .doc
            .images
            .iter()
            .filter(|i| matches!(i.state, ImgState::Failed(_)))
            .count();
        // (-imgnear: those far from the view wait, and aren't counted
        // as loading)
        let busy = self.img.is_some() || self.next_image().is_some();
        let s = if done < total && busy {
            format!("Images {done} of {total}")
        } else if failed > 0 {
            format!("{} images, {failed} not shown", total)
        } else {
            String::new()
        };
        if s != self.status {
            self.set_status(s, false);
        }
    }

    /// Decode and send an image to the server.
    fn make_image(&mut self, data: Vec<u8>, idx: Option<u32>) -> ImgState {
        let want = idx.and_then(|i| {
            let img = &self.page.as_ref()?.doc.images[i as usize];
            Some((img.attr_w?, img.attr_h?))
        });
        if self.pal.is_none() && self.x.palette_screen() {
            self.pal = Some(image::Palette::new(self.x.palette()));
        }
        let lim = image::Limits {
            max_w: self.o.img_w.min(self.view_w() - 2 * layout::MARGIN).max(16),
            max_h: self.o.img_h,
            budget: self.o.img_budget,
            pal: self.pal.as_ref(),
        };
        let bg = [255, 255, 255];
        match image::decode(data, want, &lim, bg) {
            Ok(img) => self.upload(img),
            Err(e) => ImgState::Failed(e),
        }
    }

    fn upload(&mut self, img: Img) -> ImgState {
        // the images already on the server: every canvas but the page's
        let page = self.canvas.map_or(0, |(_, w, h)| self.x.canvas_cost(w, h));
        let need = self.x.canvas_cost(img.w, img.h);
        if need > self.o.img_keep {
            return ImgState::Failed("too big".into());
        }
        if self.o.img_near {
            self.evict_far(need, page);
        }
        let held = self.x.canvas_bytes().saturating_sub(page);
        if held + need > self.o.img_keep {
            // the share is full of images near the view: tried again
            // when the view moves (`set_scroll`)
            return ImgState::Failed(NO_ROOM.into());
        }
        let c = self.x.canvas(img.w, img.h);
        self.x.target(Some(c));
        if img.indexed {
            self.x.image8(0, 0, img.w, img.h, &img.px);
        } else {
            self.x.image565(0, 0, img.w, img.h, &img.px);
        }
        self.x.target(None);
        ImgState::Ready {
            canvas: c,
            w: img.w,
            h: img.h,
        }
    }

    /// Give back the images far from the view (farther than `next_image`
    /// loads, so they aren't loaded again at once), farthest first, until
    /// `need` more bytes fit in the share of the server they may take
    /// (the page's own canvas, `page` bytes, isn't in it).
    fn evict_far(&mut self, need: usize, page: usize) {
        let vh = self.view_h();
        let Some(p) = self.page.as_mut() else { return };
        let (top, bottom) = (p.scroll, p.scroll + vh);
        let mut far: Vec<(i64, u32)> = p
            .lay
            .items
            .iter()
            .filter_map(|it| match it.item {
                Item::Image { idx, y, h, .. }
                    if matches!(p.doc.images[idx as usize].state, ImgState::Ready { .. }) =>
                {
                    Some((view_distance(y, h, top, bottom), idx))
                }
                _ => None,
            })
            .filter(|&(d, _)| d > (bottom - top) as i64)
            .collect();
        far.sort_unstable();
        while self.x.canvas_bytes().saturating_sub(page) + need > self.o.img_keep {
            let Some((_, idx)) = far.pop() else { break };
            let img = &mut p.doc.images[idx as usize];
            if let ImgState::Ready { canvas, w, h } = img.state {
                self.x.free_canvas(canvas);
                img.state = ImgState::Evicted { w, h };
            }
        }
    }

    fn image_done(&mut self, idx: u32, st: ImgState) {
        let w = self.view_w();
        let lim = self.lim();
        let vh = self.view_h();
        let Some(p) = self.page.as_mut() else {
            if let ImgState::Ready { canvas, .. } = st {
                self.x.free_canvas(canvas);
            }
            return;
        };
        // where it is now, and how big
        let old = p.lay.items.iter().find_map(|it| match it.item {
            Item::Image {
                idx: i, y, w, h, ..
            } if i == idx => Some((y, w, h)),
            _ => None,
        });
        p.doc.images[idx as usize].state = st;
        let mut m = Meas {
            x: &mut self.x,
            f: &mut self.fonts,
        };
        let (nw, nh) = layout::image_size(&p.doc.images[idx as usize], &mut m, w, &lim);
        match old {
            Some((y, ow, oh)) if ow == nw && oh == nh => {
                // same size: draw just that part of the page
                self.bands.push((y, y + oh));
            }
            Some((y, _, oh)) => {
                let old_h = p.lay.height;
                p.lay = layout::layout(&p.doc, w, &mut m, &lim);
                // keep the same text in view when the change is above it:
                // everything below moved by the change in the page's height
                if y + oh <= p.scroll {
                    p.scroll += p.lay.height - old_h;
                }
                p.scroll = p.scroll.clamp(0, (p.lay.height - vh).max(0));
                self.drawn_scroll = None;
                self.focus_item = None;
            }
            None => {}
        }
    }

    // ---------------------------------------------------------- loading

    fn poll_loads(&mut self) {
        if let Some(l) = self.loading.as_mut() {
            match self.net.step(&mut l.fetch) {
                Poll::Pending => {
                    let got = l.fetch.received;
                    if got != self.last_progress.1
                        && self.last_progress.0.elapsed() > Duration::from_millis(150)
                    {
                        self.last_progress = (now(), got);
                        let total = l
                            .fetch
                            .expected
                            .map(|n| format!(" of {}", n.div_ceil(1024)))
                            .unwrap_or_default();
                        let host = l.url.host.clone();
                        self.set_status(
                            format!("Loading {host}... {}{total} KB", got.div_ceil(1024)),
                            false,
                        );
                    }
                }
                Poll::Done(r) => {
                    let restore = l.restore;
                    self.set_status("Reading the page...", false);
                    self.render();
                    self.page_loaded(r, restore);
                    self.dirty_chrome = true;
                }
                Poll::Failed(e) => {
                    let u = l.url.clone();
                    self.loading = None;
                    self.error_page(&u, &e);
                    self.dirty_chrome = true;
                }
            }
        }
        if let Some((f, idx)) = self.img.as_mut() {
            let idx = *idx;
            match self.net.step(f) {
                Poll::Pending => {}
                Poll::Done(r) => {
                    self.img = None;
                    let st = if r.status != 200 {
                        ImgState::Failed(format!("HTTP {}", r.status))
                    } else {
                        self.make_image(r.body, Some(idx))
                    };
                    self.image_done(idx, st);
                    self.update_image_status();
                }
                Poll::Failed(e) => {
                    self.img = None;
                    self.image_done(idx, ImgState::Failed(e));
                    self.update_image_status();
                }
            }
        }
        if self.loading.is_none() && self.img.is_none() {
            self.start_image();
        }
    }

    // ------------------------------------------------------------ scroll

    fn set_scroll(&mut self, s: i32) {
        let max = self.max_scroll();
        let mut changed = false;
        if let Some(p) = self.page.as_mut() {
            let ns = s.clamp(0, max);
            changed = ns != p.scroll;
            p.scroll = ns;
            if changed && self.o.img_near {
                // what didn't fit may now: those near the view were given
                // room by moving it
                for i in &mut p.doc.images {
                    if matches!(i.state, ImgState::Failed(ref s) if s == NO_ROOM) {
                        i.state = ImgState::Pending;
                    }
                }
            }
        }
        if changed {
            self.refresh_hover();
        }
    }

    fn scroll_by(&mut self, d: i32) {
        let s = self.page.as_ref().map_or(0, |p| p.scroll);
        self.set_scroll(s + d);
    }

    // ------------------------------------------------------------- forms

    fn submit(&mut self, form: u32, button: Option<u32>) {
        let Some(p) = &self.page else { return };
        let Some(f) = p.doc.forms.get(form as usize) else {
            return;
        };
        // Return in a field: the form's first submit button counts as pressed
        let button = button.or_else(|| {
            p.doc
                .fields
                .iter()
                .position(|x| x.form == Some(form) && x.kind == FieldKind::Submit)
                .map(|i| i as u32)
        });
        let data = url::form_encode(&p.doc.form_data(form, button));
        let mut action = f.action.clone();
        if f.post {
            self.navigate(
                action,
                Some((
                    "application/x-www-form-urlencoded".into(),
                    data.into_bytes(),
                )),
                true,
            );
        } else {
            let base = action.path.split('?').next().unwrap_or("/").to_string();
            action.path = format!("{base}?{data}");
            action.fragment = None;
            self.navigate(action, None, true);
        }
    }

    fn field_rect(&self, idx: u32) -> Option<(i32, i32, i32, i32)> {
        let p = self.page.as_ref()?;
        p.lay.items.iter().find_map(|it| match it.item {
            Item::Field { x, y, w, h, idx: i } if i == idx => Some((x, y, w, h)),
            _ => None,
        })
    }

    fn redraw_field(&mut self, idx: u32) {
        if let Some((_, y, _, h)) = self.field_rect(idx) {
            self.bands.push((y - 1, y + h + 1));
        }
    }

    fn click_field(&mut self, idx: u32, shift: bool) {
        let Some((kind, form)) = self.page.as_ref().map(|p| {
            let f = &p.doc.fields[idx as usize];
            (f.kind, f.form)
        }) else {
            return;
        };
        if let Some(o) = self.field.take() {
            self.redraw_field(o);
        }
        let Some(p) = self.page.as_mut() else { return };
        match kind {
            FieldKind::Text | FieldKind::Password | FieldKind::TextArea => {
                self.field = Some(idx);
                self.url_focus = false;
                self.dirty_chrome = true;
            }
            FieldKind::Checkbox => {
                let f = &mut p.doc.fields[idx as usize];
                f.checked = !f.checked;
            }
            FieldKind::Radio => {
                let name = p.doc.fields[idx as usize].name.clone();
                let mut changed = Vec::new();
                for (i, f) in p.doc.fields.iter_mut().enumerate() {
                    if f.kind == FieldKind::Radio && f.form == form && f.name == name {
                        f.checked = i as u32 == idx;
                        changed.push(i as u32);
                    }
                }
                for i in changed {
                    self.redraw_field(i);
                }
            }
            FieldKind::Select => {
                let _ = shift;
                self.open_popup(idx);
            }
            FieldKind::Submit => {
                if let Some(form) = form {
                    self.submit(form, Some(idx));
                }
                return;
            }
            FieldKind::Button | FieldKind::Hidden => {}
        }
        self.redraw_field(idx);
    }

    fn open_popup(&mut self, idx: u32) {
        let Some((fx, fy, fw, fh)) = self.field_rect(idx) else {
            return;
        };
        let Some(p) = &self.page else { return };
        let f = &p.doc.fields[idx as usize];
        if f.options.is_empty() {
            return;
        }
        let (font, a, d) = self.fonts.get(&mut self.x, Style::NORMAL);
        let _ = font;
        let row = a + d + 6;
        let rows = f
            .options
            .len()
            .min(((self.view_h() - 8) / row).max(1) as usize)
            .min(14);
        let h = rows as i32 * row + 4;
        let mut y = TB_H + fy + fh - p.scroll;
        if y + h > self.x.height() - ST_H {
            y = (TB_H + fy - p.scroll - h).max(TB_H);
        }
        let sel = f.selected.min(f.options.len() - 1);
        let top = sel.saturating_sub(rows - 1).min(f.options.len() - rows);
        self.popup = Some(Popup {
            field: idx,
            x: fx,
            y,
            w: fw.max(80),
            row,
            top,
            rows,
            hover: sel,
        });
    }

    fn close_popup(&mut self, choose: bool) {
        let Some(pp) = self.popup.take() else { return };
        if choose {
            if let Some(p) = self.page.as_mut() {
                p.doc.fields[pp.field as usize].selected = pp.hover;
            }
        }
        self.drawn_scroll = None; // the menu covered the page: draw it again
        self.refresh_hover();
    }

    // ------------------------------------------------------------- input

    fn handle(&mut self, e: Event) {
        match e {
            Event::Close => self.quit = true,
            Event::Resize { .. } => {
                self.resize_at = Some(now());
                self.popup = None;
            }
            Event::KeyDown { key, mods, .. } => self.key(key, mods),
            Event::ButtonDown { button, x, y, mods } => self.button(button, x, y, mods),
            Event::ButtonUp { button: 1, .. } => {
                if self.drag.take().is_some() {
                    self.refresh_hover();
                }
            }
            Event::Motion { x, y, .. } => self.motion(x, y),
            Event::Paste(s) => {
                let s: String = s.chars().filter(|c| !c.is_control()).collect();
                if self.url_focus {
                    if self.url_all {
                        self.url_text.clear();
                        self.url_cursor = 0;
                        self.url_all = false;
                    }
                    let i = self.url_byte(self.url_cursor);
                    self.url_text.insert_str(i, &s);
                    self.url_cursor += s.chars().count();
                    self.dirty_chrome = true;
                } else if let Some(fi) = self.field {
                    if let Some(p) = self.page.as_mut() {
                        for c in s.chars() {
                            html::push_latin1(&mut p.doc.fields[fi as usize].value, c);
                        }
                    }
                    self.redraw_field(fi);
                }
            }
            _ => {}
        }
    }

    fn url_byte(&self, ci: usize) -> usize {
        self.url_text
            .char_indices()
            .nth(ci)
            .map_or(self.url_text.len(), |(i, _)| i)
    }

    fn key(&mut self, k: u32, mods: u32) {
        let ctrl = mods & MOD_CTRL != 0;
        let alt = mods & MOD_ALT != 0;
        let shift = mods & MOD_SHIFT != 0;
        if ctrl && (k == 'q' as u32 || k == 'Q' as u32) {
            self.quit = true;
            return;
        }
        if let Some(pp) = self.popup.as_mut() {
            let n = self
                .page
                .as_ref()
                .map_or(0, |p| p.doc.fields[pp.field as usize].options.len());
            match k {
                key::UP if pp.hover > 0 => pp.hover -= 1,
                key::DOWN if pp.hover + 1 < n => pp.hover += 1,
                key::RETURN | key::KP_ENTER | 0x20 => {
                    let f = pp.field;
                    self.close_popup(true);
                    self.redraw_field(f);
                    return;
                }
                key::ESCAPE => {
                    self.close_popup(false);
                    return;
                }
                _ => {}
            }
            if pp.hover < pp.top {
                pp.top = pp.hover;
            }
            if pp.hover >= pp.top + pp.rows {
                pp.top = pp.hover + 1 - pp.rows;
            }
            return;
        }
        if (ctrl && (k == 'l' as u32 || k == 'L' as u32)) || k == key::F1 + 5 {
            self.url_focus = true;
            self.url_all = true;
            self.url_cursor = self.url_text.chars().count();
            if let Some(f) = self.field.take() {
                self.redraw_field(f);
            }
            self.dirty_chrome = true;
            return;
        }
        if (ctrl && (k == 'r' as u32 || k == 'R' as u32)) || k == key::F1 + 4 {
            self.reload();
            return;
        }
        if ctrl && (k == 'i' as u32 || k == 'I' as u32) {
            self.toggle_images();
            return;
        }
        if self.url_focus {
            self.url_key(k, ctrl);
            return;
        }
        if let Some(fi) = self.field {
            if self.field_key(fi, k, ctrl, shift) {
                return;
            }
        }
        let vh = self.view_h();
        match k {
            key::DOWN => self.scroll_by(LINE_STEP),
            key::UP => self.scroll_by(-LINE_STEP),
            key::PAGE_DOWN => self.scroll_by(vh - LINE_STEP),
            key::PAGE_UP => self.scroll_by(-(vh - LINE_STEP)),
            0x20 => self.scroll_by(if shift {
                -(vh - LINE_STEP)
            } else {
                vh - LINE_STEP
            }),
            key::HOME => self.set_scroll(0),
            key::END => self.set_scroll(i32::MAX / 2),
            key::LEFT if alt => self.go_history(-1),
            key::RIGHT if alt => self.go_history(1),
            key::BACKSPACE => self.go_history(if shift { 1 } else { -1 }),
            key::ESCAPE => self.stop(),
            key::TAB => self.tab(!shift),
            key::BACKTAB => self.tab(false),
            key::RETURN | key::KP_ENTER => self.activate_focus(),
            _ => {}
        }
    }

    fn url_key(&mut self, k: u32, ctrl: bool) {
        let n = self.url_text.chars().count();
        self.dirty_chrome = true;
        match k {
            key::RETURN | key::KP_ENTER => {
                self.url_focus = false;
                match url::from_address_bar(&self.url_text) {
                    Some(u) => self.navigate(u, None, true),
                    None => {
                        let u = self.hist.get(self.hpos).map(|h| h.url.clone());
                        if let Some(u) = u {
                            self.set_url_text(&u);
                        }
                    }
                }
            }
            key::ESCAPE => {
                self.url_focus = false;
                let u = self.hist.get(self.hpos).map(|h| h.url.clone());
                if let Some(u) = u {
                    self.set_url_text(&u);
                }
            }
            key::LEFT => {
                self.url_cursor = if self.url_all {
                    0
                } else {
                    self.url_cursor.saturating_sub(1)
                };
                self.url_all = false;
            }
            key::RIGHT => {
                self.url_cursor = if self.url_all {
                    n
                } else {
                    (self.url_cursor + 1).min(n)
                };
                self.url_all = false;
            }
            key::HOME => {
                self.url_cursor = 0;
                self.url_all = false;
            }
            key::END => {
                self.url_cursor = n;
                self.url_all = false;
            }
            key::BACKSPACE | key::DELETE => {
                if self.url_all {
                    self.url_text.clear();
                    self.url_cursor = 0;
                    self.url_all = false;
                } else if k == key::BACKSPACE && self.url_cursor > 0 {
                    let i = self.url_byte(self.url_cursor - 1);
                    self.url_text.remove(i);
                    self.url_cursor -= 1;
                } else if k == key::DELETE && self.url_cursor < n {
                    let i = self.url_byte(self.url_cursor);
                    self.url_text.remove(i);
                }
            }
            _ if ctrl && (k == 'a' as u32 || k == 'A' as u32) => self.url_all = true,
            _ if ctrl && (k == 'v' as u32 || k == 'V' as u32) => self.x.request_paste(),
            _ if ctrl && (k == 'c' as u32 || k == 'C' as u32) => self.copy_url(),
            _ if ctrl && (k == 'u' as u32 || k == 'U' as u32) => {
                self.url_text.clear();
                self.url_cursor = 0;
            }
            _ if (0x20..0x100).contains(&k) && k != 0x7f && !ctrl => {
                if self.url_all {
                    self.url_text.clear();
                    self.url_cursor = 0;
                    self.url_all = false;
                }
                let i = self.url_byte(self.url_cursor);
                self.url_text.insert(i, char::from_u32(k).unwrap_or('?'));
                self.url_cursor += 1;
            }
            _ => {}
        }
    }

    /// Keys for a focused text field; false if not used.
    fn field_key(&mut self, fi: u32, k: u32, ctrl: bool, shift: bool) -> bool {
        let Some(p) = self.page.as_mut() else {
            return false;
        };
        let form = p.doc.fields[fi as usize].form;
        match k {
            key::RETURN | key::KP_ENTER => {
                if let Some(form) = form {
                    self.submit(form, None);
                }
            }
            key::ESCAPE => {
                self.field = None;
            }
            key::TAB | key::BACKTAB => {
                // the next field that takes text
                let n = p.doc.fields.len() as i64;
                let step = if k == key::BACKTAB || shift { -1 } else { 1 };
                let mut i = fi as i64;
                self.field = None;
                for _ in 0..n {
                    i = (i + step).rem_euclid(n);
                    let f = &p.doc.fields[i as usize];
                    if matches!(
                        f.kind,
                        FieldKind::Text | FieldKind::Password | FieldKind::TextArea
                    ) {
                        self.field = Some(i as u32);
                        break;
                    }
                }
                if let Some(nf) = self.field {
                    self.redraw_field(nf);
                    self.scroll_into_view_field(nf);
                }
            }
            key::BACKSPACE => {
                p.doc.fields[fi as usize].value.pop();
            }
            _ if ctrl && (k == 'v' as u32 || k == 'V' as u32) => self.x.request_paste(),
            _ if ctrl && (k == 'u' as u32 || k == 'U' as u32) => {
                p.doc.fields[fi as usize].value.clear()
            }
            _ if (0x20..0x100).contains(&k) && k != 0x7f && !ctrl => {
                p.doc.fields[fi as usize]
                    .value
                    .push(char::from_u32(k).unwrap_or('?'));
            }
            _ => return false,
        }
        self.redraw_field(fi);
        true
    }

    fn scroll_into_view_field(&mut self, idx: u32) {
        if let Some((_, y, _, h)) = self.field_rect(idx) {
            self.scroll_into_view(y, y + h);
        }
    }

    fn scroll_into_view(&mut self, top: i32, bottom: i32) {
        let vh = self.view_h();
        let s = self.page.as_ref().map_or(0, |p| p.scroll);
        if top < s {
            self.set_scroll(top - 20);
        } else if bottom > s + vh {
            self.set_scroll(bottom - vh + 20);
        }
    }

    /// Tab: the next link or field after the focused one (or after the top
    /// of the view).
    fn tab(&mut self, forward: bool) {
        let Some(p) = &self.page else { return };
        let focusable = |it: &Item| match it {
            Item::Text { link, .. } | Item::Image { link, .. } => *link != 0,
            Item::Field { idx, .. } => p.doc.fields[*idx as usize].kind != FieldKind::Hidden,
            _ => false,
        };
        let items = &p.lay.items;
        if items.is_empty() {
            return;
        }
        let n = items.len();
        let start = match self.focus_item {
            Some(i) => i,
            None => {
                let first = items.partition_point(|it| it.top < p.scroll);
                if forward {
                    first.wrapping_sub(1)
                } else {
                    first
                }
            }
        };
        let mut i = start;
        let mut found = None;
        for _ in 0..n {
            i = if forward {
                i.wrapping_add(1) % n
            } else {
                (i + n - 1) % n
            };
            let it = &items[i].item;
            if focusable(it) {
                // a link split over several runs: skip its other parts
                if let (Some(s), Item::Text { link, .. }) = (self.focus_item, it) {
                    if let Item::Text { link: l2, .. } = &items[s].item {
                        if l2 == link && (i as i64 - s as i64).abs() <= 3 {
                            continue;
                        }
                    }
                }
                found = Some(i);
                break;
            }
        }
        let Some(f) = found else { return };
        let (top, bottom) = (items[f].top, items[f].bottom);
        let old = self.focus_item.map(|o| (items[o].top, items[o].bottom));
        let link = match items[f].item {
            Item::Text { link, .. } | Item::Image { link, .. } => link,
            _ => 0,
        };
        if let Some((t, b)) = old {
            self.bands.push((t - 2, b + 2));
        }
        self.focus_item = Some(f);
        self.bands.push((top - 2, bottom + 2));
        self.scroll_into_view(top, bottom);
        self.show_link(link);
    }

    fn activate_focus(&mut self) {
        let Some(i) = self.focus_item else { return };
        let Some(p) = &self.page else { return };
        match p.lay.items[i].item {
            Item::Text { link, .. } | Item::Image { link, .. } if link != 0 => self.follow(link),
            Item::Field { idx, .. } => self.click_field(idx, false),
            _ => {}
        }
    }

    fn follow(&mut self, link: u32) {
        let Some(u) = self
            .page
            .as_ref()
            .and_then(|p| p.doc.links.get(link as usize - 1))
            .and_then(|s| Url::parse(s))
        else {
            return;
        };
        self.navigate(u, None, true);
    }

    fn show_link(&mut self, link: u32) {
        if link == self.hover_link {
            return;
        }
        self.hover_link = link;
        if link != 0 {
            if let Some(u) = self
                .page
                .as_ref()
                .and_then(|p| p.doc.links.get(link as usize - 1))
            {
                let s = u.to_string();
                self.set_status(s, false);
            }
        } else if self.loading.is_none() {
            self.set_status("", false);
            self.update_image_status();
        }
    }

    fn img_btn_x(&self) -> i32 {
        (self.x.width() - 4 - BTN).max(URL_X + 40)
    }

    fn url_right(&self) -> i32 {
        self.img_btn_x() - 4
    }

    fn toggle_images(&mut self) {
        self.o.images = !self.o.images;
        self.dirty_chrome = true;
        if self.o.images {
            if let Some(p) = self.page.as_mut() {
                for i in &mut p.doc.images {
                    if matches!(i.state, ImgState::Failed(ref s) if s == "stopped") {
                        i.state = ImgState::Pending;
                    }
                }
            }
            self.set_status("Images on", false);
        } else {
            if let Some((_, idx)) = self.img.take() {
                if let Some(p) = self.page.as_mut() {
                    let st = &mut p.doc.images[idx as usize].state;
                    *st = match *st {
                        ImgState::Reloading { w, h } => ImgState::Evicted { w, h },
                        _ => ImgState::Pending,
                    };
                }
            }
            self.set_status("Images off", false);
        }
    }

    fn copy_url(&mut self) {
        let u = if !self.url_text.is_empty() {
            self.url_text.clone()
        } else if let Some(p) = &self.page {
            p.doc.url.to_string()
        } else {
            String::new()
        };
        if !u.is_empty() {
            self.x.set_clipboard(&u);
            self.set_status("Copied URL", false);
        }
    }

    fn btn_at(&self, x: i32, y: i32) -> Option<Btn> {
        if !(3..TB_H - 3).contains(&y) {
            return None;
        }
        let ix = self.img_btn_x();
        if x >= ix && x < ix + BTN {
            return Some(Btn::Images);
        }
        [Btn::Back, Btn::Forward, Btn::Reload]
            .into_iter()
            .enumerate()
            .find_map(|(i, b)| {
                let bx = 4 + i as i32 * (BTN + 2);
                (x >= bx && x < bx + BTN).then_some(b)
            })
    }

    fn button(&mut self, b: u32, x: i32, y: i32, mods: u32) {
        self.last_mouse = Some((x, y));
        if let Some(pp) = &self.popup {
            let (px, py, pw, ph) = (pp.x, pp.y, pp.w, pp.rows as i32 * pp.row + 4);
            let inside = x >= px && x < px + pw && y >= py && y < py + ph;
            match b {
                1 if inside => {
                    let r = ((y - py - 2) / pp.row).max(0) as usize + pp.top;
                    let f = pp.field;
                    if let Some(p) = self.popup.as_mut() {
                        p.hover = r.min(p.top + p.rows - 1);
                    }
                    self.close_popup(true);
                    self.redraw_field(f);
                }
                4 | 5 if inside => {
                    let n = self
                        .page
                        .as_ref()
                        .map_or(0, |p| p.doc.fields[pp.field as usize].options.len());
                    let pp = self.popup.as_mut().unwrap();
                    if b == 4 {
                        pp.top = pp.top.saturating_sub(2);
                    } else {
                        pp.top = (pp.top + 2).min(n.saturating_sub(pp.rows));
                    }
                }
                _ => self.close_popup(false),
            }
            return;
        }
        match b {
            4 => return self.scroll_by(-LINE_STEP),
            5 => return self.scroll_by(LINE_STEP),
            6 | 7 => return,
            8 => return self.go_history(-1),
            9 => return self.go_history(1),
            1..=3 => {}
            _ => return,
        }
        let url_r = self.url_right();
        if b == 2 || b == 3 {
            // middle-click (or right-click / two-finger tap) on the URL bar copies the current URL
            if y < TB_H && x >= URL_X && x < url_r {
                self.copy_url();
                return;
            }
            // middle-click (or right-click / two-finger tap) on a link copies its URL
            if y >= TB_H && y < self.x.height() - ST_H && x < self.view_w() {
                if let Some(u) = self.page.as_ref().and_then(|p| {
                    let link = p.lay.link_at(x, y - TB_H + p.scroll);
                    (link != 0)
                        .then(|| p.doc.links.get(link as usize - 1))
                        .flatten()
                        .map(ToString::to_string)
                }) {
                    self.x.set_clipboard(&u);
                    self.set_status(format!("Copied {u}"), false);
                }
            }
            return;
        }
        // toolbar
        if y < TB_H {
            if let Some(btn) = self.btn_at(x, y) {
                self.last_url_click = None;
                match btn {
                    Btn::Back => self.go_history(-1),
                    Btn::Forward => self.go_history(1),
                    Btn::Reload => {
                        if self.loading.is_some() || self.img.is_some() {
                            self.stop()
                        } else {
                            self.reload()
                        }
                    }
                    Btn::Images => self.toggle_images(),
                }
            } else if x >= URL_X && x < url_r {
                let t = now();
                let dbl = self.last_url_click.is_some_and(|(pt, px)| {
                    t.duration_since(pt) <= Duration::from_millis(400) && (x - px).abs() <= 6
                });
                if dbl {
                    self.url_focus = true;
                    self.url_all = true;
                    self.last_url_click = None;
                    self.copy_url();
                } else {
                    if !self.url_focus {
                        self.url_focus = true;
                        self.url_all = true;
                    } else {
                        self.url_all = false;
                        self.url_cursor = self.url_index_at(x);
                    }
                    self.last_url_click = Some((t, x));
                }
                if let Some(f) = self.field.take() {
                    self.redraw_field(f);
                }
                self.dirty_chrome = true;
            }
            return;
        }
        self.last_url_click = None;
        if self.url_focus {
            self.url_focus = false;
            self.dirty_chrome = true;
        }
        if y >= self.x.height() - ST_H {
            return;
        }
        // scroll bar
        if x >= self.view_w() {
            let (t, th) = self.thumb();
            let cy = y - TB_H;
            if cy >= t && cy < t + th {
                self.drag = Some(cy - t);
            } else {
                let vh = self.view_h();
                self.scroll_by(if cy < t {
                    -(vh - LINE_STEP)
                } else {
                    vh - LINE_STEP
                });
            }
            return;
        }
        let Some(p) = &self.page else { return };
        let (px, py) = (x, y - TB_H + p.scroll);
        let (field, link) = (p.lay.field_at(px, py), p.lay.link_at(px, py));
        if let Some(f) = field {
            self.click_field(f, mods & MOD_SHIFT != 0);
            return;
        }
        if let Some(f) = self.field.take() {
            self.redraw_field(f);
        }
        if link != 0 {
            self.follow(link);
        }
    }

    fn url_index_at(&mut self, x: i32) -> usize {
        let (f, _, _) = self.fonts.get(&mut self.x, Style::NORMAL);
        let start = self.url_view_start();
        let mut px = URL_X + 8;
        let chars: Vec<char> = self.url_text.chars().collect();
        for (i, c) in chars.iter().enumerate().skip(start) {
            let w = self.x.text_width(f, &c.to_string());
            if x < px + w / 2 {
                return i;
            }
            px += w;
        }
        chars.len()
    }

    fn motion(&mut self, x: i32, y: i32) {
        self.last_mouse = Some((x, y));
        if let Some(off) = self.drag {
            let (_, th) = self.thumb();
            let track = self.view_h() - th;
            let max = self.max_scroll();
            if track > 0 {
                let t = (y - TB_H - off).clamp(0, track);
                self.set_scroll((t as i64 * max as i64 / track as i64) as i32);
            }
            return;
        }
        self.refresh_hover();
    }

    /// Update hover highlights and the X pointer cursor for `last_mouse`.
    fn refresh_hover(&mut self) {
        if self.drag.is_some() {
            return;
        }
        let Some((x, y)) = self.last_mouse else {
            self.x.cursor(if self.loading.is_some() {
                Cursor::Wait
            } else {
                Cursor::Default
            });
            self.show_link(0);
            return;
        };
        if let Some(pp) = self.popup.as_mut() {
            let inside = x >= pp.x
                && x < pp.x + pp.w
                && y >= pp.y + 2
                && y < pp.y + 2 + pp.rows as i32 * pp.row;
            if inside {
                pp.hover = ((y - pp.y - 2) / pp.row) as usize + pp.top;
            }
            self.x.cursor(if inside {
                Cursor::Hand
            } else {
                Cursor::Default
            });
            return;
        }
        let hb = if y < TB_H { self.btn_at(x, y) } else { None };
        if hb != self.hover_btn {
            let prev = self.hover_btn;
            self.hover_btn = hb;
            self.dirty_chrome = true;
            if self.loading.is_none() {
                if hb == Some(Btn::Images) {
                    self.set_status(
                        if self.o.images {
                            "Images on - click to turn off (Ctrl+I)"
                        } else {
                            "Images off - click to load (Ctrl+I)"
                        },
                        false,
                    );
                } else if prev == Some(Btn::Images) {
                    self.set_status("", false);
                    self.update_image_status();
                }
            }
        }
        if y < TB_H {
            self.x.cursor(if hb.is_some() {
                Cursor::Hand
            } else if x >= URL_X && x < self.url_right() {
                Cursor::Text
            } else {
                Cursor::Default
            });
            self.show_link(0);
            return;
        }
        if x >= self.view_w() || y >= self.x.height() - ST_H {
            self.x.cursor(Cursor::Default);
            self.show_link(0);
            return;
        }
        if self.loading.is_some() {
            self.x.cursor(Cursor::Wait);
            self.show_link(0);
            return;
        }
        let Some(p) = &self.page else {
            self.x.cursor(Cursor::Default);
            self.show_link(0);
            return;
        };
        let (px, py) = (x, y - TB_H + p.scroll);
        let link = p.lay.link_at(px, py);
        let field = p
            .lay
            .field_at(px, py)
            .map(|i| p.doc.fields[i as usize].kind);
        self.x.cursor(match field {
            Some(FieldKind::Text | FieldKind::Password | FieldKind::TextArea) => Cursor::Text,
            Some(_) => Cursor::Hand,
            None if link != 0 => Cursor::Hand,
            None => Cursor::Default,
        });
        self.show_link(link);
    }

    // ------------------------------------------------------------ drawing

    fn thumb(&self) -> (i32, i32) {
        let vh = self.view_h();
        let total = self.page.as_ref().map_or(vh, |p| p.lay.height.max(vh));
        let th = ((vh as i64 * vh as i64 / total as i64) as i32).clamp(20.min(vh), vh);
        let max = self.max_scroll();
        let s = self.page.as_ref().map_or(0, |p| p.scroll);
        let t = if max > 0 {
            ((vh - th) as i64 * s as i64 / max as i64) as i32
        } else {
            0
        };
        (t, th)
    }

    fn render(&mut self) {
        if self.resize_at.is_some() {
            return;
        }
        let (vw, vh) = (self.view_w(), self.view_h());
        let mut content = false;
        // the page canvas
        if self.canvas.is_none_or(|(_, w, h)| w != vw || h != vh) {
            if let Some((c, _, _)) = self.canvas.take() {
                self.x.free_canvas(c);
            }
            let c = self.x.canvas(vw, vh);
            self.canvas = Some((c, vw, vh));
            self.drawn_scroll = None;
        }
        let (canvas, _, _) = self.canvas.unwrap();
        let scroll = self.page.as_ref().map_or(0, |p| p.scroll);
        match self.drawn_scroll {
            None => {
                self.x.target(Some(canvas));
                self.draw_band(scroll, scroll + vh);
                self.bands.clear();
                content = true;
            }
            Some(old) if old != scroll => {
                let d = scroll - old;
                self.x.target(Some(canvas));
                if d.abs() >= vh {
                    self.draw_band(scroll, scroll + vh);
                } else if d > 0 {
                    self.x.blit(canvas, 0, d, vw, vh - d, 0, 0);
                    self.draw_band(scroll + vh - d, scroll + vh);
                } else {
                    self.x.blit(canvas, 0, 0, vw, vh + d, 0, -d);
                    self.draw_band(scroll, scroll - d);
                }
                content = true;
            }
            _ => {}
        }
        if !self.bands.is_empty() {
            self.x.target(Some(canvas));
            let bands = std::mem::take(&mut self.bands);
            for (a, b) in bands {
                let (a, b) = (a.max(scroll), b.min(scroll + vh));
                if a < b {
                    self.draw_band(a, b);
                    content = true;
                }
            }
        }
        self.drawn_scroll = Some(scroll);
        self.x.target(None);
        if content || self.popup.is_some() {
            self.x.blit(canvas, 0, 0, vw, vh, 0, TB_H);
            self.draw_scrollbar();
        }
        if self.dirty_chrome {
            self.draw_toolbar();
            self.dirty_chrome = false;
        }
        if self.dirty_status {
            self.draw_status();
            self.dirty_status = false;
        }
        if self.popup.is_some() {
            self.draw_popup();
        }
        self.x.present();
        self.x.fence();
    }

    fn set_font(&mut self, st: Style) -> (Font, i32, i32) {
        let f = self.fonts.get(&mut self.x, st);
        self.x.text_font(f.0);
        f
    }

    /// Draw rows [y0, y1) of the page into the canvas.
    fn draw_band(&mut self, y0: i32, y1: i32) {
        let Some(p) = self.page.take() else {
            self.x.color(self.c.bg);
            self.x.fill_rect(0, y0, self.view_w(), y1 - y0);
            return;
        };
        let s = p.scroll;
        self.x.color(self.c.bg);
        self.x.fill_rect(0, y0 - s, self.view_w(), y1 - y0);
        let idxs: Vec<usize> = p.lay.visible(y0, y1).collect();
        for i in idxs {
            let focused = self.focus_item == Some(i);
            match &p.lay.items[i].item {
                Item::Text {
                    x,
                    y,
                    w,
                    style,
                    link,
                    s: text,
                } => {
                    let (_, a, d) = self.set_font(*style);
                    let col = if *link != 0 {
                        let visited = p
                            .doc
                            .links
                            .get(*link as usize - 1)
                            .is_some_and(|u| self.visited.contains(&**u));
                        if visited {
                            self.c.visited
                        } else {
                            self.c.link
                        }
                    } else {
                        self.c.text
                    };
                    let y = y - s;
                    if focused {
                        self.x.color(self.c.select_bg);
                        self.x.fill_rect(x - 1, y - a, w + 2, a + d);
                    }
                    self.x.color(col);
                    self.x.text(*x, y, text);
                    if *link != 0 || style.underline() {
                        self.x.fill_rect(*x, y + 1, *w, 1);
                    }
                    if style.strike() {
                        self.x.fill_rect(*x, y - a / 3, *w, 1);
                    }
                }
                Item::Image {
                    x, y, w, h, idx, ..
                } => {
                    let y = y - s;
                    let img = &p.doc.images[*idx as usize];
                    match &img.state {
                        ImgState::Ready {
                            canvas,
                            w: iw,
                            h: ih,
                        } => {
                            self.x.blit(*canvas, 0, 0, *iw.min(w), *ih.min(h), *x, y);
                        }
                        _ => {
                            self.x.color(self.c.placeholder);
                            self.x.fill_rect(*x, y, *w, *h);
                            self.x.color(self.c.rule);
                            self.x.rect(*x, y, *w - 1, *h - 1);
                            let label = img.label();
                            if !label.is_empty() && *h >= 12 {
                                let (f, a, _) = self.set_font(Style::NORMAL);
                                let mut t = label;
                                while !t.is_empty() && self.x.text_width(f, &t) > w - 8 {
                                    t.pop();
                                }
                                self.x.color(self.c.faint);
                                self.x.text(x + 4, y + 3 + a, &t);
                            }
                        }
                    }
                    if focused {
                        self.x.color(self.c.focus);
                        self.x.rect(x - 1, y - 1, w + 1, h + 1);
                    }
                }
                Item::Field { x, y, w, h, idx } => {
                    let f = &p.doc.fields[*idx as usize];
                    self.draw_field(f, *x, y - s, *w, *h, self.field == Some(*idx) || focused);
                }
                Item::Marker { x, y, marker } => {
                    let y = y - s;
                    self.x.color(self.c.text);
                    match marker {
                        Marker::Bullet(d) => {
                            let (cx, cy) = (*x, y - 7);
                            match d {
                                0 => {
                                    if !self.x.aa_fill_ellipse(cx as f32, cy as f32, 5.0, 5.0, 255)
                                    {
                                        self.x.fill_ellipse(cx, cy, 5, 5);
                                    }
                                }
                                1 => {
                                    if !self.x.aa_ellipse(cx as f32, cy as f32, 5.0, 5.0, 1.0, 255)
                                    {
                                        self.x.ellipse(cx, cy, 4, 4);
                                    }
                                }
                                _ => self.x.fill_rect(cx, cy, 5, 5),
                            }
                        }
                        Marker::Number(n) => {
                            self.set_font(Style::NORMAL);
                            self.x.text(*x, y, &format!("{n}."));
                        }
                        _ => {}
                    }
                }
                Item::Rule { x, y, w } => {
                    self.x.color(self.c.rule);
                    self.x.fill_rect(*x, y - s, *w, 1);
                }
                Item::Bar { x, y, h } => {
                    self.x.color(self.c.rule);
                    self.x.fill_rect(*x, y - s, 3, *h);
                }
            }
        }
        self.page = Some(p);
    }

    fn draw_field(&mut self, f: &Field, x: i32, y: i32, w: i32, h: i32, focused: bool) {
        let c = &self.c;
        let (edge, bg, text, faint, focus, button) =
            (c.field_edge, c.bg, c.text, c.faint, c.focus, c.button);
        match f.kind {
            FieldKind::Checkbox => {
                self.x.color(bg);
                self.x.fill_rect(x, y, 13, 13);
                self.x.color(if focused { focus } else { edge });
                self.x.rect(x, y, 12, 12);
                if f.checked {
                    self.x.color(text);
                    let pts = [
                        [x as f32 + 3.0, y as f32 + 6.5],
                        [x as f32 + 5.5, y as f32 + 9.5],
                        [x as f32 + 10.0, y as f32 + 3.0],
                    ];
                    if !self.x.aa_polyline(&pts, 2.0, 255) {
                        self.x.line_width(2);
                        self.x.polyline(&[
                            [x as i16 + 3, y as i16 + 6],
                            [x as i16 + 5, y as i16 + 9],
                            [x as i16 + 10, y as i16 + 3],
                        ]);
                        self.x.line_width(0);
                    }
                }
            }
            FieldKind::Radio => {
                self.x.color(bg);
                if !self.x.aa_fill_ellipse(x as f32, y as f32, 13.0, 13.0, 255) {
                    self.x.fill_ellipse(x, y, 13, 13);
                }
                self.x.color(if focused { focus } else { edge });
                if !self.x.aa_ellipse(x as f32, y as f32, 13.0, 13.0, 1.0, 255) {
                    self.x.ellipse(x, y, 12, 12);
                }
                if f.checked {
                    self.x.color(text);
                    if !self
                        .x
                        .aa_fill_ellipse(x as f32 + 3.5, y as f32 + 3.5, 6.0, 6.0, 255)
                    {
                        self.x.fill_ellipse(x + 3, y + 3, 7, 7);
                    }
                }
            }
            FieldKind::Submit | FieldKind::Button => {
                let label = if f.label.is_empty() {
                    "Submit"
                } else {
                    f.label.as_str()
                };
                self.rounded(x, y, w, h, 4.0, if focused { focus } else { edge }, button);
                let (fnt, a, d) = self.set_font(Style::NORMAL);
                let tw = self.x.text_width(fnt, label);
                self.x.color(text);
                self.x.text(x + (w - tw) / 2, y + (h + a - d) / 2, label);
            }
            FieldKind::Select => {
                self.rounded(x, y, w, h, 4.0, if focused { focus } else { edge }, button);
                let label = f
                    .options
                    .get(f.selected)
                    .map(|o| o.0.clone())
                    .unwrap_or_default();
                let (fnt, a, d) = self.set_font(Style::NORMAL);
                let mut t = label;
                while !t.is_empty() && self.x.text_width(fnt, &t) > w - 26 {
                    t.pop();
                }
                self.x.color(text);
                self.x.text(x + 6, y + (h + a - d) / 2, &t);
                let (ax, ay) = (x + w - 14, y + h / 2 - 2);
                let tri = [
                    [ax as f32, ay as f32],
                    [ax as f32 + 8.0, ay as f32],
                    [ax as f32 + 4.0, ay as f32 + 5.0],
                ];
                if !self.x.aa_polygon(&tri, 255) {
                    self.x.fill_poly(&[
                        [ax as i16, ay as i16],
                        [ax as i16 + 8, ay as i16],
                        [ax as i16 + 4, ay as i16 + 5],
                    ]);
                }
            }
            _ => {
                self.x.color(bg);
                self.x.fill_rect(x, y, w, h);
                self.x.color(if focused { focus } else { edge });
                self.x.rect(x, y, w - 1, h - 1);
                if focused {
                    self.x.rect(x + 1, y + 1, w - 3, h - 3);
                }
                let (fnt, a, d) = self.set_font(Style::NORMAL);
                let (shown, col) = if f.value.is_empty() && !focused {
                    (f.label.clone(), faint)
                } else if f.kind == FieldKind::Password {
                    ("*".repeat(f.value.chars().count()), text)
                } else {
                    (f.value.replace('\n', " "), text)
                };
                // the end of the text, where typing goes, stays in view
                let mut start = 0;
                let chars: Vec<char> = shown.chars().collect();
                let room = w - 10;
                while start < chars.len()
                    && self
                        .x
                        .text_width(fnt, &chars[start..].iter().collect::<String>())
                        > room
                {
                    start += 1;
                }
                let vis: String = chars[start..].iter().collect();
                let ty = y + (h + a - d) / 2;
                self.x.color(col);
                self.x.text(x + 5, ty, &vis);
                if focused {
                    let cx = x + 5 + self.x.text_width(fnt, &vis);
                    self.x.color(text);
                    self.x.fill_rect(cx + 1, ty - a, 1, a + d);
                }
            }
        }
    }

    /// A rounded rectangle with an edge, smooth with RENDER.
    #[allow(clippy::too_many_arguments)]
    fn rounded(&mut self, x: i32, y: i32, w: i32, h: i32, r: f32, edge: u32, fill: u32) {
        let (fx, fy, fw, fh) = (x as f32, y as f32, w as f32, h as f32);
        self.x.color(edge);
        if self
            .x
            .aa_polygon(&x11::rounded_points(fx, fy, fw, fh, r), 255)
        {
            self.x.color(fill);
            self.x.aa_polygon(
                &x11::rounded_points(fx + 1.0, fy + 1.0, fw - 2.0, fh - 2.0, r - 1.0),
                255,
            );
        } else {
            self.x.color(fill);
            self.x.fill_rect(x, y, w, h);
            self.x.color(edge);
            self.x.rect(x, y, w - 1, h - 1);
        }
    }

    fn draw_scrollbar(&mut self) {
        let (x, vh) = (self.view_w(), self.view_h());
        self.x.color(self.c.track);
        self.x.fill_rect(x, TB_H, SB_W, vh);
        self.x.color(self.c.chrome_edge);
        self.x.fill_rect(x, TB_H, 1, vh);
        if self.max_scroll() > 0 {
            let (t, th) = self.thumb();
            let (fx, fy) = ((x + 3) as f32, (TB_H + t + 2) as f32);
            self.x.color(self.c.thumb);
            if !self.x.aa_polygon(
                &x11::rounded_points(fx, fy, 6.0, (th - 4).max(4) as f32, 3.0),
                255,
            ) {
                self.x.fill_rect(x + 3, TB_H + t + 2, 6, th - 4);
            }
        }
    }

    fn url_view_start(&mut self) -> usize {
        // keep the cursor in view: drop characters from the left until it fits
        let (f, _, _) = self.fonts.get(&mut self.x, Style::NORMAL);
        let room = (self.url_right() - URL_X - 16).max(16);
        let chars: Vec<char> = self.url_text.chars().collect();
        let upto = if self.url_focus {
            self.url_cursor.min(chars.len())
        } else {
            0
        };
        if !self.url_focus {
            return 0;
        }
        let mut start = 0;
        while start < upto
            && self
                .x
                .text_width(f, &chars[start..upto].iter().collect::<String>())
                > room
        {
            start += 1;
        }
        start
    }

    fn draw_toolbar(&mut self) {
        let w = self.x.width();
        self.x.color(self.c.chrome);
        self.x.fill_rect(0, 0, w, TB_H);
        self.x.color(self.c.chrome_edge);
        self.x.fill_rect(0, TB_H - 1, w, 1);
        let loading = self.loading.is_some() || self.img.is_some();
        let can = [self.hpos > 0, self.hpos + 1 < self.hist.len(), true];
        for (i, b) in [Btn::Back, Btn::Forward, Btn::Reload]
            .into_iter()
            .enumerate()
        {
            let bx = 4 + i as i32 * (BTN + 2);
            let by = (TB_H - BTN) / 2;
            if self.hover_btn == Some(b) && can[i] {
                let (h, c) = (self.c.hover, self.c.chrome);
                let _ = c;
                self.x.color(h);
                if !self.x.aa_polygon(
                    &x11::rounded_points(bx as f32, by as f32, BTN as f32, BTN as f32, 5.0),
                    255,
                ) {
                    self.x.fill_rect(bx, by, BTN, BTN);
                }
            }
            self.x
                .color(if can[i] { self.c.icon } else { self.c.icon_off });
            let (cx, cy) = (bx as f32 + BTN as f32 / 2.0, by as f32 + BTN as f32 / 2.0);
            match b {
                Btn::Back | Btn::Forward => {
                    let s = if b == Btn::Back { 1.0 } else { -1.0 };
                    let head = [
                        [cx - 6.0 * s, cy],
                        [cx + 0.0 * s, cy - 6.0],
                        [cx + 0.0 * s, cy + 6.0],
                    ];
                    let shaft = [[cx - 1.0 * s, cy], [cx + 7.0 * s, cy]];
                    if self.x.aa_polygon(&head, 255) {
                        self.x.aa_polyline(&shaft, 2.6, 255);
                    } else {
                        let h: Vec<[i16; 2]> =
                            head.iter().map(|p| [p[0] as i16, p[1] as i16]).collect();
                        self.x.fill_poly(&h);
                        self.x.fill_rect(
                            (cx - 1.0 * s).min(cx + 7.0 * s) as i32,
                            cy as i32 - 1,
                            8,
                            3,
                        );
                    }
                }
                Btn::Reload if loading => {
                    let d = 5.0;
                    let a = [[cx - d, cy - d], [cx + d, cy + d]];
                    let b2 = [[cx - d, cy + d], [cx + d, cy - d]];
                    if !(self.x.aa_polyline(&a, 2.4, 255) && self.x.aa_polyline(&b2, 2.4, 255)) {
                        self.x.line_width(2);
                        self.x.line(
                            (cx - d) as i32,
                            (cy - d) as i32,
                            (cx + d) as i32,
                            (cy + d) as i32,
                        );
                        self.x.line(
                            (cx - d) as i32,
                            (cy + d) as i32,
                            (cx + d) as i32,
                            (cy - d) as i32,
                        );
                        self.x.line_width(0);
                    }
                }
                Btn::Reload => {
                    let r = 6.0f32;
                    let arc: Vec<[f32; 2]> = (0..=16)
                        .map(|i| {
                            let t = (-60.0 + i as f32 * 270.0 / 16.0).to_radians();
                            [cx + r * t.cos(), cy + r * t.sin()]
                        })
                        .collect();
                    let t = (-60.0f32).to_radians();
                    let (ex, ey) = (cx + r * t.cos(), cy + r * t.sin());
                    let head = [
                        [ex + 4.0, ey - 4.5],
                        [ex + 4.0, ey + 3.5],
                        [ex - 3.5, ey + 0.5],
                    ];
                    if self.x.aa_polyline(&arc, 2.2, 255) {
                        self.x.aa_polygon(&head, 255);
                    } else {
                        let pts: Vec<[i16; 2]> =
                            arc.iter().map(|p| [p[0] as i16, p[1] as i16]).collect();
                        self.x.line_width(2);
                        self.x.polyline(&pts);
                        self.x.line_width(0);
                        let h: Vec<[i16; 2]> =
                            head.iter().map(|p| [p[0] as i16, p[1] as i16]).collect();
                        self.x.fill_poly(&h);
                    }
                }
                Btn::Images => {}
            }
        }
        // the address
        let (fx, fy, fw, fh) = (URL_X, 4, (self.url_right() - URL_X).max(20), TB_H - 8);
        let edge = if self.url_focus {
            self.c.focus
        } else {
            self.c.chrome_edge
        };
        self.rounded(fx, fy, fw, fh, 5.0, edge, self.c.bg);
        let (f, a, d) = self.set_font(Style::NORMAL);
        let start = self.url_view_start();
        let chars: Vec<char> = self.url_text.chars().collect();
        let room = fw - 16;
        let mut vis: String = chars[start..].iter().collect();
        while !vis.is_empty() && self.x.text_width(f, &vis) > room {
            vis.pop();
        }
        let ty = fy + (fh + a - d) / 2;
        if vis.is_empty() && !self.url_focus {
            self.x.color(self.c.faint);
            self.x.text(fx + 8, ty, "Address or search");
        } else {
            if self.url_focus && self.url_all && !vis.is_empty() {
                self.x.color(self.c.select_bg);
                let tw = self.x.text_width(f, &vis);
                self.x.fill_rect(fx + 7, ty - a, tw + 2, a + d);
            }
            self.x.color(self.c.text);
            self.x.text(fx + 8, ty, &vis);
            if self.url_focus && !self.url_all {
                let before: String = chars[start..self.url_cursor.min(chars.len())]
                    .iter()
                    .collect();
                let cx = fx + 8 + self.x.text_width(f, &before);
                self.x.fill_rect(cx, ty - a, 1, a + d);
            }
        }
        // images toggle icon button (landscape picture; slashed when off)
        let (ix, iy) = (self.img_btn_x(), (TB_H - BTN) / 2);
        let hovered = self.hover_btn == Some(Btn::Images);
        let bg = if self.o.images {
            self.c.select_bg
        } else if hovered {
            self.c.hover
        } else {
            self.c.chrome
        };
        if self.o.images || hovered {
            self.x.color(bg);
            if !self.x.aa_polygon(
                &x11::rounded_points(ix as f32, iy as f32, BTN as f32, BTN as f32, 5.0),
                255,
            ) {
                self.x.fill_rect(ix, iy, BTN, BTN);
            }
        }
        let fg = if self.o.images {
            self.c.focus
        } else {
            self.c.faint
        };
        let (fx, fy, fw, fh) = ((ix + 5) as f32, (iy + 6) as f32, 16.0f32, 14.0f32);
        self.x.color(fg);
        let aa = self
            .x
            .aa_polygon(&x11::rounded_points(fx, fy, fw, fh, 2.5), 255);
        if aa {
            self.x.color(bg);
            self.x.aa_polygon(
                &x11::rounded_points(fx + 1.5, fy + 1.5, fw - 3.0, fh - 3.0, 1.2),
                255,
            );
        } else {
            self.x.rect(ix + 5, iy + 6, 15, 13);
        }
        let sun: [[f32; 2]; 8] = std::array::from_fn(|i| {
            let t = i as f32 * std::f32::consts::TAU / 8.0;
            [fx + 5.0 + 1.6 * t.cos(), fy + 4.8 + 1.6 * t.sin()]
        });
        let mtn = [
            [fx + 1.5, fy + fh - 1.5],
            [fx + 5.6, fy + 8.0],
            [fx + 7.8, fy + 10.2],
            [fx + 11.4, fy + 5.4],
            [fx + fw - 1.5, fy + fh - 1.5],
        ];
        self.x.color(fg);
        if aa {
            self.x.aa_polygon(&sun, 255);
            self.x.aa_polygon(&mtn, 255);
        } else {
            self.x.fill_rect(ix + 9, iy + 10, 3, 3);
            let pts: Vec<[i16; 2]> = mtn.iter().map(|p| [p[0] as i16, p[1] as i16]).collect();
            self.x.fill_poly(&pts);
        }
        if !self.o.images {
            let slash = [[fx - 0.5, fy - 0.5], [fx + fw + 0.5, fy + fh + 0.5]];
            if aa {
                self.x.color(bg);
                self.x.aa_polyline(&slash, 3.6, 255);
                self.x.color(self.c.icon);
                self.x.aa_polyline(&slash, 1.8, 255);
            } else {
                self.x.color(bg);
                self.x.line_width(3);
                self.x.line(ix + 4, iy + 5, ix + 21, iy + 20);
                self.x.color(self.c.icon);
                self.x.line_width(2);
                self.x.line(ix + 4, iy + 5, ix + 21, iy + 20);
                self.x.line_width(0);
            }
        }
    }

    fn draw_status(&mut self) {
        let (w, h) = (self.x.width(), self.x.height());
        let y = h - ST_H;
        self.x.color(self.c.chrome);
        self.x.fill_rect(0, y, w, ST_H);
        self.x.color(self.c.chrome_edge);
        self.x.fill_rect(0, y, w, 1);
        let (f, a, d) = self.set_font(Style::NORMAL.with_size(SIZE_SMALL));
        let mut s = self.status.clone();
        if s.is_empty() {
            if let Some(p) = &self.page {
                s = p
                    .doc
                    .title
                    .chars()
                    .take(200)
                    .fold(String::new(), |mut t, c| {
                        html::push_latin1(&mut t, c);
                        t
                    });
            }
        }
        while !s.is_empty() && self.x.text_width(f, &s) > w - 12 {
            s.pop();
        }
        self.x.color(if self.status_err {
            self.c.error
        } else {
            self.c.faint
        });
        self.x.text(6, y + 1 + (ST_H - 1 + a - d) / 2, &s);
    }

    fn draw_popup(&mut self) {
        let Some(pp) = &self.popup else { return };
        let Some(p) = &self.page else { return };
        let f = &p.doc.fields[pp.field as usize];
        let opts: Vec<String> = f.options[pp.top..(pp.top + pp.rows).min(f.options.len())]
            .iter()
            .map(|o| o.0.clone())
            .collect();
        let (x, y, w, row, hover, top, sel) =
            (pp.x, pp.y, pp.w, pp.row, pp.hover, pp.top, f.selected);
        let h = pp.rows as i32 * row + 4;
        self.x.color(self.c.chrome_edge);
        self.x.blend_rect(x + 2, y + 2, w, h, 90);
        self.x.color(self.c.bg);
        self.x.fill_rect(x, y, w, h);
        self.x.color(self.c.field_edge);
        self.x.rect(x, y, w - 1, h - 1);
        let (fnt, a, d) = self.set_font(Style::NORMAL);
        for (i, label) in opts.iter().enumerate() {
            let ry = y + 2 + i as i32 * row;
            if i + top == hover {
                self.x.color(self.c.select_bg);
                self.x.fill_rect(x + 1, ry, w - 2, row);
            }
            let mut t = label.clone();
            while !t.is_empty() && self.x.text_width(fnt, &t) > w - 24 {
                t.pop();
            }
            self.x.color(self.c.text);
            self.x.text(x + 16, ry + (row + a - d) / 2, &t);
            if i + top == sel {
                self.x.fill_rect(x + 6, ry + row / 2 - 2, 4, 4);
            }
        }
    }

    // --------------------------------------------------------------- loop

    pub fn run(&mut self) {
        let mut last_scroll = None;
        let mut last_popup_hover = None;
        while !self.quit {
            while let Some(e) = self.x.event() {
                self.handle(e);
                if self.quit {
                    return;
                }
            }
            self.poll_loads();
            if let Some(t) = self.resize_at {
                if t.elapsed() > Duration::from_millis(80) {
                    self.resize_at = None;
                    if self
                        .page
                        .as_ref()
                        .is_some_and(|p| p.lay.width != self.view_w())
                    {
                        self.relayout();
                    }
                    self.drawn_scroll = None;
                    self.dirty_chrome = true;
                    self.dirty_status = true;
                }
            }
            if let Some((t, u)) = &self.refresh_at {
                if now() >= *t {
                    let u = u.clone();
                    self.refresh_at = None;
                    // a redirect page: replace it in the history
                    self.navigate(u.clone(), None, false);
                    if let Some(h) = self.hist.get_mut(self.hpos) {
                        h.url = u;
                    }
                }
            }
            let scroll = self.page.as_ref().map(|p| p.scroll);
            let popup_hover = self.popup.as_ref().map(|p| (p.hover, p.top));
            let changed = scroll != last_scroll
                || self.drawn_scroll.is_none()
                || !self.bands.is_empty()
                || self.dirty_chrome
                || self.dirty_status
                || popup_hover != last_popup_hover;
            if changed && self.resize_at.is_none() {
                self.render();
                last_scroll = scroll;
                last_popup_hover = popup_hover;
            }
            let mut fds = Vec::new();
            let mut busy = false;
            if let Some(l) = &self.loading {
                fds.extend(l.fetch.fd());
                busy |= l.fetch.wants_write();
            }
            if let Some((f, _)) = &self.img {
                fds.extend(f.fd());
                busy |= f.wants_write();
            }
            let timeout = if busy {
                5
            } else if self.resize_at.is_some() {
                40
            } else if !fds.is_empty() || self.refresh_at.is_some() {
                250
            } else {
                -1
            };
            self.x.wait_with(&fds, timeout);
        }
    }
}

// ------------------------------------------------------------------ -dump

/// Fetch a page, follow redirects, and print it as text: a way to try the
/// network, the parser and the layout with no X server. With `images`,
/// load each image as the window would and print what it came to.
/// println! for -dump: a closed pipe (`| head`) ends the program quietly
/// instead of panicking.
macro_rules! out {
    ($($a:tt)*) => {{
        use std::io::Write;
        if writeln!(std::io::stdout(), $($a)*).is_err() {
            std::process::exit(0)
        }
    }};
}

/// -get: save what `addr` gives (following redirects) in the file at
/// `path`, written as it arrives, so it may be bigger than memory. 0; 1
/// having said why (and removed the file); 2 for a bad URL.
pub fn download(o: &Opts, addr: &str, path: &str) -> i32 {
    let Some(mut u) = Url::parse(addr) else {
        eprintln!("xweb: bad URL {addr}");
        return 2;
    };
    let mut net = Net::new(&o.user_agent);
    let fail = |e: String| {
        eprintln!("xweb: {e}");
        let _ = std::fs::remove_file(path);
        1
    };
    for _ in 0..10 {
        let file = match std::fs::File::create(path) {
            Ok(f) => f,
            Err(e) => return fail(format!("{path}: {e}")),
        };
        let mut f = match net.start(Request {
            url: u.clone(),
            post: None,
            max_bytes: 64 * 1024, // what isn't the file: a redirect's page
            truncate: true,
            accept: "*/*",
            referer: None,
            save: Some(file),
        }) {
            Ok(f) => f,
            Err(e) => return fail(format!("{u}: {e}")),
        };
        let r = loop {
            match net.step(&mut f) {
                Poll::Done(r) => break r,
                Poll::Failed(e) => return fail(format!("{u}: {e}")),
                Poll::Pending => {
                    if let Some(fd) = f.fd() {
                        x11::poll_fds(&[fd], if f.wants_write() { 5 } else { 250 });
                    }
                }
            }
        };
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) {
            match r.header("location").and_then(|l| r.url.join(l)) {
                Some(to) => {
                    u = to;
                    continue;
                }
                None => return fail(format!("{u}: a redirect to nowhere")),
            }
        }
        if !(200..300).contains(&r.status) {
            return fail(format!("{u}: HTTP {}", r.status));
        }
        // truncate lets a redirect's or an error's page be cut short;
        // the file must be whole
        if r.truncated {
            return fail(format!("{u}: the connection was cut"));
        }
        return 0;
    }
    fail(format!("{u}: too many redirects"))
}

pub fn dump(o: &Opts, addr: &str, images: bool) -> i32 {
    let Some(mut u) = url::from_address_bar(addr) else {
        eprintln!("xweb: bad address {addr}");
        return 2;
    };
    let mut net = Net::new(&o.user_agent);
    let t0 = now();
    let mut resp = None;
    for _ in 0..10 {
        let r = match fetch_blocking(&mut net, &u, o.page_bytes, true, ACCEPT_HTML) {
            Ok(r) => r,
            Err(e) => {
                eprintln!("xweb: {u}: {e}");
                return 1;
            }
        };
        if matches!(r.status, 301 | 302 | 303 | 307 | 308) {
            if let Some(to) = r.header("location").and_then(|l| r.url.join(l)) {
                eprintln!("-> {to}");
                u = to;
                continue;
            }
        }
        resp = Some(r);
        break;
    }
    let Some(r) = resp else {
        eprintln!("xweb: too many redirects");
        return 1;
    };
    let fetched = t0.elapsed();
    let t1 = now();
    let (status, n, cut, final_url) = (r.status, r.body.len(), r.truncated, r.url.clone());
    let ct = r.header("content-type").map(str::to_string);
    let text = html::decode(r.body, ct.as_deref());
    let doc = html::parse(&text, &final_url);
    drop(text);
    let doc_heap = crate::heap().0;
    let lim = layout::Limits {
        img_w: o.img_w,
        img_h: o.img_h,
    };
    let lay = layout::layout(&doc, 640 - SB_W, &mut FixedMeasure, &lim);
    let parsed = t1.elapsed();
    out!(
        "# {} ({}): HTTP {}, {} bytes{}",
        doc.title,
        final_url,
        status,
        n,
        if cut { ", cut" } else { "" }
    );
    out!(
        "# fetched in {} ms, parsed and laid out in {} ms: {} blocks, {} links, {} images, {} fields, {} px high",
        fetched.as_millis(),
        parsed.as_millis(),
        doc.blocks.len(),
        doc.links.len(),
        doc.images.len(),
        doc.fields.len(),
        lay.height
    );
    // one output line per laid-out line; a space where the layout left a gap
    let mut line = String::new();
    let mut line_y = i32::MIN;
    let mut line_end = 0;
    for p in &lay.items {
        let (x, y, w, s) = match &p.item {
            Item::Text { x, y, w, s, .. } => (*x, *y, *w, s.clone()),
            Item::Image {
                x, y, w, h, idx, ..
            } => (
                *x,
                *y + *h,
                *w,
                format!("[img {}]", doc.images[*idx as usize].alt),
            ),
            Item::Field { x, y, w, h, idx } => {
                let f = &doc.fields[*idx as usize];
                (*x, *y + *h - 4, *w, format!("[{:?} {}]", f.kind, f.name))
            }
            Item::Rule { x, y, w } => (*x, *y, *w, "----".to_string()),
            _ => continue,
        };
        if y != line_y {
            if !line.is_empty() {
                out!("{line}");
            }
            line.clear();
            line_y = y;
        } else if x > line_end + 1 {
            line.push(' ');
        }
        line.push_str(&s);
        line_end = x + w;
    }
    if !line.is_empty() {
        out!("{line}");
    }
    let (now_b, peak) = crate::heap();
    out!(
        "# heap: {} KB in use ({} KB the document, {} KB its layout), {} KB at most",
        now_b / 1024,
        doc_heap / 1024,
        (now_b - doc_heap) / 1024,
        peak / 1024
    );
    if images {
        let ilim = image::Limits {
            max_w: o.img_w.min(640 - SB_W - 2 * layout::MARGIN),
            max_h: o.img_h,
            budget: o.img_budget,
            pal: None,
        };
        for (i, img) in doc.images.iter().enumerate() {
            let Some(iu) = &img.url else { continue };
            let t = now();
            let data = if iu.scheme == "data" {
                net::data_url(iu)
                    .map(|(_, b)| b)
                    .ok_or_else(|| "bad data: URL".to_string())
            } else {
                fetch_blocking(&mut net, iu, o.img_bytes, false, ACCEPT_IMG).and_then(|r| {
                    if r.status == 200 {
                        Ok(r.body)
                    } else {
                        Err(format!("HTTP {}", r.status))
                    }
                })
            };
            let want = img.attr_w.zip(img.attr_h);
            let res = data.and_then(|d| {
                let n = d.len();
                image::decode(d, want, &ilim, [255, 255, 255]).map(|im| (n, im))
            });
            match res {
                Ok((n, im)) => out!(
                    "img {i}: {} KB -> {}x{} RGB565 ({} KB) in {} ms",
                    n.div_ceil(1024),
                    im.w,
                    im.h,
                    im.px.len().div_ceil(1024),
                    t.elapsed().as_millis()
                ),
                Err(e) => out!("img {i}: {iu}: {e}"),
            }
        }
        let (now_b, peak) = crate::heap();
        out!(
            "# heap after images: {} KB in use, {} KB at most",
            now_b / 1024,
            peak / 1024
        );
    }
    0
}

fn fetch_blocking(
    net: &mut Net,
    u: &Url,
    max: usize,
    truncate: bool,
    accept: &'static str,
) -> Result<Response, String> {
    if u.scheme == "data" {
        let (mime, body) = net::data_url(u).ok_or("bad data: URL")?;
        return Ok(Response {
            url: u.clone(),
            status: 200,
            headers: vec![("Content-Type".into(), mime)],
            body,
            truncated: false,
        });
    }
    let mut f = net.start(Request {
        url: u.clone(),
        post: None,
        max_bytes: max,
        truncate,
        accept,
        referer: None,
        save: None,
    })?;
    loop {
        match net.step(&mut f) {
            Poll::Done(r) => return Ok(r),
            Poll::Failed(e) => return Err(e),
            Poll::Pending => {
                if let Some(fd) = f.fd() {
                    x11::poll_fds(&[fd], if f.wants_write() { 5 } else { 250 });
                }
            }
        }
    }
}

/// How far an image at y (h high) is from the view [top, bottom): 0 in
/// it; above it counts double (reading goes down).
fn view_distance(y: i32, h: i32, top: i32, bottom: i32) -> i64 {
    if y + h >= top && y < bottom {
        0
    } else if y >= bottom {
        (y - bottom) as i64
    } else {
        (top - y) as i64 * 2
    }
}
