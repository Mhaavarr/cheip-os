//! Tiles home: the home made of live tiles instead of app icons. Three
//! layouts (Morning, Work, Night), each with its own tiles and wallpaper,
//! changed by hand or by the time of day. The tiles show the data the shell
//! already has: nothing here reads the system or the network
use std::cell::RefCell;

use chrono::{Datelike, Duration, Local, Timelike};
use slint::{ComponentHandle, Model, ModelRc, VecModel};

use crate::controller::{self, Shared, State};
use crate::{AppWindow, Icons, Msg, Shell, TileDay, TileItem, TilePerson, TilesG};

/// A tile: what it shows and its size in cells
#[derive(Clone, Debug, PartialEq)]
pub struct Tile {
    pub kind: String,
    pub w: i32,
    pub h: i32,
}

#[derive(Default)]
struct Board {
    /// in the order of the model: a tile keeps its row while it is dragged
    tiles: Vec<Tile>,
    /// the order they are placed in (indices into `tiles`)
    order: Vec<usize>,
    cols: i32,
    /// the layout the time of day asked for last
    auto_last: i32,
}

thread_local! {
    static BOARD: RefCell<Board> = RefCell::new(Board { cols: 4, auto_last: -1, ..Default::default() });
}

/// The layouts of the sixteen designs of the prototype, in the order of
/// Cg.names: Morning, Work, Night (the clock or the weather in place of its payment tile)
const DEFAULTS: [[&str; 3]; 16] = [
    // collage
    [
        "event:2:2,weather:2:2,clock:4:2,messages:2:2,photo:2:2,timer:2:1,calls:2:1",
        "messages:4:2,notes:2:2,world:2:2,weather:2:2,clock:2:2,controls:4:1",
        "music:4:2,weather:2:2,event:2:2,forecast:4:2,alarm:2:1,stopwatch:2:1",
    ],
    // studio
    [
        "clock:4:2,weather:2:2,messages:2:2,event:2:2,photo:2:2,controls:4:1",
        "messages:4:2,event:2:2,clock:2:2,notes:2:2,weather:2:2,timer:2:1,calls:2:1",
        "music:4:2,clock:4:2,weather:2:2,notes:2:2,alarm:2:1,stopwatch:2:1",
    ],
    // cobalt
    [
        "weather:4:2,event:2:2,clock:2:2,messages:4:2,alarm:2:1,timer:2:1",
        "forecast:4:2,world:2:2,notes:2:2,messages:4:2,controls:4:1",
        "clock:4:2,photo:4:2,music:4:2,controls:4:1",
    ],
    // mono
    [
        "clock:4:2,forecast:4:2,messages:2:2,event:2:2,controls:4:1",
        "event:2:2,clock:2:2,messages:4:2,world:2:2,notes:2:2,people:4:1",
        "music:4:2,weather:2:2,clock:2:2,sliders:4:2,alarm:2:1,stopwatch:2:1",
    ],
    // sun
    [
        "messages:2:2,clock:2:2,photo:4:2,weather:2:2,event:2:2,controls:4:1",
        "clock:4:2,notes:2:2,world:2:2,messages:4:2,calls:2:1,timer:2:1",
        "photo:2:2,weather:2:2,music:4:2,clock:4:2,alarm:2:1,stopwatch:2:1",
    ],
    // glow
    [
        "clock:4:2,weather:2:2,messages:2:2,event:2:2,photo:2:2,controls:4:1",
        "messages:4:2,event:2:2,clock:2:2,notes:2:2,weather:2:2,timer:2:1,calls:2:1",
        "music:4:2,clock:4:2,weather:2:2,notes:2:2,alarm:2:1,stopwatch:2:1",
    ],
    // bubble
    [
        "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,alarm:2:1,music:2:1",
        "days:4:1,messages:4:2,weather:2:2,calls:2:1,timer:2:1,notes:2:2,event:2:1,battery:1:1,torch:1:1",
        "clock:2:2,weather:2:2,music:4:2,timer:2:1,torch:1:1,battery:1:1,messages:2:1,notes:2:1",
    ],
    // blocks
    [
        "clock:4:2,weather:2:2,messages:2:2,controls:4:1,music:2:1,event:2:1,people:4:1",
        "messages:4:2,days:4:1,clock:2:2,weather:2:2,timer:2:1,calls:2:1,notes:2:2,world:2:2",
        "clock:4:2,music:4:2,controls:4:1,weather:2:2,notes:2:2,alarm:2:1,stopwatch:2:1",
    ],
    // ink
    [
        "clock:4:2,weather:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,people:4:1",
        "days:4:1,messages:4:2,notes:2:2,world:2:2,calls:2:1,timer:2:1,controls:4:1",
        "clock:2:2,notes:2:2,music:4:2,alarm:2:1,event:2:1,controls:4:1",
    ],
    // black
    [
        "clock:2:2,weather:2:2,forecast:4:2,messages:4:2,controls:4:1,music:2:1,alarm:2:1",
        "clock:4:2,messages:4:2,notes:2:2,calls:2:1,timer:2:1,event:2:1,battery:1:1,torch:1:1,people:4:1",
        "clock:4:2,music:4:2,sliders:4:2,alarm:2:1,battery:1:1,torch:1:1",
    ],
    // candy
    [
        "weather:2:2,clock:2:2,messages:4:2,people:4:1,music:4:1,notes:2:1,event:2:1",
        "clock:2:2,notes:2:2,days:4:1,messages:4:2,calls:2:1,timer:2:1,world:4:1",
        "music:4:2,clock:2:2,weather:2:2,sliders:4:2,alarm:2:1,notes:2:1",
    ],
    // hills
    [
        "forecast:4:2,clock:2:2,messages:2:2,controls:4:1,event:2:1,alarm:2:1",
        "clock:2:2,world:2:2,messages:4:2,people:4:1,calls:2:1,timer:2:1",
        "clock:4:2,music:4:2,controls:4:1,alarm:2:1,notes:2:1",
    ],
    // frost
    [
        "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,controls:4:1,music:4:1",
        "days:4:1,messages:4:2,clock:2:2,calls:2:1,timer:2:1,notes:2:2,world:2:2,people:4:1",
        "clock:2:2,weather:2:2,music:4:2,controls:4:1,sliders:4:2,alarm:2:1,notes:2:1",
    ],
    // crystal
    [
        "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,controls:4:1,music:4:1",
        "days:4:1,messages:4:2,clock:2:2,calls:2:1,timer:2:1,notes:2:2,world:2:2,people:4:1",
        "clock:2:2,weather:2:2,music:4:2,controls:4:1,sliders:4:2,alarm:2:1,notes:2:1",
    ],
    // tint
    [
        "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,controls:4:1,music:4:1",
        "days:4:1,messages:4:2,clock:2:2,calls:2:1,timer:2:1,notes:2:2,world:2:2,people:4:1",
        "clock:2:2,weather:2:2,music:4:2,controls:4:1,sliders:4:2,alarm:2:1,notes:2:1",
    ],
    // smoke
    [
        "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,controls:4:1,music:4:1",
        "days:4:1,messages:4:2,clock:2:2,calls:2:1,timer:2:1,notes:2:2,world:2:2,people:4:1",
        "clock:2:2,weather:2:2,music:4:2,controls:4:1,sliders:4:2,alarm:2:1,notes:2:1",
    ],
];
/// The ones before (until 12/2026): a phone that still has them, never
/// changed by hand, takes the new ones
const OLD_DEFAULTS: [&str; 3] = [
    "weather:4:2,clock:2:2,event:2:1,battery:1:1,torch:1:1,messages:4:2,music:2:1,notes:2:1",
    "days:4:1,messages:4:2,clock:2:2,calls:2:1,timer:2:1,notes:2:2,event:2:1,battery:1:1,torch:1:1,people:4:1",
    "clock:2:2,weather:2:2,music:4:2,controls:4:1,timer:2:1,torch:1:1,battery:1:1,messages:2:1,notes:2:1",
];
/// wallpaper, palette, theme (0 dark, 1 light) of each layout until changed
const LOOKS: [&str; 3] = ["9:0:1", "7:0:1", "5:0:0"];

