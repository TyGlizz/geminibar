//! The first run: a few short questions, each of which can be skipped, and nothing else.
use super::settings::{accents, island_name};
use crate::state::*;
use crate::ui::*;
use smooth_core::config::{Clock, Edge, Island, Theme, Units};
use smooth_core::i18n::{capital, tr, weekday};
use smooth_core::{rect, Rect};
use std::rc::Rc;

pub const SIZE: (f32, f32) = (560.0, 540.0);
/// The last step, counted from 0.
pub const LAST: u8 = 5;

pub fn draw(ui: &mut Ui, step: u8) {
    let c = ui.c;
    let mut a = ui.p.area().inset(34.0, 28.0);
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(8.0);
    for i in 0..=LAST {
        let on = i == step;
        ui.p.fill(rect(foot.x + i as f32 * 14.0 + if i > step { 14.0 } else { 0.0 }, foot.cy() - 3.5, if on { 21.0 } else { 7.0 }, 7.0), 3.5, if on { c.accent } else { c.track });
    }
    let next = foot.cut_right(130.0);
    match step {
        0 => hello(ui, a),
        1 => yours(ui, a),
        2 => place(ui, a),
        3 => bar(ui, a),
        4 => windows(ui, a),
        _ => online(ui, a),
    }
    if step == 0 && ui.st.loose {
        // Whoever has only downloaded it decides first. The questions come after that, in the copy that stays.
        ui.button(next, None, "Install", Kind::Primary, Act::Install);
        ui.button(foot.cut_right(130.0).inset(6.0, 0.0), None, "Just try it", Kind::Normal, Act::Open(What::Welcome(1)));
        return;
    }
    if step < LAST {
        ui.button(next, None, tr("Continue"), Kind::Primary, Act::Open(What::Welcome(step + 1)));
    } else {
        ui.button(next, None, tr("Start"), Kind::Primary, Act::Close);
    }
    if step > 0 {
        ui.button(foot.cut_right(100.0).inset(6.0, 0.0), None, tr("Back"), Kind::Quiet, Act::Open(What::Welcome(step - 1)));
    }
    if step < LAST {
        ui.button(foot.cut_right(90.0).inset(6.0, 0.0), None, "Skip", Kind::Quiet, Act::Close);
    }
}

fn hello(ui: &mut Ui, mut a: Rect) {
    let c = ui.c;
    mark(ui, rect(a.x, a.y, 44.0, 44.0));
    a.cut_top(62.0);
    ui.text(&tr("This is {}").replace("{}", smooth_core::APP), a.cut_top(36.0), 26.0, 600, c.text);
    a.cut_top(6.0);
    let h = ui.para(tr("A floating bar instead of the taskbar, and one pill in the middle that turns into whatever you need: music, search, notes, a timer."), a, 14.0, c.dim);
    a.cut_top(h + 20.0);
    for (gl, t) in [
        (g::KEYBOARD, tr("The Windows key opens Start and search")),
        (g::SHIELD, tr("No account, no tracking, everything stays on this PC")),
        (g::GLOBE, "Nothing goes online before you turn it on"),
        (g::RESTART, tr("Quit at any time and your taskbar comes back")),
    ] {
        let mut r = a.cut_top(32.0);
        ui.p.icon(gl, r.cut_left(20.0), 15.0, c.accent);
        r.cut_left(12.0);
        ui.text(t, r, 13.5, 400, c.text);
    }
    a.cut_top(18.0);
    if ui.st.loose {
        ui.para("Install copies this one file to your programs, so that it can start with Windows, and needs no admin rights. Or try it first: it stays as it is, and you can install it later under Settings, General.", a, 12.5, c.faint);
        return;
    }
    ui.para("A few short questions make it yours. Skip them and it follows Windows. You find them again under Settings, General.", a, 12.5, c.faint);
}

/// A line with a name on the left. Returns the place for what is chosen.
fn line(ui: &Ui, a: &mut Rect, name: &str) -> Rect {
    let mut r = a.cut_top(52.0).inset(0.0, 5.0);
    ui.text(name, r.cut_left(150.0), 13.5, 400, ui.c.text);
    r
}

fn yours(ui: &mut Ui, mut a: Rect) {
    let st = ui.st;
    head(ui, &mut a, "Make it yours", tr("You can change all of this later in settings."));
    let r = line(ui, &mut a, tr("What to call you"));
    ui.field(r.inset(0.0, 2.0), Field::Name, st.user.split(' ').next().unwrap_or(""), None, 13.0);
    let t = st.cfg.look.theme;
    let set = |t: Theme| Act::Set(Rc::new(move |c| c.look.theme = t));
    let r = line(ui, &mut a, tr("Theme"));
    ui.segments(
        r,
        &[(tr("Dark").into(), t == Theme::Dark, set(Theme::Dark)), (tr("Light").into(), t == Theme::Light, set(Theme::Light)), (tr("Like Windows").into(), t == Theme::Auto, set(Theme::Auto))],
    );
    let r = line(ui, &mut a, tr("Accent"));
    accents(ui, r);
    let e = st.cfg.bar.edge;
    let set = |e: Edge| Act::Set(Rc::new(move |c| c.bar.edge = e));
    let r = line(ui, &mut a, tr("Place on the screen"));
    ui.segments(r, &[(tr("Bottom").into(), e == Edge::Bottom, set(Edge::Bottom)), (tr("Top").into(), e == Edge::Top, set(Edge::Top))]);
    a.cut_top(8.0);
    ui.para("The name is only for the greeting. In the colours, A goes with your wallpaper and W is the one of Windows.", a, 12.5, ui.c.faint);
}

