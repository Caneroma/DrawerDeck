//! The small drawings of the guides: the other program's page in grey, and only what matters
//! now lit and numbered like the step's list. They are painted (no picture files) with our own
//! colours, and they are only paint: a screen reader hears nothing of them. The words in them
//! are part of the picture and smaller than the guide's own.

use eframe::egui::{
    Align2, Color32, CornerRadius, Painter, Pos2, Rect, Sense, Shape, Stroke, StrokeKind, Ui,
    epaint::RectShape, pos2, vec2,
};

use crate::look::colors::{self, INK, SOFT, TRAY, Tint};
use crate::look::fonts;
use crate::look::key;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Art {
    Login,
    Apps,
    Create,
    Menu,
    Redirect,
    ClientId,
    Secret,
    Allow,
    ObsMenu,
    ObsOn,
    ObsPassword,
    /// The deck keys that OBS brings.
    ObsKeys,
}

const PAGE: Color32 = Color32::from_rgb(0x20, 0x20, 0x24);
const PAGE_EDGE: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);
const WORDS: Color32 = Color32::from_rgb(0x8E, 0x8F, 0x98);
const HEAD: Color32 = Color32::from_rgb(0xC4, 0xC5, 0xCE);
const BAR: Color32 = Color32::from_rgb(0x35, 0x35, 0x3C);
const TILE: Color32 = Color32::from_rgb(0x2C, 0x2C, 0x32);
const SUNK: Color32 = Color32::from_rgb(0x19, 0x19, 0x1D);
const SUNK_EDGE: Color32 = Color32::from_rgb(0x46, 0x46, 0x4F);
const KEY: Color32 = Color32::from_rgb(0x3A, 0x3A, 0x42);
const KEY_WORDS: Color32 = Color32::from_rgb(0xB4, 0xB5, 0xBE);
const LIT_GREY: Color32 = Color32::from_rgb(0x55, 0x56, 0x5F);
const CARD: Color32 = Color32::from_rgb(0x2A, 0x2A, 0x30);
const RING: Color32 = colors::WARN_FILL;

/// The yellow numbered circle, also in front of the lines of a step's list.
pub fn badge(painter: &Painter, at: Pos2, number: usize) {
    painter.circle_filled(at, 12.0, RING);
    painter.text(
        at,
        Align2::CENTER_CENTER,
        number.to_string(),
        fonts::medium(14.0),
        INK,
    );
}

#[derive(Clone, Copy)]
enum Fill {
    /// Only words, as "Cancel".
    None,
    Grey,
    LitGrey,
    Blue,
    Green,
}

struct Canvas<'a>(&'a Painter);