const KINDS: [(&str, &str); 22] = [
    ("weather", "Weather"),
    ("clock", "Clock"),
    ("days", "Week"),
    ("battery", "Battery"),
    ("torch", "Flashlight"),
    ("messages", "Messages"),
    ("music", "Music"),
    ("notes", "Notes"),
    ("calls", "Calls"),
    ("event", "Next event"),
    ("timer", "Timer"),
    ("memory", "Memory"),
    ("forecast", "Forecast"),
    ("controls", "Switches"),
    ("sliders", "Sliders"),
    ("people", "People"),
    ("photo", "Photo"),
    ("alarm", "Alarm"),
    ("stopwatch", "Stopwatch"),
    ("world", "World clock"),
    ("storage", "Storage"),
    ("search", "Search"),
];

/// The sizes a tile can have, the first is the one it starts with
pub fn sizes(kind: &str) -> &'static [(i32, i32)] {
    match kind {
        "weather" => &[(4, 2), (2, 2), (2, 1)],
        "clock" => &[(2, 2), (4, 2), (1, 1)],
        "days" | "search" => &[(4, 1)],
        "forecast" | "sliders" => &[(4, 2)],
        "controls" | "people" => &[(4, 1), (2, 2)],
        "photo" => &[(2, 2), (4, 2)],
        "world" => &[(2, 2), (4, 1)],
        "messages" => &[(4, 2), (2, 2), (2, 1)],
        "music" => &[(4, 2), (4, 1), (2, 1)],
        "notes" => &[(2, 2), (4, 2), (2, 1)],
        "event" | "timer" | "alarm" | "stopwatch" => &[(2, 1), (2, 2)],
        "battery" | "torch" | "memory" | "storage" => &[(1, 1), (2, 1)],
        k if k == "calls" || k.starts_with("app:") => &[(2, 1), (1, 1)],
        _ => &[],
    }
}

