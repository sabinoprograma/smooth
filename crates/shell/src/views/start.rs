//! Start and search are one panel: typing turns the first into the second.
use crate::state::*;
use crate::ui::*;
use smooth_core::i18n::tr;
use smooth_core::{rect, Rect};

const PAD: f32 = 18.0;
const COLS: usize = 6;
const TILE: f32 = 92.0;
pub const ROWS: usize = 7;
const ROW: f32 = 50.0;
/// The card next to the results: its picture, names and button, and a line for everything else that can be done.
const CARD: f32 = 198.0;
const LINE: f32 = 34.0;
pub(super) const PHONE_W: f32 = 286.0;
const PHONE_GAP: f32 = 16.0;

fn show_phone(st: &State) -> bool {
    st.cfg.search.phone_link && st.phone.is_some() && !searching(st)
}

/// What is pinned in Start: the user's choice, or else the taskbar's pins.
pub fn pinned(st: &State) -> Vec<String> {
    match &st.cfg.bar.start_pins {
        Some(p) => p.clone(),
        None => st.pins().to_vec(),
    }
}
/// The apps listed below the pins.
fn listed(st: &State) -> &[smooth_platform::apps::App] {
    if st.cfg.search.all_apps {
        &st.apps
    } else {
        &[]
    }
}
fn searching(st: &State) -> bool {
    !st.draft(Field::Search).trim().is_empty()
}

pub fn size(st: &State, ctx: Ctx) -> (f32, f32) {
    if searching(st) {
        let list = (st.results.len().min(ROWS) as f32 * ROW).max(CARD + 3.0 * LINE);
        // Enough for any of them, so that it stays as it is while going through the list.
        let list = st.results.iter().take(ROWS).map(|h| CARD + h.more.len() as f32 * LINE).fold(list, f32::max);
        return (800.0f32.min(ctx.w - 24.0), PAD + 48.0 + 12.0 + list + 12.0 + 20.0 + PAD);
    }
    let pins = pinned(st).len().div_ceil(COLS).clamp(1, 3) as f32;
    let recent = if st.cfg.search.recent { st.recent.len().min(6).div_ceil(2) as f32 } else { 0.0 };
    // Pins, recent files and the beginning of all apps, so that it is clear there is more below.
    let apps = if listed(st).is_empty() { 0.0 } else { 34.0 + 2.4 * TILE };
    let list = 30.0 + pins * TILE + if recent > 0.0 { 34.0 + recent * 48.0 } else { 0.0 } + apps;
    let w = if show_phone(st) { (640.0 + PHONE_GAP + PHONE_W).min(ctx.w - 24.0) } else { 640.0 };
    (w, (PAD + 48.0 + 12.0 + list + 10.0 + 40.0 + PAD).min(ctx.h - 24.0))
}

