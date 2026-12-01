//! skin.rs - every colour the program uses, in one place.
//!
//! The attribute names and values follow mc's "default" skin
//! (/usr/share/mc/skins/default.ini), so the result looks like stock mc.
//! To re-theme, edit this file only.

// The 16 classic PC colours that mc's skins are written in, plus the
// terminal's own default colour (used for the hint and command lines).
pub const C_BLACK: i32 = 0;
pub const C_RED: i32 = 1;
pub const C_GREEN: i32 = 2;
pub const C_BROWN: i32 = 3;
pub const C_BLUE: i32 = 4;
#[allow(dead_code)]
pub const C_MAGENTA: i32 = 5;
pub const C_CYAN: i32 = 6;
pub const C_LIGHTGRAY: i32 = 7;
pub const C_GRAY: i32 = 8;
pub const C_BRIGHTRED: i32 = 9;
pub const C_BRIGHTGREEN: i32 = 10;
pub const C_YELLOW: i32 = 11;
#[allow(dead_code)]
pub const C_BRIGHTBLUE: i32 = 12;
pub const C_BRIGHTMAGENTA: i32 = 13;
pub const C_BRIGHTCYAN: i32 = 14;
pub const C_WHITE: i32 = 15;
pub const C_DEFAULT: i32 = 16;

/// An attribute is a foreground/background colour pair packed in an int.
pub fn attr(fg: i32, bg: i32) -> i32 {
    fg | (bg << 5)
}

/// The xterm-256 colour index used for each of the 16 logical colours.
/// The values approximate the VGA text palette mc was designed on. In
/// particular "blue" is the deep #0000af of a PC console rather than the
/// lighter blue most terminal themes use for ANSI colour 4.
/// Run with MC_16COLORS=1 to use the terminal's own 16 colours instead.
pub const PALETTE: [u8; 16] = [
    16,  // black          #000000
    124, // red            #af0000
    34,  // green          #00af00
    130, // brown          #af5f00
    19,  // blue           #0000af  (panel background)
    127, // magenta        #af00af
    37,  // cyan           #00afaf
    248, // lightgray      #a8a8a8
    240, // gray           #585858
    203, // brightred      #ff5f5f
    83,  // brightgreen    #5fff5f
    227, // yellow         #ffff5f
    63,  // brightblue     #5f5fff
    207, // brightmagenta  #ff5fff
    87,  // brightcyan     #5fffff
    231, // white          #ffffff
];

// Panels
pub const A_PANEL: i32 = C_LIGHTGRAY | (C_BLUE << 5); // frame, plain files
pub const A_HEADER: i32 = C_YELLOW | (C_BLUE << 5); // column titles
pub const A_CURSOR: i32 = C_BLACK | (C_CYAN << 5); // selection bar
pub const A_MARKED: i32 = C_YELLOW | (C_BLUE << 5); // tagged files
pub const A_MARKED_CUR: i32 = C_YELLOW | (C_CYAN << 5); // tagged + under bar
pub const A_TITLE_ACTIVE: i32 = C_BLACK | (C_LIGHTGRAY << 5); // path of active panel

// Foreground colours for file types (mc's filehighlight.ini); the
// background is always the panel blue.
pub const FG_DIR: i32 = C_WHITE;
pub const FG_EXEC: i32 = C_BRIGHTGREEN;
pub const FG_LINK: i32 = C_LIGHTGRAY;
pub const FG_STALE: i32 = C_BRIGHTRED;
pub const FG_DEVICE: i32 = C_BRIGHTMAGENTA;
pub const FG_SPECIAL: i32 = C_BLACK;
pub const FG_CORE: i32 = C_RED;
pub const FG_TEMP: i32 = C_GRAY;
pub const FG_ARCHIVE: i32 = C_BRIGHTMAGENTA;
pub const FG_DOC: i32 = C_BROWN;
pub const FG_SOURCE: i32 = C_CYAN;
pub const FG_MEDIA: i32 = C_GREEN;
pub const FG_GRAPH: i32 = C_BRIGHTCYAN;
pub const FG_DATABASE: i32 = C_BRIGHTRED;