/// "weather:4:2,clock:2:2": unknown tiles, wrong sizes and doubles are left out
pub fn parse(s: &str) -> Vec<Tile> {
    let mut v: Vec<Tile> = vec![];
    for part in s.split(',') {
        let mut p = part.rsplitn(3, ':');
        let (Some(h), Some(w), Some(kind)) = (p.next(), p.next(), p.next()) else { continue };
        let (Ok(w), Ok(h)) = (w.parse::<i32>(), h.parse::<i32>()) else { continue };
        if sizes(kind).contains(&(w, h)) && !v.iter().any(|t| t.kind == kind) {
            v.push(Tile { kind: kind.into(), w, h });
        }
    }
    v
}

pub fn write(v: &[Tile]) -> String {
    v.iter().map(|t| format!("{}:{}:{}", t.kind, t.w, t.h)).collect::<Vec<_>>().join(",")
}

/// Where each tile goes: the first free place, row by row. Returns the
/// (column, row) of each and how many rows they fill
pub fn pack(sizes: &[(i32, i32)], cols: i32) -> (Vec<(i32, i32)>, i32) {
    let cols = cols.max(4) as usize;
    let mut used: Vec<Vec<bool>> = vec![];
    let mut out = vec![];
    for &(w, h) in sizes {
        let (w, h) = (w as usize, h as usize);
        let mut row = 0;
        let (c, r) = 'found: loop {
            while used.len() < row + h {
                used.push(vec![false; cols]);
            }
            for c in 0..=cols - w {
                if (row..row + h).all(|y| (c..c + w).all(|x| !used[y][x])) {
                    break 'found (c, row);
                }
            }
            row += 1;
        };
        for line in used.iter_mut().skip(r).take(h) {
            line[c..c + w].fill(true);
        }
        out.push((c as i32, r as i32));
    }
    let rows = used.iter().rposition(|l| l.iter().any(|x| *x)).map(|r| r as i32 + 1).unwrap_or(0);
    (out, rows)
}

/// 5 to 10 Morning, 10 to 18 Work, then Night
pub fn mode_at(hour: u32) -> i32 {
    match hour {
        5..=9 => 0,
        10..=17 => 1,
        _ => 2,
    }
}

fn pref(key: &str) -> Option<String> {
    controller::shared().and_then(|st| st.try_borrow().ok().and_then(|s| s.store.data.prefs.get(key).cloned()))
}

fn save(key: &str, v: String) {
    if let Some(st) = controller::shared() {
        if let Ok(mut s) = st.try_borrow_mut() {
            s.store.data.prefs.insert(key.into(), v);
            s.store.save();
        }
    }
}

fn kind_glyph(ui: &AppWindow, kind: &str) -> slint::SharedString {
    let i = ui.global::<Icons>();
    match kind {
        "battery" => i.get_battery_f(),
        "torch" => i.get_torch_f(),
        "timer" => i.get_timer_f(),
        "memory" => i.get_chip_f(),
        "forecast" => i.get_sun_f(),
        "controls" => i.get_wifi_f(),
        "sliders" => i.get_tune_f(),
        "people" => i.get_users_f(),
        "photo" => i.get_picture_f(),
        "alarm" => i.get_alarm_f(),
        "stopwatch" => i.get_stopwatch_f(),
        "world" => i.get_world_f(),
        "storage" => i.get_storage_f(),
        "search" => i.get_search_f(),
        "calls" => i.get_phone_f(),
        "days" | "event" => i.get_calendar_f(),
        "weather" => i.get_sun_f(),
        "clock" => i.get_clock_f(),
        k => controller::glyph(ui, k.strip_prefix("app:").unwrap_or(k)),
    }
}

fn kind_label(kind: &str) -> String {
    if let Some(id) = kind.strip_prefix("app:") {
        return controller::catalog().into_iter().find(|a| a.0 == id).map(|a| a.1).unwrap_or_else(|| id.into());
    }
    KINDS.iter().find(|k| k.0 == kind).map(|k| k.1.to_string()).unwrap_or_default()
}