pub fn draw(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area().inset(PAD, PAD);
    if show_phone(st) {
        let side = a.cut_right(PHONE_W);
        let sep = a.cut_right(PHONE_GAP);
        ui.p.fill(rect(sep.cx(), a.y + 4.0, 1.0, a.h - 8.0), 0.0, c.line);
        if let Some(p) = &st.phone {
            phone_panel(ui, side, p);
        }
    }
    let top = a.cut_top(48.0);
    ui.field(top, Field::Search, tr("Search apps, files and the web"), Some(g::SEARCH), 15.0);
    a.cut_top(12.0);
    if searching(st) {
        return results(ui, a);
    }
    let mut foot = a.cut_bottom(40.0);
    a.cut_bottom(10.0);
    let list = 30.0
        + pinned(st).len().div_ceil(COLS).max(1) as f32 * TILE
        + if recent(st) > 0 { 34.0 + recent(st).div_ceil(2) as f32 * 48.0 } else { 0.0 }
        + if listed(st).is_empty() { 0.0 } else { 34.0 + listed(st).len().div_ceil(COLS) as f32 * TILE };
    ui.out.body = Some((a, list));

    let me = foot.cut_left(260.0);
    let pic = rect(me.x, me.cy() - 15.0, 30.0, 30.0);
    ui.p.fill(pic, 15.0, c.accent);
    let name = if st.user.is_empty() { &st.cfg.general.name } else { &st.user };
    let initial: String = name.chars().next().unwrap_or('S').to_uppercase().collect();
    ui.center(&initial, pic, 13.5, 600, c.on_accent);
    ui.text(name, rect(pic.right() + 10.0, me.y, me.w - 40.0, me.h), 13.0, 600, c.text);
    ui.spot(me.inset(-4.0, 1.0), tr("Account settings"), 16.0, Act::Url("ms-settings:yourinfo".into()));
    for (gl, l, act) in [
        // Behind a menu, so that no single click turns the computer off.
        (g::POWER, tr("Power"), Act::Open(What::Menu(Menu::Power))),
        (g::LOCK, tr("Lock"), Act::Session(Session::Lock)),
        (g::SETTINGS, tr("Windows settings"), Act::Url("ms-settings:".into())),
    ] {
        let b = foot.cut_right(40.0);
        ui.icon_button(b.center(36.0, 36.0), gl, l, act).tip = Some(l.into());
    }
}
fn recent(st: &State) -> usize {
    if st.cfg.search.recent {
        st.recent.len().min(6)
    } else {
        0
    }
}

fn tile(ui: &mut Ui, r: Rect, id: &str) {
    let name = ui.st.app_name(id);
    let q = r.inset(4.0, 3.0);
    ui.spot(q, &name, 16.0, Act::Launch(id.into())).alt = Act::Open(What::Menu(Menu::StartApp(id.into())));
    let key = ui.st.cfg.bar.icons.get(id).map_or(id, |s| s.as_str());
    ui.picture(&IconRef::App(key.into()), rect(q.cx() - 20.0, q.y + 12.0, 40.0, 40.0));
    ui.center(&name, rect(q.x + 5.0, q.bottom() - 28.0, q.w - 10.0, 20.0), 12.0, 400, ui.c.text);
}