impl Canvas<'_> {
    fn rect(&self, rect: Rect, corner: u8, fill: Color32) {
        self.0.rect_filled(rect, CornerRadius::same(corner), fill);
    }

    fn edge(&self, rect: Rect, corner: u8) {
        self.0.rect_stroke(
            rect,
            CornerRadius::same(corner),
            Stroke::new(1.0, SUNK_EDGE),
            StrokeKind::Inside,
        );
    }

    /// One line of words whose left middle is at `at`.
    fn words(&self, at: Pos2, text: &str, size: f32, colour: Color32) {
        self.0
            .text(at, Align2::LEFT_CENTER, text, fonts::text(size), colour);
    }

    /// A small label of the page.
    fn label(&self, x: f32, y: f32, text: &str) {
        self.words(pos2(x, y), text, 13.0, WORDS);
    }

    /// A heading of the page, its left middle at `at`.
    fn head(&self, at: Pos2, text: &str) {
        self.0
            .text(at, Align2::LEFT_CENTER, text, fonts::medium(16.0), HEAD);
    }

    /// Words that wrap in `width`; returns their height.
    fn wrapped(&self, at: Pos2, text: &str, size: f32, colour: Color32, width: f32) -> f32 {
        let galley = self
            .0
            .layout(text.to_string(), fonts::text(size), colour, width);
        let height = galley.size().y;
        self.0.galley(at, galley, colour);
        height
    }

    fn key_width(&self, text: &str) -> f32 {
        self.0
            .layout_no_wrap(text.to_string(), fonts::medium(14.0), KEY_WORDS)
            .size()
            .x
            + 28.0
    }

    /// A button of the page, 34 high, from its left top. Returns its place.
    fn key(&self, at: Pos2, width: f32, text: &str, fill: Fill) -> Rect {
        let rect = Rect::from_min_size(at, vec2(width, 34.0));
        let (face, ink) = match fill {
            Fill::None => (Color32::TRANSPARENT, KEY_WORDS),
            Fill::Grey => (KEY, KEY_WORDS),
            Fill::LitGrey => (LIT_GREY, Color32::WHITE),
            Fill::Blue => (colors::BLUE.bright, INK),
            Fill::Green => (colors::GREEN.bright, INK),
        };
        self.rect(rect, 8, face);
        self.0.text(
            rect.center(),
            Align2::CENTER_CENTER,
            text,
            fonts::medium(14.0),
            ink,
        );
        rect
    }

    /// A button as wide as its words.
    fn fit(&self, at: Pos2, text: &str, fill: Fill) -> Rect {
        self.key(at, self.key_width(text), text, fill)
    }

    /// The keys at the right end of a row, the last one at the right. Returns their places.
    fn keys_right<const N: usize>(
        &self,
        right: f32,
        top: f32,
        keys: [(&str, Fill); N],
    ) -> [Rect; N] {
        let mut x = right;
        let mut places = [Rect::NOTHING; N];
        for i in (0..N).rev() {
            let (text, fill) = keys[i];
            x -= self.key_width(text);
            places[i] = self.fit(pos2(x, top), text, fill);
            x -= 8.0;
        }
        places
    }

    /// A sunk field, 36 high.
    fn field(&self, left: f32, top: f32, width: f32, text: &str) -> Rect {
        let rect = Rect::from_min_size(pos2(left, top), vec2(width, 36.0));
        self.rect(rect, 8, SUNK);
        self.edge(rect, 8);
        self.0
            .with_clip_rect(rect.intersect(self.0.clip_rect()))
            .text(
                pos2(rect.left() + 11.0, rect.center().y),
                Align2::LEFT_CENTER,
                text,
                fonts::text(14.0),
                WORDS,
            );
        rect
    }

    /// The small copy square at the right end of a field.
    fn copy(&self, field: Rect, live: bool) -> Rect {
        let rect = Rect::from_center_size(
            pos2(field.right() - 18.0, field.center().y),
            vec2(28.0, 28.0),
        );
        let (face, ink) = if live {
            (colors::BLUE.bright, INK)
        } else {
            (colors::BLUE.deep, WORDS)
        };
        self.rect(rect, 7, face);
        key::picture(self.0, rect.center(), "copy", 16.0, ink);
        rect
    }

    /// The one thing to press: a yellow ring round it, and its number at the top right
    /// (0: no number).
    fn lit(&self, rect: Rect, number: usize) {
        self.0.rect_stroke(
            rect.expand(3.0),
            CornerRadius::same(10),
            Stroke::new(3.0, RING),
            StrokeKind::Outside,
        );
        if number > 0 {
            let at = pos2(rect.right() + 2.0, rect.top() - 3.0);
            self.0.circle_filled(at, 15.0, PAGE);
            badge(self.0, at, number);
        }
    }

    fn bar(&self, left: f32, top: f32, width: f32) {
        self.rect(
            Rect::from_min_size(pos2(left, top), vec2(width, 9.0)),
            5,
            BAR,
        );
    }

    /// A tick box with its words; returns the row's place.
    fn tick(&self, left: f32, top: f32, width: f32, text: &str, fill: Option<Color32>) -> Rect {
        let galley = self
            .0
            .layout(text.to_string(), fonts::text(13.0), WORDS, width - 45.0);
        let height = (galley.size().y + 8.0).max(28.0);
        let row = Rect::from_min_size(pos2(left, top), vec2(width, height));
        let square = Rect::from_center_size(pos2(left + 18.0, row.center().y), vec2(20.0, 20.0));
        match fill {
            Some(fill) => {
                self.rect(square, 5, fill);
                key::picture(self.0, square.center(), "check", 14.0, INK);
            }
            None => {
                self.rect(square, 5, SUNK);
                self.edge(square, 5);
            }
        }
        self.0.galley(
            pos2(left + 37.0, row.center().y - galley.size().y / 2.0),
            galley,
            WORDS,
        );
        row
    }
}