/// A tile for the screen: an app brings its own icon along
fn item(ui: &AppWindow, t: &Tile, cat: &[(String, String, bool, Option<std::path::PathBuf>)]) -> TileItem {
    let mut out = TileItem { label: kind_label(&t.kind).into(), glyph: kind_glyph(ui, &t.kind), kind: t.kind.as_str().into(), w: t.w, h: t.h, ..Default::default() };
    if let Some(id) = t.kind.strip_prefix("app:") {
        out.is_app = true;
        if let (Some((id, n, a, icon)), Some(st)) = (cat.iter().find(|c| c.0 == id).cloned(), controller::shared()) {
            if let Ok(s) = st.try_borrow() {
                out.app = controller::entry(ui, &s, &id, &n, a, icon);
            }
        }
    }
    out
}

/// Places the tiles again. `rebuild`: tiles came or went, a new model;
/// otherwise only the rows change, so the tile under the finger stays itself
fn place(ui: &AppWindow, rebuild: bool) {
    let g = ui.global::<TilesG>();
    BOARD.with(|b| {
        let b = b.borrow();
        let (at, rows) = pack(&b.order.iter().map(|&i| (b.tiles[i].w, b.tiles[i].h)).collect::<Vec<_>>(), b.cols);
        let cat = controller::catalog();
        let mut items: Vec<TileItem> = b.tiles.iter().map(|t| item(ui, t, &cat)).collect();
        for (n, &i) in b.order.iter().enumerate() {
            (items[i].col, items[i].row) = at[n];
        }
        g.set_rows(rows);
        let m = g.get_tiles();
        if rebuild || m.row_count() != items.len() {
            g.set_tiles(ModelRc::new(VecModel::from(items)));
            let mut more: Vec<String> = KINDS.iter().map(|k| k.0.to_string()).collect();
            // then every app that has no tile of its own
            let own = ["phone", "messages", "clock", "weather", "music", "notes"];
            more.extend(cat.iter().filter(|a| !own.contains(&a.0.as_str())).map(|a| format!("app:{}", a.0)));
            let more: Vec<TileItem> = more.into_iter().filter(|k| !b.tiles.iter().any(|t| &t.kind == k)).map(|kind| item(ui, &Tile { kind, w: 1, h: 1 }, &cat)).collect();
            g.set_more(ModelRc::new(VecModel::from(more)));
        } else {
            for (i, t) in items.into_iter().enumerate() {
                m.set_row_data(i, t);
            }
        }
    });
}

/// The design on screen
fn design(ui: &AppWindow) -> usize {
    (ui.global::<TilesG>().get_theme().max(0) as usize).min(DEFAULTS.len() - 1)
}

/// Every design keeps its own tiles, one set for each part of the day
fn lay_key(design: usize, mode: i32) -> String {
    format!("tiles_lay_{design}_{mode}")
}

fn load(ui: &AppWindow, mode: i32) {
    let d = design(ui);
    let tiles = parse(&pref(&lay_key(d, mode)).unwrap_or_else(|| DEFAULTS[d][mode as usize].into()));
    BOARD.with(|b| {
        let mut b = b.borrow_mut();
        b.order = (0..tiles.len()).collect();
        b.tiles = tiles;
    });
    place(ui, true);
    fill(ui);
}

/// What a tile just put on the home shows, without waiting for the next tick
fn fill(ui: &AppWindow) {
    if has("photo") {
        photo();
    }
    if has("world") {
        if let Some(st) = controller::shared() {
            if let Ok(s) = st.try_borrow() {
                crate::ctl_clock::push_cities(ui, &s.store.data.cities);
            }
        }
    }
}

fn keep(ui: &AppWindow) {
    let s = BOARD.with(|b| {
        let b = b.borrow();
        write(&b.order.iter().map(|&i| b.tiles[i].clone()).collect::<Vec<_>>())
    });
    save(&lay_key(design(ui), ui.global::<TilesG>().get_mode()), s);
}

/// The look on screen now: "wallpaper:palette:theme"
fn look() -> Option<String> {
    let st = controller::shared()?;
    let s = st.try_borrow().ok()?;
    let c = &s.store.data.style;
    Some(format!("{}:{}:{}", c.wallpaper, c.palette, c.theme_mode))
}

/// The colours of the Tiles theme in use, when the tiles have one
pub fn collage(ui: &AppWindow) -> Option<crate::style::Collage> {
    let g = ui.global::<TilesG>();
    if !g.get_skin() {
        return None;
    }
    let (c, l) = (ui.global::<crate::Cg>(), ui.global::<crate::Dz>().get_l());
    let pal: Vec<slint::Color> = c.get_pals().row_data(g.get_theme().max(0) as usize)?.iter().collect();
    (pal.len() == 5).then_some(())?;
    Some(crate::style::Collage {
        dark: l.dark,
        page: l.page,
        ink: l.page_ink,
        tile: l.pt.row_data(2)?,
        accent: if g.get_theme() == 0 { pal[1] } else { l.solid },
        on_accent: (g.get_theme() != 0).then_some(l.on),
        soft: l.soft,
        pop: if g.get_theme() == 0 { pal[4] } else { l.pop },
        font: l.font,
    })
}