pub fn body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    if searching(st) {
        return results_body(ui);
    }
    let mut a = ui.p.area();
    ui.text(tr("Pinned"), a.cut_top(30.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    let pins = pinned(st);
    if pins.is_empty() {
        ui.text(tr("Right-click an app to pin it here"), a.cut_top(TILE).inset(6.0, 0.0), 13.0, 400, c.faint);
    }
    for row in pins.chunks(COLS) {
        for (id, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, id);
        }
    }
    if recent(st) > 0 {
        ui.text(tr("Recent"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
        for row in st.recent[..recent(st)].chunks(2) {
            for ((name, path), mut r) in row.iter().zip(a.cut_top(48.0).columns(2, 6.0)) {
                r = r.inset(2.0, 2.0);
                ui.spot(r, name, 12.0, Act::Url(path.clone())).alt = Act::Open(What::Menu(Menu::File(path.clone())));
                r.cut_left(8.0);
                ui.picture(&IconRef::File(path.clone()), r.cut_left(28.0).center(26.0, 26.0));
                r.cut_left(10.0);
                ui.text(name, r, 12.5, 400, c.text);
            }
        }
    }
    // The list takes a moment after the start.
    if !listed(st).is_empty() {
        ui.text(tr("All apps"), a.cut_top(34.0).inset(6.0, 0.0), 13.0, 600, c.dim);
    }
    for row in listed(st).chunks(COLS) {
        for (app, r) in row.iter().zip(a.cut_top(TILE).columns(COLS, 0.0)) {
            tile(ui, r, &app.id);
        }
    }
}

fn results(ui: &mut Ui, mut a: Rect) {
    let (st, c) = (ui.st, ui.c);
    let mut foot = a.cut_bottom(20.0);
    if !st.results.is_empty() {
        let count = format!("{} / {}", st.selected + 1, st.results.len());
        let w = ui.p.measure(&count, 11.5, 400) + 4.0;
        ui.right(&count, foot.cut_right(w), 11.5, 400, c.faint);
    }
    for (key, what) in [("Enter", tr("Open")), ("Ctrl + Enter", tr("As administrator")), ("↑ ↓", tr("Choose")), ("Esc", tr("Close"))] {
        let w = ui.p.measure(key, 11.0, 600) + 12.0;
        let k = foot.cut_left(w);
        ui.p.fill(k, 6.0, c.track);
        ui.center(key, k, 11.0, 600, c.dim);
        foot.cut_left(7.0);
        let w = ui.p.measure(what, 11.5, 400) + 18.0;
        ui.text(what, foot.cut_left(w), 11.5, 400, c.faint);
    }
    a.cut_bottom(12.0);
    let mut side = a.cut_right(a.w * 0.4);
    a.cut_right(14.0);
    if st.results.is_empty() {
        ui.empty(a, g::SEARCH, tr("Nothing found"), st.draft(Field::Search));
        return;
    }
    ui.out.body = Some((a, st.results.len() as f32 * ROW));
    let Some(h) = st.results.get(st.selected) else { return };
    ui.card(side);
    side = side.inset(14.0, 16.0);
    let file = matches!(h.icon, IconRef::File(_));
    let pic = side.cut_top(if file { 76.0 } else { 62.0 });
    match &h.icon {
        IconRef::File(p) => ui.picture(&IconRef::File(format!("preview:{p}")), pic.center(110.0, 72.0)),
        i => ui.picture(i, pic.center(58.0, 58.0)),
    }
    side.cut_top(10.0);
    ui.center(&h.title, side.cut_top(24.0), 16.0, 600, c.text);
    ui.center(if h.sub.is_empty() { h.kind } else { &h.sub }, side.cut_top(20.0), 12.0, 400, c.dim);
    side.cut_top(12.0);
    ui.button(side.cut_top(36.0), None, tr("Open"), Kind::Primary, Act::Result(st.selected));
    for (gl, l, act) in &h.more {
        if side.h < LINE {
            break;
        }
        side.cut_top(2.0);
        let mut r = side.cut_top(32.0);
        let bad = *gl == g::DELETE;
        ui.spot(r, l, 10.0, act.clone());
        r.cut_left(10.0);
        ui.p.icon(*gl, r.cut_left(18.0), 14.0, if bad { c.bad } else { c.dim });
        r.cut_left(10.0);
        ui.text(l, r, 13.0, 400, if bad { c.bad } else { c.text });
    }
}

fn results_body(ui: &mut Ui) {
    let (st, c) = (ui.st, ui.c);
    let mut a = ui.p.area();
    for (i, h) in st.results.iter().enumerate() {
        let r = a.cut_top(ROW);
        let q = r.inset(2.0, 1.5);
        if i == st.selected {
            ui.out.ring = Some((q, 13.0));
        }
        let s = ui.spot(q, &format!("{}. {}", h.title, h.kind), 13.0, Act::Result(i));
        s.role = Role::Radio(i == st.selected);
        s.alt = match (&h.act, &h.icon) {
            (Act::Launch(id), _) => Act::Open(What::Menu(Menu::StartApp(id.clone()))),
            (_, IconRef::File(p)) => Act::Open(What::Menu(Menu::File(p.clone()))),
            _ => Act::None,
        };
        if !ui.p.sees(q) {
            continue;
        }
        let mut r = q.inset(10.0, 0.0);
        ui.picture(&h.icon, r.cut_left(30.0).center(28.0, 28.0));
        r.cut_left(12.0);
        let w = ui.p.measure(h.kind, 11.5, 400) + 4.0;
        ui.right(h.kind, r.cut_right(w), 11.5, 400, c.faint);
        r.cut_right(8.0);
        if h.sub.is_empty() {
            ui.text(&h.title, r, 13.5, 600, c.text);
        } else {
            ui.text(&h.title, rect(r.x, r.y + 5.0, r.w, 20.0), 13.5, 600, c.text);
            ui.text(&h.sub, rect(r.x, r.y + 24.0, r.w, 17.0), 11.5, 400, c.dim);
        }
    }
}

fn feature_glyph(title: &str) -> char {
    let lower = title.to_lowercase();
    if lower.contains("messag") || lower.contains("mensaj") {
        g::MESSAGE
    } else if lower.contains("call") || lower.contains("llamad") {
        g::CALL
    } else if lower.contains("photo") || lower.contains("foto") {
        g::PICTURE
    } else if lower.contains("file") || lower.contains("send") || lower.contains("archiv") {
        g::SEND
    } else {
        g::LINK
    }
}

fn sync_age(synced_at: i64) -> String {
    if synced_at <= 0 {
        return "LIVE".into();
    }
    let secs = (smooth_platform::util::now() - synced_at).max(0);
    if secs < 60 {
        format!("{secs}s")
    } else if secs < 3600 {
        format!("{}m", secs / 60)
    } else {
        format!("{}h", secs / 3600)
    }
}

pub(super) fn phone_panel(ui: &mut Ui, mut a: Rect, p: &smooth_core::phone::PhoneLink) {
    let c = ui.c;
    // Bottom launcher button
    let foot = a.cut_bottom(36.0);
    a.cut_bottom(10.0);
    ui.button(foot, Some(g::PHONE), "Open Phone Link", Kind::Normal, Act::Url(p.open_url.clone()));

    // Device telemetry HUD card
    let card = a.cut_top(122.0);
    ui.card(card);
    let mut inner = card.inset(12.0, 10.0);

    // Top status strip: ● LINK · ANDROID     SYNC 2m
    let mut hdr = inner.cut_top(18.0);
    let dot_col = if p.connected { c.good } else { c.bad };
    ui.p.circle(hdr.x + 4.0, hdr.cy(), 3.5, dot_col);
    hdr.cut_left(12.0);
    let os_tag = if p.os.is_empty() { "DEVICE" } else { &p.os };
    let status = if p.connected { format!("LINK · {os_tag}") } else { format!("OFFLINE · {os_tag}") };
    ui.text(&status, hdr, 10.5, 600, if p.connected { c.good } else { c.bad });
    let sync = format!("SYNC {}", sync_age(p.synced_at));
    let sw = ui.p.measure(&sync, 10.5, 600) + 2.0;
    ui.right(&sync, hdr.cut_right(sw), 10.5, 600, c.faint);

    inner.cut_top(6.0);
    // Main device row: battery ring + name + device id
    let mut mid = inner.cut_top(44.0);
    let ring_box = mid.cut_left(44.0);
    let bat_pct = p.battery.unwrap_or(0);
    let bat_frac = (bat_pct as f32 / 100.0).clamp(0.0, 1.0);
    let bat_col = if p.battery.is_none() {
        c.dim
    } else if bat_pct <= 20 {
        c.bad
    } else if bat_pct <= 40 {
        c.warn
    } else {
        c.good
    };
    ui.p.ring(ring_box.cx(), ring_box.cy(), 17.0, 3.0, bat_frac, bat_col, c.track);
    ui.p.icon(g::PHONE, ring_box, 14.0, c.text);
    mid.cut_left(10.0);
    let dev_name = if p.name.is_empty() { "Phone Link" } else { &p.name };
    ui.text(dev_name, mid.cut_top(22.0), 15.0, 600, c.text);
    let meta = match (p.short_id().is_empty(), p.battery) {
        (false, Some(b)) => format!("ID {}… · {}% BAT", p.short_id(), b),
        (false, None) => format!("ID {}…", p.short_id()),
        (true, Some(b)) => format!("{}% BAT", b),
        (true, None) => "Phone Link".into(),
    };
    ui.text(&meta, mid, 11.5, 400, c.dim);

    inner.cut_top(8.0);
    // 3 telemetry chips: BAT / BT / LINK
    let chips = inner.cut_top(24.0).columns(3, 6.0);
    let bt_text = match p.bluetooth {
        Some(true) => "BT ON",
        Some(false) => "BT OFF",
        None => "BT --",
    };
    let bt_col = if p.bluetooth == Some(true) { c.accent } else { c.dim };
    let bat_chip = p.battery.map_or_else(|| "BAT --".into(), |b| format!("BAT {b}%"));
    let link_chip = if p.connected { "LINK UP" } else { "LINK DN" };
    for (r, text, col) in [(chips[0], bat_chip.as_str(), bat_col), (chips[1], bt_text, bt_col), (chips[2], link_chip, dot_col)] {
        ui.p.fill(r, 8.0, c.track);
        ui.center(text, r, 10.5, 600, col);
    }

    a.cut_top(10.0);
    // Primary action: Mirror phone screen
    if !p.screen_url.is_empty() {
        ui.button(a.cut_top(34.0), Some(g::MIRROR), "Mirror screen", Kind::Primary, Act::Url(p.screen_url.clone()));
        a.cut_top(8.0);
    }

    // 2x2 quick actions grid (Messages, Calls, Photos, Send files)
    if !p.features.is_empty() {
        for pair in p.features.chunks(2).take(2) {
            let row = a.cut_top(34.0);
            let cols = row.columns(2, 6.0);
            for (feat, r) in pair.iter().zip(cols) {
                ui.p.fill(r, 10.0, c.card);
                ui.spot(r, &feat.title, 10.0, Act::Url(feat.url.clone()));
                let mut q = r.inset(10.0, 0.0);
                ui.p.icon(feature_glyph(&feat.title), q.cut_left(16.0), 13.0, c.accent);
                q.cut_left(7.0);
                ui.text(&feat.title, q, 12.0, 400, c.text);
            }
            a.cut_top(6.0);
        }
        a.cut_top(4.0);
    }

    // Activity / telemetry feed
    if a.h >= 72.0 {
        let mut head = a.cut_top(20.0);
        ui.text("RECENT TELEMETRY", head.inset(2.0, 0.0), 10.5, 600, c.dim);
        let count = format!("{}", p.recent.len());
        let cw = ui.p.measure(&count, 10.5, 600) + 10.0;
        let badge = head.cut_right(cw).center(cw, 16.0);
        ui.p.fill(badge, 6.0, c.track);
        ui.center(&count, badge, 10.0, 600, c.dim);
        a.cut_top(4.0);
        if p.recent.is_empty() {
            ui.text("No recent phone events", a.cut_top(24.0).inset(2.0, 0.0), 11.5, 400, c.faint);
        } else {
            for item in &p.recent {
                let row_h = if item.package.is_empty() { 46.0 } else { 60.0 };
                if a.h < row_h {
                    break;
                }
                let r = a.cut_top(row_h);
                ui.p.fill(r, 11.0, c.card);
                ui.spot(r, &item.app, 11.0, Act::Url(item.url.clone()));
                let mut q = r.inset(10.0, 6.0);
                let mut top_row = q.cut_top(17.0);
                let time_label = if !item.ago.is_empty() { item.ago.as_str() } else { item.sub.as_str() };
                if !time_label.is_empty() {
                    let tw = ui.p.measure(time_label, 10.5, 400).min(86.0) + 2.0;
                    ui.right(time_label, top_row.cut_right(tw), 10.5, 400, c.faint);
                    top_row.cut_right(6.0);
                }
                ui.text(&item.app, top_row, 12.5, 600, c.text);
                let body = if !item.preview.is_empty() { &item.preview } else { &item.sub };
                if !body.is_empty() {
                    ui.text(body, q.cut_top(16.0), 11.5, 400, c.dim);
                }
                if !item.package.is_empty() {
                    ui.text(&item.package, q.cut_top(15.0), 10.5, 400, c.accent.alpha(0.85));
                }
                a.cut_top(6.0);
            }
        }
    }
}