fn place(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, "Where are you?", "Taken from the region of Windows. Change what does not fit.");
    let u = st.cfg.weather.units;
    let set = |u: Units| Act::Set(Rc::new(move |c| c.weather.units = u));
    let r = line(ui, &mut a, tr("Temperature"));
    ui.segments(r, &[("°F".into(), u == Units::Fahrenheit, set(Units::Fahrenheit)), ("°C".into(), u == Units::Celsius, set(Units::Celsius))]);
    let m = st.cfg.general.week_starts_monday;
    let set = |m: bool| Act::Set(Rc::new(move |c| c.general.week_starts_monday = m));
    let r = line(ui, &mut a, "The week starts on");
    ui.segments(r, &[(capital(weekday(6)), !m, set(false)), (capital(weekday(0)), m, set(true))]);
    let k = st.cfg.general.clock;
    let set = |k: Clock| Act::Set(Rc::new(move |c| c.general.clock = k));
    let r = line(ui, &mut a, tr("Clock"));
    ui.segments(r, &[(tr("Automatic").into(), k == Clock::Auto, set(Clock::Auto)), (tr("12 h").into(), k == Clock::H12, set(Clock::H12)), (tr("24 h").into(), k == Clock::H24, set(Clock::H24))]);
    let mut r = line(ui, &mut a, tr("Weather"));
    if let Some(t) = &st.cfg.weather.town {
        ui.button(r.cut_right(100.0).inset(0.0, 4.0), None, tr("Remove"), Kind::Normal, Act::Set(Rc::new(|c| c.weather.town = None)));
        return ui.text(&t.name, r.inset(4.0, 0.0), 13.5, 600, c.text);
    }
    ui.field(r.inset(0.0, 2.0), Field::Town, tr("Search for a town"), Some(g::SEARCH), 13.0);
    if st.towns.is_empty() {
        a.cut_top(4.0);
        ui.para("Leave it empty for no weather. What you type here is sent to Open-Meteo, a free weather service without accounts, to find the place.", a, 12.5, c.faint);
    }
    for t in st.towns.iter().take((a.h / 34.0) as usize) {
        let r = a.cut_top(34.0).inset(0.0, 2.0);
        ui.p.fill(r, 10.0, c.card);
        ui.right(&t.region, rect(r.x + 180.0, r.y, r.w - 192.0, r.h), 12.0, 400, c.dim);
        ui.text(&t.name, rect(r.x + 12.0, r.y, 164.0, r.h), 13.0, 600, c.text);
        ui.spot(r, &t.name, 10.0, Act::Town(t.clone())).detail = t.region.clone();
    }
}

fn bar(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, "What goes on the bar?", "Less is lighter. Drag things along the bar to arrange them.");
    // The others need something to be set up first.
    let all: Vec<_> = Island::ALL.iter().copied().filter(|i| !i.fixed() && !matches!(i, Island::Tray | Island::Discord | Island::Github)).collect();
    for two in all.chunks(2) {
        for (i, r) in two.iter().copied().zip(a.cut_top(41.0).columns(2, 8.0)) {
            let r = r.inset(0.0, 2.5);
            ui.p.fill(r, 12.0, c.card);
            ui.text(island_name(i), rect(r.x + 13.0, r.y, r.w - 74.0, r.h), 13.0, 400, c.text);
            let on = st.cfg.bar.order.contains(&i);
            ui.toggle(r, 10.0, 12.0, on, island_name(i), Act::Set(Rc::new(move |c| if on { c.bar.order.retain(|x| *x != i) } else { c.bar.order.push(i) })));
        }
    }
    a.cut_top(6.0);
    ui.text("Apps that stay on the bar", a.cut_top(24.0), 12.5, 600, c.dim);
    // Those of the Windows taskbar too, also after they were taken off here.
    let pins = st.pins();
    let mut ids: Vec<&String> = pins.iter().chain(&st.taskbar_pins).collect();
    let mut seen = std::collections::HashSet::new();
    ids.retain(|i| seen.insert(i.as_str()));
    for row in ids.chunks((a.w / 46.0) as usize) {
        if a.h < 44.0 {
            break;
        }
        let mut line = a.cut_top(46.0);
        for id in row {
            let r = line.cut_left(46.0).center(42.0, 42.0);
            let on = pins.contains(id);
            ui.p.fill(r, 12.0, if on { c.raised } else { c.well });
            ui.picture(&IconRef::App(id.to_string()), if on { r.center(26.0, 26.0) } else { r.center(16.0, 16.0) });
            let name = st.app_name(id);
            let s = ui.spot(r, &name, 12.0, if on { Act::Unpin(id.to_string()) } else { Act::Pin(id.to_string()) });
            (s.role, s.tip) = (Role::Toggle(on), Some(name.clone()));
        }
    }
}