/// The theme changed: the colours of every app again
fn retheme(ui: &AppWindow) {
    if let Some(st) = controller::shared() {
        if let Ok(s) = st.try_borrow() {
            crate::ctl_style::apply_from(ui, &s);
        }
    }
}

fn set_look(ui: &AppWindow, v: &str) {
    let n: Vec<i32> = v.split(':').filter_map(|x| x.parse().ok()).collect();
    let (&[w, p, t], Some(st)) = (&n[..], controller::shared()) else { return };
    let Ok(mut s) = st.try_borrow_mut() else { return };
    let c = &mut s.store.data.style;
    if (c.wallpaper, c.palette, c.theme_mode) == (w, p, t) {
        return;
    }
    (c.wallpaper, c.palette, c.theme_mode) = (w, p, t);
    s.store.save();
    crate::ctl_style::apply_from(ui, &s);
    crate::ctl_style::sync_dark_toggle(ui, &mut s);
}

fn set_mode(ui: &AppWindow, mode: i32) {
    let g = ui.global::<TilesG>();
    let (old, mode) = (g.get_mode(), mode.clamp(0, 2));
    if old == mode {
        return;
    }
    // the wallpaper chosen while a layout was on stays with that layout
    if let Some(l) = look() {
        save(&format!("tiles_look_{old}"), l);
    }
    g.set_edit(false);
    g.set_mode(mode);
    save("tiles_mode", mode.to_string());
    load(ui, mode);
    set_look(ui, &pref(&format!("tiles_look_{mode}")).unwrap_or_else(|| LOOKS[mode as usize].into()));
    retheme(ui);
}

/// Another design: its colours, its background, its tiles
fn set_design(ui: &AppWindow, n: i32) {
    let g = ui.global::<TilesG>();
    g.set_look(1);
    g.set_theme(n.clamp(0, DEFAULTS.len() as i32 - 1));
    save("tiles_look", "1".into());
    save("tiles_theme", g.get_theme().to_string());
    load(ui, g.get_mode());
    retheme(ui);
}

/// The dark switch of the quick settings: a design is dark or light by the
/// part of the day, so the switch goes to Night or back
pub fn dark_switch(ui: &AppWindow, on: bool) {
    let g = ui.global::<TilesG>();
    if g.get_skin() {
        g.invoke_set_auto(false);
        g.invoke_set_mode(if on { 2 } else { 0 });
    }
}

fn set_on(ui: &AppWindow, on: bool) {
    let g = ui.global::<TilesG>();
    if g.get_on() == on {
        return;
    }
    let mode = g.get_mode();
    if let Some(l) = look() {
        save(&if on { "tiles_before".into() } else { format!("tiles_look_{mode}") }, l);
    }
    g.set_edit(false);
    g.set_apps_open(false);
    g.set_on(on);
    save("tiles_on", if on { "1" } else { "0" }.into());
    if on {
        load(ui, mode);
        set_look(ui, &pref(&format!("tiles_look_{mode}")).unwrap_or_else(|| LOOKS[mode as usize].into()));
        tick(ui);
    } else if let Some(l) = pref("tiles_before") {
        set_look(ui, &l);
    }
    retheme(ui);
}

/// The message waiting for an answer and the week. Called when messages or
/// events change (the state is already borrowed there)
pub fn refresh(ui: &AppWindow, st: &State) {
    let g = ui.global::<TilesG>();
    let threads = st.store.threads();
    let waiting: Vec<_> = threads.iter().filter(|t| t.2 > 0).collect();
    g.set_waiting(waiting.len() as i32);
    if let Some((number, last, _)) = waiting.first() {
        let name = st.store.contact_name(number).unwrap_or_else(|| number.clone());
        g.set_msg_initial(controller::initial(&name));
        g.set_msg_name(name.into());
        g.set_msg_text(last.text.as_str().into());
        g.set_msg_number(number.as_str().into());
    }
    // starred contacts; with none, the last different ones called
    let one = |name: String, number: &str| TilePerson { initial: controller::initial(&name), name: name.split_whitespace().next().unwrap_or(&name).into(), number: number.into() };
    let mut people: Vec<TilePerson> = st.store.data.contacts.iter().filter(|c| c.favorite).map(|c| one(c.name.clone(), &c.number)).collect();
    let mut calls: Vec<_> = st.store.data.calls.iter().collect();
    calls.sort_by_key(|c| -c.ts);
    for c in calls {
        let p = one(st.store.contact_name(&c.number).unwrap_or_else(|| c.number.clone()), &c.number);
        if !people.iter().any(|x| x.name == p.name) {
            people.push(p);
        }
    }
    people.truncate(4);
    g.set_people(ModelRc::new(VecModel::from(people)));
    let sel = g.get_day();
    let days: Vec<TileDay> = (0..6)
        .map(|n| {
            let d = st.today + Duration::days(n);
            let name = (["Mon", "Tue", "Wed", "Thu", "Fri", "Sat", "Sun"][d.weekday().num_days_from_monday() as usize]);
            TileDay { name: name.into(), n: d.day() as i32, has: st.store.has_events(&d.format("%Y-%m-%d").to_string()) }
        })
        .collect();
    let day = st.today + Duration::days(sel as i64);
    let iso = day.format("%Y-%m-%d").to_string();
    let now = if sel == 0 { Local::now().format("%H:%M").to_string() } else { String::new() };
    // today: what is still to come, or the last one of the day
    let ev = st.store.events_on(&iso);
    let e = ev.iter().find(|e| e.time >= now).or(ev.last());
    g.set_ev_title(e.map(|e| e.title.clone()).unwrap_or_else(|| "No events".to_string()).into());
    let when = if sel == 0 { "Today".to_string() } else { days[sel.clamp(0, 5) as usize].name.to_string() };
    g.set_ev_when(match e { Some(e) => format!("{when}, {}", e.time), None => when }.into());
    g.set_days(ModelRc::new(VecModel::from(days)));
}