/// A grey page from `left`, `top`, `width` wide: `draw` returns where it ends.
fn page(ui: &Ui, left: f32, top: f32, width: f32, draw: impl FnOnce(&Canvas) -> f32) -> f32 {
    let painter = ui.painter();
    let ground = painter.add(Shape::Noop);
    let bottom = draw(&Canvas(painter));
    let rect = Rect::from_min_max(pos2(left, top), pos2(left + width, bottom));
    painter.set(
        ground,
        Shape::Rect(RectShape::new(
            rect,
            CornerRadius::same(14),
            PAGE,
            Stroke::new(1.0, PAGE_EDGE),
            StrokeKind::Inside,
        )),
    );
    bottom
}

/// A card in the middle of a page; `draw` gets its inner left, top and width and returns the
/// bottom of what it drew.
fn card(
    c: &Canvas,
    middle: f32,
    top: f32,
    width: f32,
    draw: impl FnOnce(f32, f32, f32) -> f32,
) -> f32 {
    let ground = c.0.add(Shape::Noop);
    let left = middle - width / 2.0;
    let bottom = draw(left + 20.0, top + 18.0, width - 40.0) + 18.0;
    c.0.set(
        ground,
        Shape::rect_filled(
            Rect::from_min_max(pos2(left, top), pos2(left + width, bottom)),
            CornerRadius::same(12),
            CARD,
        ),
    );
    bottom
}

const PORTAL_APPS: &[&str] = &["Home", "Applications", "Servers", "Embed Debugger"];
const PORTAL_APP: &[&str] = &[
    "General Information",
    "Installation",
    "OAuth2",
    "Bot",
    "Emojis",
    "Webhooks",
];

/// Discord's developer page: what its menu holds, which entry is open and which is lit.
struct Portal<'a> {
    logo: &'a str,
    menu: &'a [&'a str],
    on: &'a str,
    lit: &'a str,
    compact: bool,
}

/// Its head, its menu (left out where the drawing is narrow) and the main part, which `main`
/// draws from left, top and width.
fn portal(
    ui: &Ui,
    place: Rect,
    portal: Portal,
    main: impl FnOnce(&Canvas, f32, f32, f32) -> f32,
) -> f32 {
    let (left, top, width) = (place.left(), place.top(), place.width());
    page(ui, left, top, width, |c| {
        key::picture(c.0, pos2(left + 23.0, top + 20.0), portal.logo, 18.0, HEAD);
        c.0.text(
            pos2(left + 40.0, top + 20.0),
            Align2::LEFT_CENTER,
            "DEVELOPER PORTAL",
            fonts::medium(12.0),
            HEAD,
        );
        let row = top + 40.0;
        let mut menu_end = row;
        let mut x = left + 18.0;
        if width > 440.0 {
            let mut y = row + 4.0;
            let shown = if portal.compact { 4 } else { portal.menu.len() };
            for &item in portal.menu.iter().take(shown) {
                let height = if item.len() > 16 { 44.0 } else { 29.0 };
                let at = Rect::from_min_size(pos2(left + 8.0, y), vec2(134.0, height));
                let lit = item == portal.lit;
                if lit {
                    c.rect(at, 8, LIT_GREY);
                    c.lit(at.shrink(2.0), 0);
                } else if item == portal.on {
                    c.rect(at, 8, BAR);
                }
                c.wrapped(
                    pos2(at.left() + 9.0, at.top() + 6.0),
                    item,
                    13.5,
                    if lit { Color32::WHITE } else { WORDS },
                    116.0,
                );
                y += height + 3.0;
            }
            menu_end = y + 9.0;
            x = left + 168.0;
        }
        let bottom = main(c, x, row + 6.0, left + width - 18.0 - x) + 18.0;
        let least = if portal.compact { 0.0 } else { row + 218.0 };
        bottom.max(menu_end).max(least)
    })
}