// Top menu bar and pull-down menus
pub const A_MENUBAR: i32 = C_BLACK | (C_CYAN << 5); // bar while inactive
pub const A_MENU: i32 = C_WHITE | (C_CYAN << 5);
pub const A_MENU_HOT: i32 = C_YELLOW | (C_CYAN << 5);
pub const A_MENU_SEL: i32 = C_WHITE | (C_BLACK << 5);
pub const A_MENU_HOTSEL: i32 = C_YELLOW | (C_BLACK << 5);

// Bottom of the screen
pub const A_SHELL: i32 = C_DEFAULT | (C_DEFAULT << 5); // hint + command line
pub const A_KEY_NUM: i32 = C_WHITE | (C_BLACK << 5); // "1" .. "10"
pub const A_KEY_LABEL: i32 = C_BLACK | (C_CYAN << 5); // "Help", "Menu", ...

// Dialogs: normal (grey) and error (red) colour sets
pub const A_DLG: i32 = C_BLACK | (C_LIGHTGRAY << 5);
pub const A_DLG_HOT: i32 = C_BLUE | (C_LIGHTGRAY << 5);
pub const A_DLG_FOCUS: i32 = C_BLACK | (C_CYAN << 5);
pub const A_DLG_HOTFOCUS: i32 = C_BLUE | (C_CYAN << 5);
pub const A_DLG_TITLE: i32 = C_BLUE | (C_LIGHTGRAY << 5);

pub const A_ERR: i32 = C_WHITE | (C_RED << 5);
pub const A_ERR_HOT: i32 = C_YELLOW | (C_RED << 5);
pub const A_ERR_FOCUS: i32 = C_BLACK | (C_LIGHTGRAY << 5);
pub const A_ERR_HOTFOCUS: i32 = C_YELLOW | (C_LIGHTGRAY << 5);
pub const A_ERR_TITLE: i32 = C_YELLOW | (C_RED << 5);

pub const A_INPUT: i32 = C_BLACK | (C_CYAN << 5); // edited input field
pub const A_INPUT_UNCH: i32 = C_GRAY | (C_CYAN << 5); // pre-filled, untouched
pub const A_GAUGE: i32 = C_WHITE | (C_BLACK << 5); // progress bar fill

pub const A_SHADOW: i32 = C_GRAY | (C_BLACK << 5); // dialog drop shadow

// Viewer (F3). The markdown colours are this program's own; mc's viewer
// has no markdown mode.
pub const A_VIEW: i32 = C_LIGHTGRAY | (C_BLUE << 5); // text
pub const A_VIEW_STATUS: i32 = C_BLACK | (C_CYAN << 5); // top status line
pub const A_VIEW_FOUND: i32 = C_YELLOW | (C_CYAN << 5); // search match
pub const A_VIEW_DIM: i32 = C_GRAY | (C_BLUE << 5); // hex offsets
pub const A_MD_H1: i32 = C_WHITE | (C_CYAN << 5); // # heading: a band
pub const A_MD_H2: i32 = C_YELLOW | (C_BLUE << 5); // ## heading
pub const A_MD_H3: i32 = C_WHITE | (C_BLUE << 5); // ### and deeper
pub const A_MD_BOLD: i32 = C_WHITE | (C_BLUE << 5); // **bold**
pub const A_MD_ITALIC: i32 = C_CYAN | (C_BLUE << 5); // *italic*
pub const A_MD_CODE: i32 = C_BRIGHTGREEN | (C_BLUE << 5); // `code`, code blocks
pub const A_MD_LINK: i32 = C_BRIGHTCYAN | (C_BLUE << 5); // [link text]
pub const A_MD_MARK: i32 = C_YELLOW | (C_BLUE << 5); // bullets, numbers
pub const A_MD_RULE: i32 = C_GRAY | (C_BLUE << 5); // rules, table lines, urls
pub const A_MD_QUOTE: i32 = C_CYAN | (C_BLUE << 5); // > quoted text