thread_local! {
    /// the photo on the tile (its file), so it is read once
    static PHOTO: RefCell<Option<std::path::PathBuf>> = const { RefCell::new(None) };
}

fn has(kind: &str) -> bool {
    BOARD.with(|b| b.borrow().tiles.iter().any(|t| t.kind == kind))
}

/// The newest photo, made small away from the interface thread
fn photo() {
    let old = PHOTO.with(|p| p.borrow().clone());
    crate::bg(move || {
        let newest = crate::media::scan(&crate::files::home().join("Pictures")).into_iter().find(|e| e.kind == crate::files::Kind::Image).map(|e| e.path);
        if newest == old {
            return;
        }
        let small = newest.as_ref().and_then(|src| {
            let dst = crate::media::thumb_path(src).with_extension("tile.png");
            (dst.exists() || crate::media::image_thumb(src, &dst, 640)).then_some(dst)
        });
        let _ = slint::invoke_from_event_loop(move || {
            let Some(ui) = controller::ui_handle() else { return };
            let g = ui.global::<TilesG>();
            let img = small.and_then(|p| slint::Image::load_from_path(&p).ok());
            g.set_has_photo(img.is_some());
            g.set_photo(img.unwrap_or_default());
            PHOTO.with(|p| *p.borrow_mut() = newest);
        });
    });
}

/// Twice a minute, only while the tiles are the home: the layout for the
/// time of day and the event that comes next
fn tick(ui: &AppWindow) {
    let g = ui.global::<TilesG>();
    if !g.get_on() {
        return;
    }
    if let Some(st) = controller::shared() {
        if let Ok(s) = st.try_borrow() {
            refresh(ui, &s);
            if has("world") {
                crate::ctl_clock::push_cities(ui, &s.store.data.cities);
            }
        }
    }
    if has("photo") {
        photo();
    }
    let want = mode_at(Local::now().hour());
    let last = BOARD.with(|b| std::mem::replace(&mut b.borrow_mut().auto_last, want));
    // a layout picked by hand stays until the next time band
    if g.get_auto() && want != last && !g.get_edit() && !ui.global::<Shell>().get_app_open() {
        set_mode(ui, want);
    }
}