/// Two small pages side by side with an arrow between them.
fn pair(
    ui: &Ui,
    place: Rect,
    first: impl FnOnce(&Canvas, f32, f32) -> f32,
    second: impl FnOnce(&Canvas, f32, f32) -> f32,
) -> f32 {
    let (left, top) = (place.left(), place.top());
    let half = (place.width() - 48.0) / 2.0;
    let other = left + half + 48.0;
    let one = page(ui, left, top, half, |c| first(c, left + 14.0, half - 28.0));
    key::picture(
        ui.painter(),
        pos2(left + half + 24.0, top + 100.0),
        "arrow-right",
        24.0,
        SOFT,
    );
    let two = page(ui, other, top, half, |c| {
        second(c, other + 14.0, half - 28.0)
    });
    one.max(two)
}

/// Draws `art` as wide as the place. `logo` is the connection's own picture and colour.
pub fn show(ui: &mut Ui, art: Art, logo: (&str, Tint), compact: bool) {
    let width = ui.available_width();
    let start = ui.cursor().min;
    let (left, top) = (start.x, start.y);
    let middle = left + width / 2.0;
    let place = Rect::from_min_size(start, vec2(width, 0.0));
    let developer = |menu, on, lit| Portal {
        logo: logo.0,
        menu,
        on,
        lit,
        compact,
    };
    let narrow = (width - 32.0).min(300.0);
    let bottom = match art {
        Art::Login => page(ui, left, top, width, |c| {
            card(c, middle, top + 20.0, narrow, |x, y, w| {
                c.head(pos2(x, y + 10.0), "Welcome back!");
                c.label(x, y + 36.0, "Email or phone number");
                c.field(x, y + 48.0, w, "");
                c.label(x, y + 100.0, "Password");
                c.field(x, y + 112.0, w, "");
                let log_in = c.key(pos2(x, y + 164.0), w, "Log In", Fill::Blue);
                c.lit(log_in, 0);
                log_in.bottom()
            }) + 20.0
        }),
        Art::Apps => portal(
            ui,
            place,
            developer(PORTAL_APPS, "Applications", ""),
            |c, x, y, w| {
                c.head(pos2(x, y + 17.0), "Applications");
                let [new] = c.keys_right(x + w - 6.0, y, [("New Application", Fill::Blue)]);
                c.lit(new, 0);
                c.bar(x, y + 45.0, w.min(280.0));
                for i in 0..2 {
                    let at = pos2(x + 104.0 * i as f32, y + 66.0);
                    c.rect(Rect::from_min_size(at, vec2(92.0, 100.0)), 9, TILE);
                }
                y + 166.0
            },
        ),
        Art::Create => page(ui, left, top, width, |c| {
            card(
                c,
                middle,
                top + 14.0,
                (width - 28.0).min(380.0),
                |x, y, w| {
                    c.head(pos2(x, y + 10.0), "Create an application");
                    c.label(x, y + 38.0, "Name");
                    let name = c.field(x, y + 53.0, w, "DrawerDeck");
                    c.label(x, y + 109.0, "Team");
                    let team = c.field(x, y + 124.0, w, "Personal");
                    let caret = pos2(team.right() - 16.0, team.center().y);
                    key::picture(c.0, caret, "caret-down", 16.0, WORDS);
                    let agree = c.tick(
                        x,
                        y + 173.0,
                        w,
                        "By clicking Create, you agree to the Discord terms",
                        Some(colors::BLUE.bright),
                    );
                    let [_, create] = c.keys_right(
                        x + w,
                        agree.bottom() + 14.0,
                        [("Cancel", Fill::None), ("Create", Fill::Blue)],
                    );
                    c.lit(name, 1);
                    c.lit(team, 2);
                    c.lit(agree, 3);
                    c.lit(create, 4);
                    create.bottom()
                },
            ) + 14.0
        }),
        Art::Menu => portal(
            ui,
            place,
            developer(PORTAL_APP, "General Information", "OAuth2"),
            |c, x, y, w| {
                c.head(pos2(x, y + 10.0), "General Information");
                c.bar(x, y + 30.0, w.min(300.0));
                let logo = Rect::from_min_size(pos2(x, y + 50.0), vec2(92.0, 100.0));
                c.rect(logo, 9, TILE);
                let col = x + 104.0;
                let room = x + w - col;
                c.bar(col, y + 50.0, room.min(120.0));
                c.field(col, y + 66.0, room, "");
                c.bar(col, y + 110.0, room.min(160.0));
                c.field(col, y + 126.0, room, "");
                y + 162.0
            },
        ),
        Art::Redirect => portal(
            ui,
            place,
            developer(PORTAL_APP, "OAuth2", ""),
            |c, x, y, w| {
                c.head(pos2(x, y + 10.0), "Redirects");
                c.bar(x, y + 30.0, w.min(330.0));
                let address = c.field(x, y + 52.0, w - 6.0, "http://127.0.0.1");
                let add = c.fit(pos2(x, y + 100.0), "Add Redirect", Fill::Blue);
                let save = Rect::from_min_size(pos2(x - 8.0, y + 150.0), vec2(w + 16.0, 50.0));
                c.rect(save, 9, SUNK);
                let [changes] = c.keys_right(
                    save.right() - 12.0,
                    save.top() + 8.0,
                    [("Save Changes", Fill::Green)],
                );
                c.wrapped(
                    pos2(save.left() + 14.0, save.top() + 9.0),
                    "Careful, you have unsaved changes!",
                    13.0,
                    WORDS,
                    changes.left() - save.left() - 24.0,
                );
                c.lit(address, 2);
                c.lit(add, 1);
                c.lit(changes, 3);
                save.bottom()
            },
        ),
        Art::ClientId => portal(
            ui,
            place,
            developer(PORTAL_APP, "OAuth2", ""),
            |c, x, y, w| {
                c.head(pos2(x, y + 10.0), "Client information");
                let col = (w - 12.0) / 2.0;
                c.label(x, y + 38.0, "Client ID");
                let id = c.field(x, y + 50.0, col, "1234567890123456789");
                let copy = c.copy(id, true);
                let other = x + col + 12.0;
                c.label(other, y + 38.0, "Client Secret");
                let hidden = c.field(other, y + 50.0, col, "Hidden for security");
                c.copy(hidden, false);
                c.fit(pos2(other, y + 94.0), "Reset Secret", Fill::Grey);
                c.lit(copy, 0);
                y + 128.0
            },
        ),
        Art::Secret => pair(
            ui,
            place,
            |c, x, w| {
                c.label(x, top + 22.0, "Client Secret");
                let hidden = c.field(x, top + 34.0, w, "Hidden for security");
                c.copy(hidden, false);
                let reset = c.fit(pos2(x, top + 80.0), "Reset Secret", Fill::LitGrey);
                let ask = Rect::from_min_size(pos2(x, top + 128.0), vec2(w, 88.0));
                c.rect(ask, 9, TILE);
                c.wrapped(
                    pos2(x + 10.0, ask.top() + 10.0),
                    "Regenerate Secret Key?",
                    13.0,
                    HEAD,
                    w - 20.0,
                );
                let [_, yes] = c.keys_right(
                    ask.right() - 10.0,
                    ask.top() + 42.0,
                    [("Nevermind", Fill::None), ("Yes, do it!", Fill::Blue)],
                );
                c.lit(reset, 1);
                c.lit(yes, 2);
                ask.bottom() + 16.0
            },
            |c, x, w| {
                c.label(x, top + 22.0, "Client Secret");
                let shown = c.field(x, top + 34.0, w, "Xk9pQw2LmZ7rT4v ...");
                let copy = c.copy(shown, true);
                c.fit(pos2(x, top + 80.0), "Reset Secret", Fill::Grey);
                c.lit(copy, 3);
                top + 130.0
            },
        ),
        Art::Allow => page(ui, left, top, width, |c| {
            card(c, middle, top + 20.0, narrow, |x, y, w| {
                let mark = pos2(x + w / 2.0, y + 20.0);
                c.0.circle_filled(mark, 20.0, logo.1.bright);
                key::picture(c.0, mark, logo.0, 26.0, INK);
                for (down, text, font, colour) in [
                    (58.0, "DrawerDeck", fonts::medium(16.0), HEAD),
                    (
                        80.0,
                        "wants to access your Discord account",
                        fonts::text(13.0),
                        WORDS,
                    ),
                ] {
                    let at = pos2(mark.x, y + down);
                    c.0.text(at, Align2::CENTER_CENTER, text, font, colour);
                }
                c.bar(mark.x - 105.0, y + 96.0, 210.0);
                c.bar(mark.x - 85.0, y + 112.0, 170.0);
                let [_, authorize] = c.keys_right(
                    x + w,
                    y + 136.0,
                    [("Cancel", Fill::None), ("Authorize", Fill::Blue)],
                );
                c.lit(authorize, 0);
                authorize.bottom()
            }) + 20.0
        }),
        Art::ObsMenu => page(ui, left, top, width, |c| obs_menu(c, left, top, width)),
        Art::ObsOn => page(ui, left, top, width, |c| {
            card(c, middle, top + 12.0, width - 24.0, |x, y, w| {
                let head = c.wrapped(pos2(x, y), "WebSocket Server Settings", 15.0, HEAD, w);
                let y = y + head;
                c.label(x, y + 14.0, "Plugin Settings");
                let blue = Some(colors::BLUE.bright);
                let enable = c.tick(x, y + 31.0, w, "Enable WebSocket server", blue);
                let tray = c.tick(
                    x,
                    enable.bottom() + 8.0,
                    w,
                    "Enable System Tray Alerts",
                    None,
                );
                c.label(x, tray.bottom() + 16.0, "Server Settings");
                let below = tray.bottom() + 26.0;
                let check = c.tick(x, below, w, "Enable Authentication", Some(LIT_GREY));
                let port = c.field(x, check.bottom() + 8.0, w, "Server Port");
                c.0.text(
                    pos2(port.right() - 13.0, port.center().y),
                    Align2::RIGHT_CENTER,
                    "4455",
                    fonts::text(14.0),
                    WORDS,
                );
                let [_, _, apply] = c.keys_right(
                    x + w,
                    port.bottom() + 12.0,
                    [
                        ("OK", Fill::None),
                        ("Cancel", Fill::None),
                        ("Apply", Fill::LitGrey),
                    ],
                );
                c.lit(enable, 1);
                c.lit(apply, 2);
                apply.bottom()
            }) + 12.0
        }),
        Art::ObsPassword => pair(
            ui,
            place,
            |c, x, w| {
                let head = c.wrapped(
                    pos2(x, top + 14.0),
                    "WebSocket Server Settings",
                    15.0,
                    HEAD,
                    w,
                );
                let y = top + 14.0 + head;
                c.label(x, y + 16.0, "Server Password");
                c.field(x, y + 28.0, w, "••••••••••");
                let generate = w.min(c.key_width("Generate Password"));
                c.key(pos2(x, y + 74.0), generate, "Generate Password", Fill::Grey);
                let show = c.key(pos2(x, y + 122.0), w, "Show Connect Info", Fill::LitGrey);
                c.lit(show, 1);
                show.bottom() + 16.0
            },
            |c, x, w| {
                let head = c.wrapped(pos2(x, top + 14.0), "WebSocket Connect Info", 15.0, HEAD, w);
                let y = top + 14.0 + head;
                let small = c.key_width("Copy") - 8.0;
                let beside = |field: Rect| pos2(field.right() - small - 3.0, field.top() + 1.0);
                c.label(x, y + 16.0, "Server Port");
                let port = c.field(x, y + 28.0, w, "4455");
                c.key(beside(port), small, "Copy", Fill::Grey);
                c.label(x, y + 80.0, "Server Password");
                let password = c.field(x, y + 92.0, w, "h7Kq2mWx9LpZ");
                let copy = c.key(beside(password), small, "Copy", Fill::LitGrey);
                c.lit(copy, 2);
                password.bottom() + 16.0
            },
        ),
        Art::ObsKeys => keys(ui, left, top, width),
    };
    ui.allocate_exact_size(vec2(width, bottom - top), Sense::hover());
}