fn windows(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, tr("How deep should it go?"), tr("Everything here can be undone with one click."));
    let g = &st.cfg.general;
    type Row<'a> = (&'a str, &'a str, bool, Act);
    let rows: [Row; 3] = [
        (tr("Replace the taskbar"), tr("The Windows taskbar hides while this runs"), g.replace_taskbar, Act::Set(Rc::new(|c| c.general.replace_taskbar ^= true))),
        (tr("Windows key and Alt+Tab"), tr("Open Start and the window switcher from here"), g.win_key && g.alt_tab, {
            let on = !(g.win_key && g.alt_tab);
            Act::Set(Rc::new(move |c| (c.general.win_key, c.general.alt_tab) = (on, on)))
        }),
        (tr("Start with Windows"), tr("Be there right after signing in"), st.autostart, Act::Autostart(!st.autostart)),
    ];
    for (n, (t, s, on, act)) in rows.into_iter().enumerate() {
        let r = a.cut_top(64.0).inset(0.0, 4.0);
        ui.card(r);
        let pad = 16.0;
        let q = r.inset(pad, 0.0);
        ui.text(t, rect(q.x, q.y + 9.0, q.w - 60.0, 20.0), 13.5, 600, c.text);
        let s = if n == 2 && st.loose { "Needs the file to stay, so install it first" } else { s };
        ui.text(s, rect(q.x, q.y + 29.0, q.w - 60.0, 18.0), 12.0, 400, c.dim);
        if n == 2 && st.loose {
            let q = rect(r.right() - pad - 96.0, r.cy() - 16.0, 96.0, 32.0);
            ui.button(q, None, "Install", Kind::Normal, Act::Install).detail = t.into();
        } else {
            ui.toggle(r, pad, 16.0, on, t, act);
        }
    }
}

/// Everything here is off until somebody turns it on, and says whom it asks.
fn online(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    head(ui, &mut a, "What may go online?", "All of it is optional. The music player needs none of it.");
    let all = st.cfg.online();
    let ways: [(Act, &str); 4] = [
        (Act::Set(Rc::new(|c| c.general.updates ^= true)), ""),
        (Act::Open(What::Welcome(2)), if st.cfg.weather.town.is_some() { "Change" } else { tr("Choose") }),
        (Act::Open(What::Settings(Page::Discord)), "Set up"),
        (Act::Open(What::Settings(Page::Music)), "Set up"),
    ];
    for (o, (act, label)) in all.iter().zip(ways) {
        let r = a.cut_top(68.0).inset(0.0, 2.5);
        ui.card(r);
        let q = r.inset(16.0, 0.0);
        let w = q.w - 96.0;
        ui.text(o.name, rect(q.x, q.y + 5.0, w, 18.0), 13.5, 600, c.text);
        ui.text(o.what, rect(q.x, q.y + 23.0, w, 17.0), 12.0, 400, c.dim);
        ui.text(o.hosts, rect(q.x, q.y + 40.0, w, 17.0), 11.5, 400, c.faint);
        if label.is_empty() {
            ui.toggle(r, 16.0, 16.0, o.on, o.name, act);
        } else {
            ui.button(rect(q.right() - 84.0, q.cy() - 16.0, 84.0, 32.0), None, label, Kind::Normal, act).detail = o.name.into();
        }
    }
    a.cut_top(6.0);
    ui.para(
        "Whoever is asked sees your internet address, as every website does. Songs from your browser and mute keys for Discord stay on this PC: see Music and Discord in the settings.",
        a,
        12.0,
        c.faint,
    );
}
fn head(ui: &mut Ui, a: &mut Rect, title: &str, sub: &str) {
    ui.text(title, a.cut_top(36.0), 24.0, 600, ui.c.text);
    ui.text(sub, a.cut_top(24.0), 13.5, 400, ui.c.dim);
    a.cut_top(18.0);
}
/// The mark of the app: four drops around a point.
pub fn mark(ui: &Ui, r: Rect) {
    let c = ui.c;
    let (s, gap) = (r.w * 0.46, r.w * 0.08);
    for (i, col) in [c.accent, c.accent.mix(c.text, 0.55), c.accent.mix(c.text, 0.55), c.accent].into_iter().enumerate() {
        ui.p.fill(rect(r.x + (i % 2) as f32 * (s + gap), r.y + (i / 2) as f32 * (s + gap), s, s), s * 0.38, col);
    }
}