pub fn wire(ui: &AppWindow, _st: &Shared) {
    let g = ui.global::<TilesG>();
    // the Tiles home is on unless it was switched off
    g.set_on(pref("tiles_on").as_deref() != Some("0"));
    g.set_auto(pref("tiles_auto").as_deref() != Some("0"));
    let style = |k: &str, d: i32| pref(&format!("tiles_{k}")).and_then(|v| v.parse().ok()).unwrap_or(d).clamp(0, 2);
    g.set_shape(style("shape", 0));
    g.set_tint(style("tint", 0));
    g.set_glass(style("glass", 1));
    g.set_face(style("face", 0));
    g.set_look(style("look", 1).min(1));
    g.set_theme(pref("tiles_theme").and_then(|v| v.parse().ok()).unwrap_or(0).clamp(0, 15));
    // tiles arranged before each design had its own: they stay with the design in use
    for m in 0..3 {
        let key = lay_key(design(ui), m);
        if let Some(old) = pref(&format!("tiles_lay_{m}")) {
            let own = old != OLD_DEFAULTS[m as usize] && old != DEFAULTS[0][m as usize] && old != "-";
            if own && pref(&key).is_none() {
                save(&key, old.clone());
            }
            if old != "-" {
                save(&format!("tiles_lay_{m}"), "-".into());
            }
        }
    }
    // the page with the designs, once
    g.set_choosing(pref("tiles_chosen").is_none());
    g.on_chosen(|n| {
        let Some(ui) = controller::ui_handle() else { return };
        save("tiles_chosen", "1".into());
        match n {
            0..=15 => set_design(&ui, n),
            16 => ui.global::<TilesG>().invoke_set_style("look".into(), 0),
            _ => {}
        }
    });
    g.on_set_style(|k, v| {
        let Some(ui) = controller::ui_handle() else { return };
        let g = ui.global::<TilesG>();
        match k.as_str() {
            "shape" => g.set_shape(v),
            "tint" => g.set_tint(v),
            "glass" => g.set_glass(v),
            "face" => g.set_face(v),
            "look" => g.set_look(v.clamp(0, 1)),
            "theme" => return set_design(&ui, v),
            _ => return,
        }
        save(&format!("tiles_{k}"), v.to_string());
        if k == "look" {
            retheme(&ui);
        }
    });
    g.on_app_of(|k| if k == "photo" { "files".into() } else if k == "forecast" { "weather".into() } else if k == "alarm" || k == "world" { "clock".into() } else { k.strip_prefix("app:").unwrap_or(&k).into() });
    g.on_sizes_of(|k| sizes(&k).len() as i32);
    let mode = pref("tiles_mode").and_then(|v| v.parse().ok()).unwrap_or(0).clamp(0, 2);
    g.set_mode(mode);
    load(ui, mode);
    tick(ui);
    // the state is still borrowed while this runs: the colours just after
    slint::Timer::single_shot(std::time::Duration::ZERO, || {
        if let Some(ui) = controller::ui_handle() {
            retheme(&ui);
        }
    });

    g.on_set_on(|v| {
        if let Some(ui) = controller::ui_handle() {
            set_on(&ui, v);
        }
    });
    g.on_set_auto(|v| {
        let Some(ui) = controller::ui_handle() else { return };
        ui.global::<TilesG>().set_auto(v);
        save("tiles_auto", if v { "1" } else { "0" }.into());
        BOARD.with(|b| b.borrow_mut().auto_last = -1);
        tick(&ui);
    });
    g.on_set_mode(|m| {
        if let Some(ui) = controller::ui_handle() {
            set_mode(&ui, m);
        }
    });
    g.on_set_cols(|n| {
        let Some(ui) = controller::ui_handle() else { return };
        BOARD.with(|b| b.borrow_mut().cols = n);
        place(&ui, false);
    });
    g.on_pick_day(|n| {
        let Some(ui) = controller::ui_handle() else { return };
        ui.global::<TilesG>().set_day(n.clamp(0, 5));
        if let Some(st) = controller::shared() {
            refresh(&ui, &st.borrow());
        }
    });
    g.on_at(|c, r| {
        BOARD.with(|b| {
            let b = b.borrow();
            let (at, _) = pack(&b.order.iter().map(|&i| (b.tiles[i].w, b.tiles[i].h)).collect::<Vec<_>>(), b.cols);
            let (c, r) = (c.floor() as i32, r.floor() as i32);
            b.order.iter().zip(at).find(|(&i, (x, y))| c >= *x && c < x + b.tiles[i].w && r >= *y && r < y + b.tiles[i].h).map(|(&i, _)| i as i32).unwrap_or(-1)
        })
    });
    g.on_move_tile(|from, to| {
        let Some(ui) = controller::ui_handle() else { return };
        BOARD.with(|b| {
            let o = &mut b.borrow_mut().order;
            let at = |v: &Vec<usize>, i: i32| v.iter().position(|x| *x as i32 == i);
            if let (Some(a), Some(z)) = (at(o, from), at(o, to)) {
                let t = o.remove(a);
                o.insert(z, t);
            }
        });
        place(&ui, false);
    });
    g.on_moved(|| {
        if let Some(ui) = controller::ui_handle() {
            keep(&ui);
        }
    });
    g.on_resize(|i| {
        let Some(ui) = controller::ui_handle() else { return };
        BOARD.with(|b| {
            if let Some(t) = b.borrow_mut().tiles.get_mut(i as usize) {
                let s = sizes(&t.kind);
                let n = s.iter().position(|x| *x == (t.w, t.h)).map(|p| (p + 1) % s.len()).unwrap_or(0);
                (t.w, t.h) = s[n];
            }
        });
        place(&ui, false);
        keep(&ui);
    });
    // add and remove change the model: after the touch that asked for it,
    // not while its tile is still handling the event
    g.on_remove(|i| {
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let Some(ui) = controller::ui_handle() else { return };
            BOARD.with(|b| {
                let mut b = b.borrow_mut();
                if (i as usize) < b.tiles.len() {
                    b.tiles.remove(i as usize);
                    b.order.retain(|x| *x != i as usize);
                    b.order.iter_mut().filter(|x| **x > i as usize).for_each(|x| *x -= 1);
                }
            });
            place(&ui, true);
            keep(&ui);
        });
    });
    g.on_add(|kind| {
        slint::Timer::single_shot(std::time::Duration::ZERO, move || {
            let Some(ui) = controller::ui_handle() else { return };
            let Some(&(w, h)) = sizes(&kind).first() else { return };
            BOARD.with(|b| {
                let mut b = b.borrow_mut();
                if !b.tiles.iter().any(|t| t.kind == kind.as_str()) {
                    b.tiles.push(Tile { kind: kind.to_string(), w, h });
                    let n = b.tiles.len() - 1;
                    b.order.push(n);
                }
            });
            place(&ui, true);
            fill(&ui);
            keep(&ui);
        });
    });
    g.on_reset(|| {
        slint::Timer::single_shot(std::time::Duration::ZERO, || {
            let Some(ui) = controller::ui_handle() else { return };
            let mode = ui.global::<TilesG>().get_mode();
            let d = design(&ui);
            save(&lay_key(d, mode), DEFAULTS[d][mode as usize].into());
            load(&ui, mode);
        });
    });
    g.on_find(|q| {
        let Some(ui) = controller::ui_handle() else { return };
        let Some(st) = controller::shared() else { return };
        let s = st.borrow();
        let q = q.trim().to_lowercase();
        let mut v: Vec<_> = controller::catalog().into_iter().filter(|a| q.is_empty() || a.1.to_lowercase().contains(&q)).collect();
        v.sort_by_key(|a| a.1.to_lowercase());
        let v: Vec<_> = v.into_iter().map(|(id, n, a, icon)| controller::entry(&ui, &s, &id, &n, a, icon)).collect();
        ui.global::<TilesG>().set_apps(ModelRc::new(VecModel::from(v)));
    });
    g.on_reply(|text| {
        let Some(ui) = controller::ui_handle() else { return };
        let g = ui.global::<TilesG>();
        let (number, name) = (g.get_msg_number(), g.get_msg_name());
        let ready = controller::shared().map(|st| { let s = st.borrow(); !s.live || s.modem_ok }).unwrap_or(false);
        if !ready {
            controller::toast(&ui, "Modem not available, message not sent");
            return;
        }
        ui.global::<Msg>().invoke_send(number.clone(), text);
        // answered: the conversation counts as read
        if let Some(st) = controller::shared() {
            let mut s = st.borrow_mut();
            s.store.conversation(&number);
            s.store.save();
            crate::ctl_comm::push_threads(&ui, &s);
            controller::push_apps(&ui, &s);
        }
        controller::toast(&ui, &format!("{} {name}", "Replied to".to_string()));
    });
    let t = slint::Timer::default();
    t.start(slint::TimerMode::Repeated, std::time::Duration::from_secs(30), || {
        if let Some(ui) = controller::ui_handle() {
            tick(&ui);
        }
    });
    std::mem::forget(t);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_layouts_fill_their_rows() {
        for d in DEFAULTS.iter().flatten() {
            let v = parse(d);
            assert_eq!(write(&v), *d);
            let s: Vec<_> = v.iter().map(|t| (t.w, t.h)).collect();
            let (_, r) = pack(&s, 4);
            assert_eq!(s.iter().map(|(w, h)| w * h).sum::<i32>(), r * 4, "no holes in {d}");
        }
    }

    #[test]
    fn every_kind_has_a_size_and_a_name() {
        for (k, _) in KINDS {
            assert!(!sizes(k).is_empty(), "{k}");
            assert!(sizes(k).iter().all(|(w, h)| (1..=4).contains(w) && (1..=2).contains(h)));
        }
        assert_eq!(parse("app:com.whatsapp:1:1")[0].kind, "app:com.whatsapp");
    }

    #[test]
    fn tiles_never_overlap() {
        let s = [(2, 1), (4, 2), (1, 1), (2, 2), (1, 1), (4, 1), (2, 2)];
        for cols in [4, 8] {
            let (at, rows) = pack(&s, cols);
            let mut seen = std::collections::HashSet::new();
            for ((w, h), (c, r)) in s.iter().zip(&at) {
                for x in *c..c + w {
                    for y in *r..r + h {
                        assert!(x < cols && y < rows && seen.insert((x, y)));
                    }
                }
            }
        }
    }

    #[test]
    fn a_broken_layout_keeps_what_is_good() {
        assert_eq!(parse("clock:2:2,clock:1:1,ghost:2:2,weather:9:9,,app:camera:1:1"), vec![
            Tile { kind: "clock".into(), w: 2, h: 2 },
            Tile { kind: "app:camera".into(), w: 1, h: 1 },
        ]);
    }

    #[test]
    fn the_day_has_three_parts() {
        assert_eq!([4, 5, 9, 10, 17, 18, 23, 0].map(mode_at), [2, 0, 0, 1, 1, 2, 2, 2]);
    }
}