/// OBS' menu bar with Tools opened.
fn obs_menu(c: &Canvas, left: f32, top: f32, width: f32) -> f32 {
    let mut x = left + 8.0;
    let mut y = top + 18.0;
    let mut tools = Rect::NOTHING;
    for item in [
        "File",
        "Edit",
        "View",
        "Profile",
        "Scene Collection",
        "Tools",
        "Help",
    ] {
        let galley =
            c.0.layout_no_wrap(item.to_string(), fonts::text(13.5), WORDS);
        let wide = galley.size().x + 16.0;
        if x + wide > left + width - 8.0 {
            x = left + 8.0;
            y += 30.0;
        }
        let at = Rect::from_min_size(pos2(x, y), vec2(wide, 27.0));
        let mut ink = WORDS;
        if item == "Tools" {
            c.rect(at, 6, LIT_GREY);
            tools = at;
            ink = Color32::WHITE;
        }
        c.words(pos2(x + 8.0, at.center().y), item, 13.5, ink);
        x += wide + 2.0;
    }
    let wide = 250.0_f32.min(width - 24.0);
    let from = left + (width * 0.28).min(210.0).min(width - wide - 12.0);
    let drop = Rect::from_min_size(pos2(from, y + 33.0), vec2(wide, 108.0));
    c.rect(drop, 9, TILE);
    let mut server = Rect::NOTHING;
    let entries = [
        "Auto-Configuration Wizard",
        "WebSocket Server Settings",
        "Scripts",
    ];
    for (i, item) in entries.into_iter().enumerate() {
        let at = Rect::from_min_size(
            pos2(drop.left() + 6.0, drop.top() + 6.0 + 33.0 * i as f32),
            vec2(wide - 12.0, 30.0),
        );
        let mut ink = WORDS;
        if i == 1 {
            c.rect(at, 7, LIT_GREY);
            server = at;
            ink = Color32::WHITE;
        }
        c.words(pos2(at.left() + 10.0, at.center().y), item, 13.5, ink);
    }
    let stage = Rect::from_min_size(
        pos2(left + 14.0, drop.bottom() + 14.0),
        vec2(width - 28.0, 46.0),
    );
    c.rect(stage, 8, SUNK);
    c.lit(tools.shrink(2.0), 1);
    c.lit(server.shrink(2.0), 2);
    stage.bottom() + 14.0
}

/// The four keys OBS brings to a deck, as a deck shows them: a scene that is live, Record, Go
/// live and a microphone.
fn keys(ui: &Ui, left: f32, top: f32, width: f32) -> f32 {
    let side = ((width - 32.0 - 3.0 * 14.0) / 4.0).min(112.0);
    let painter = ui.painter();
    let tray = Rect::from_min_size(
        pos2(left, top),
        vec2(4.0 * side + 3.0 * 14.0 + 32.0, side + 32.0),
    );
    painter.rect_filled(tray, CornerRadius::same(18), TRAY);
    let keys = [
        (
            "Game",
            "Live scene",
            "game-controller",
            colors::VIOLET,
            true,
        ),
        ("Record", "", "record", colors::CORAL, false),
        ("Go live", "", "broadcast", colors::CORAL, false),
        ("Desk mic", "On", "microphone", colors::GREEN, true),
    ];
    for (i, (name, line, picture, tint, lit)) in keys.into_iter().enumerate() {
        let face = Rect::from_min_size(
            pos2(left + 16.0 + (side + 14.0) * i as f32, top + 16.0),
            vec2(side, side),
        );
        let (fill, mark, ink) = if lit {
            (tint.bright, INK, INK)
        } else {
            (tint.deep, tint.bright, colors::TEXT)
        };
        painter.rect_filled(face, CornerRadius::same(15), fill);
        let at = face.left_top() + vec2(20.0, 20.0);
        key::picture(painter, at, picture, 22.0, mark);
        if lit {
            painter.circle_filled(face.right_top() + vec2(-14.0, 14.0), 6.0, colors::LAMP);
        }
        let under = if line.is_empty() { 16.0 } else { 32.0 };
        let at = pos2(face.left() + 10.0, face.bottom() - under);
        painter.text(at, Align2::LEFT_CENTER, name, fonts::medium(14.0), ink);
        if !line.is_empty() {
            let at = pos2(face.left() + 10.0, face.bottom() - 14.0);
            painter.text(at, Align2::LEFT_CENTER, line, fonts::text(12.0), ink);
        }
    }
    tray.bottom()
}
