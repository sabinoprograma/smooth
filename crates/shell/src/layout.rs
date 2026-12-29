//! Where the islands of one screen go.
use crate::state::State;
use crate::ui::Ctx;
use crate::views::bar;
use smooth_compose::painter::Shared;
use smooth_core::config::{Edge, Island};
use smooth_core::layout::{fit_apps, grow, row, Item, Placed};
use smooth_core::{rect, Rect};
use std::cmp::Ordering;

pub const GAP: f32 = 8.0;
pub const MARGIN: f32 = 8.0;
/// The strip kept free for the bar.
pub const STRIP: f32 = bar::PILL_H + MARGIN * 2.0 - 4.0;

pub fn margin(st: &State) -> f32 {
    if st.cfg.bar.compact { 3.0 } else { MARGIN }
}
pub fn gap(st: &State) -> f32 {
    if st.cfg.bar.compact { 5.0 } else { GAP }
}
pub fn strip(st: &State) -> f32 {
    if st.cfg.bar.edge.vertical() {
        return bar::v_width(st) + margin(st) * 2.0 - 1.0;
    }
    if st.cfg.bar.compact { bar::H + margin(st) * 2.0 - 1.0 } else { STRIP }
}

fn fit_tasks(st: &State, sh: &Shared, entries: &[bar::BarEntry], least: f32, room: f32) -> (usize, f32) {
    if !st.cfg.bar.window_titles || !entries.iter().any(|e| !e.windows.is_empty()) {
        return (fit_apps(entries.len(), bar::SLOT, least, room), 0.0);
    }
    let avail = (room - least).max(0.0);
    let max_w = st.cfg.bar.window_title_width.clamp(bar::LABEL_MIN_W, 300.0);
    let total_at = |w: f32| -> f32 { entries.iter().map(|e| bar::entry_slot_width(st, sh, e, w)).sum() };
    if total_at(max_w) <= avail {
        return (entries.len(), max_w);
    }
    if total_at(bar::LABEL_MIN_W) <= avail {
        // Binary-search the largest label width that fits all entries smoothly.
        let (mut lo, mut hi) = (bar::LABEL_MIN_W, max_w);
        for _ in 0..10 {
            let mid = (lo + hi) * 0.5;
            if total_at(mid) <= avail {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        return (entries.len(), lo.floor());
    }
    // Even at minimum label width not all entries fit: reserve one SLOT for the overflow button.
    let budget = (avail - bar::SLOT).max(0.0);
    let mut used = 0.0;
    let mut count = 0;
    for e in entries {
        let w = bar::entry_slot_width(st, sh, e, bar::LABEL_MIN_W);
        if used + w > budget {
            break;
        }
        used += w;
        count += 1;
    }
    (count, bar::LABEL_MIN_W)
}

/// Vertical layout along `Edge::Left` or `Edge::Right` (Hyprland / Waybar style).
fn islands_v(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    let m = margin(st);
    let g = gap(st);
    let bar_w = bar::v_width(st);
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order
        .iter()
        .map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).1 } })
        .collect();
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    let entries = bar::bar_entries(st, ctx.monitor);
    let n = entries.len();
    ctx.label_w = 0.0;
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + g).sum();
        let room = ctx.h - m * 2.0 - others;
        // Dynamically tighten vertical slot height when space gets tight before overflowing apps.
        let needed = if n > 0 { ((room - 10.0) / (n + 1) as f32).floor() } else { bar::V_SLOT };
        let slot = needed.clamp(bar::V_SLOT_MIN, bar::V_SLOT);
        let least = 10.0 + slot;
        ctx.label_w = slot;
        ctx.apps = fit_apps(n, slot, least, room);
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).1;
    }

    let corner_sd = items.pop_if(|i| i.kind == Island::ShowDesktop);
    let pinned_status = if st.cfg.bar.pin_clock_right {
        items.iter().position(|i| i.kind == Island::Status).map(|idx| items.remove(idx))
    } else {
        None
    };
    let mut bottom_edge = ctx.h - m;
    let mut bottom_pinned: Vec<Placed<Island>> = vec![];
    if let Some(sd) = corner_sd {
        let y = (bottom_edge - sd.w).floor();
        bottom_pinned.push(Placed { kind: sd.kind, x: y, w: sd.w });
        bottom_edge = y - g;
    }
    if let Some(st_item) = pinned_status {
        let y = (bottom_edge - st_item.w).floor();
        bottom_pinned.insert(0, Placed { kind: st_item.kind, x: y, w: st_item.w });
    }

    let mut placed = row(&items, ctx.h, g);
    if let Some(first_bot) = bottom_pinned.first().copied() {
        if let (Some(first), Some(last)) = (placed.first(), placed.last()) {
            let overlap = last.x + last.w + g - first_bot.x;
            if overlap > 0.0 && first.x - overlap >= m {
                for p in &mut placed {
                    p.x = (p.x - overlap).floor();
                }
            }
        }
        let room = placed.last().is_none_or(|p| p.x + p.w + g <= first_bot.x);
        if !room {
            for bp in bottom_pinned.drain(..) {
                items.push(Item { kind: bp.kind, w: bp.w });
            }
            placed = row(&items, ctx.h, g);
        }
    }
    if let Some((i, s)) = grown {
        if bottom_pinned.iter().any(|p| p.kind == i) {
            placed.extend(bottom_pinned.drain(..));
            placed = grow(&placed, i, s.1, 1.0, ctx.h, g, m);
        } else {
            let at = order.iter().position(|o| *o == i).unwrap_or(mid);
            let hold = match at.cmp(&mid) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            };
            placed = grow(&placed, i, s.1, hold, ctx.h, g, m);
        }
    }
    for bp in bottom_pinned {
        if placed.last().is_none_or(|p| p.x + p.w + g <= bp.x) {
            placed.push(bp);
        }
    }
    let left = st.cfg.bar.edge == Edge::Left;
    let place = |p: Placed<Island>| {
        let w = match grown {
            Some((i, s)) if i == p.kind => s.0,
            _ => bar_w,
        };
        let x = if left { m } else { ctx.w - m - w };
        (p.kind, rect(x, p.x, w, p.w))
    };
    placed.into_iter().map(place).collect()
}

/// Places in units of the interface, on a screen of `w`×`h` such units. Fills in `ctx.apps` and `ctx.label_w`.
/// `grown`: an island that has turned into a panel of that size; the others make room for it.
pub fn islands(st: &State, sh: &Shared, ctx: &mut Ctx, grown: Option<(Island, (f32, f32))>) -> Vec<(Island, Rect)> {
    if st.cfg.bar.edge.vertical() {
        return islands_v(st, sh, ctx, grown);
    }
    let m = margin(st);
    let g = gap(st);
    let pill_h = bar::pill_rest(st);
    let order = &st.cfg.bar.order;
    let mid = order.iter().position(|i| *i == Island::Pill).unwrap_or(0);
    let mut items: Vec<_> = order.iter().map(|i| Item { kind: *i, w: if *i == Island::Apps { 0.0 } else { bar::size(st, sh, *ctx, *i).0 } }).collect();
    // Keep the user's position in the order even when all favourite apps are closed.
    items.retain(|i| i.kind != Island::Tray || i.w > 0.0);
    // The apps take what the others leave.
    let tasks = bar::bar_entries(st, ctx.monitor);
    let n = tasks.len();
    loop {
        let others: f32 = items.iter().filter(|i| i.kind != Island::Apps).map(|i| i.w + g).sum();
        let (least, room) = (10.0 + bar::SLOT, ctx.w - m * 2.0 - others);
        let (fit, label_w) = fit_tasks(st, sh, &tasks, least, room);
        ctx.apps = fit;
        ctx.label_w = label_w;
        if ctx.apps >= n.min(4) && room >= least {
            break;
        }
        // Too tight: apps matter more than the widgets, and those furthest from the pill go first.
        let far = |i: &Item<Island>| order.iter().position(|o| *o == i.kind).unwrap_or(mid).abs_diff(mid);
        let Some(out) = items.iter().filter(|i| !i.kind.fixed()).max_by_key(|i| far(i)).map(|i| i.kind) else { break };
        items.retain(|i| i.kind != out);
    }
    for i in items.iter_mut().filter(|i| i.kind == Island::Apps) {
        i.w = bar::size(st, sh, *ctx, Island::Apps).0;
    }
    // At the end of the row, the button for the desktop goes to the corner, where Windows has its own.
    // When `pin_clock_right` is enabled, Status (clock/weather/quick settings) is also anchored to the right edge.
    let corner_sd = items.pop_if(|i| i.kind == Island::ShowDesktop);
    let pinned_status = if st.cfg.bar.pin_clock_right {
        items.iter().position(|i| i.kind == Island::Status).map(|idx| items.remove(idx))
    } else {
        None
    };
    let mut right_edge = ctx.w - m;
    let mut right_pinned: Vec<Placed<Island>> = vec![];
    if let Some(sd) = corner_sd {
        let x = (right_edge - sd.w).floor();
        right_pinned.push(Placed { kind: sd.kind, x, w: sd.w });
        right_edge = x - g;
    }
    if let Some(st_item) = pinned_status {
        let x = (right_edge - st_item.w).floor();
        right_pinned.insert(0, Placed { kind: st_item.kind, x, w: st_item.w });
    }

    let mut placed = row(&items, ctx.w, g);
    if let Some(first_right) = right_pinned.first().copied() {
        // If the centered row overlaps the right-pinned islands, nudge it left if there is room on the left.
        if let (Some(first), Some(last)) = (placed.first(), placed.last()) {
            let overlap = last.x + last.w + g - first_right.x;
            if overlap > 0.0 && first.x - overlap >= m {
                for p in &mut placed {
                    p.x = (p.x - overlap).floor();
                }
            }
        }
        let room = placed.last().is_none_or(|p| p.x + p.w + g <= first_right.x);
        if !room {
            // Not enough space to keep them pinned apart: put them back in the regular row.
            for rp in right_pinned.drain(..) {
                items.push(Item { kind: rp.kind, w: rp.w });
            }
            placed = row(&items, ctx.w, g);
        }
    }
    if let Some((i, s)) = grown {
        if right_pinned.iter().any(|p| p.kind == i) {
            // Growing a right-pinned island (e.g. Quick Settings from Status): merge and grow anchored right.
            placed.extend(right_pinned.drain(..));
            placed = grow(&placed, i, s.0, 1.0, ctx.w, g, m);
        } else {
            // A panel stays over its island, and one from the side opens away from the pill.
            let at = order.iter().position(|o| *o == i).unwrap_or(mid);
            let hold = match at.cmp(&mid) {
                Ordering::Less => 1.0,
                Ordering::Equal => 0.5,
                Ordering::Greater => 0.0,
            };
            placed = grow(&placed, i, s.0, hold, ctx.w, g, m);
        }
    }
    // Like everything next to a panel, right-pinned islands leave when there is no room for both.
    for rp in right_pinned {
        if placed.last().is_none_or(|p| p.x + p.w + g <= rp.x) {
            placed.push(rp);
        }
    }
    let bottom = st.cfg.bar.edge == Edge::Bottom;
    let line = if bottom { ctx.h - m - pill_h / 2.0 } else { m + pill_h / 2.0 };
    let place = |p: Placed<Island>| {
        let rest = if p.kind == Island::Pill { pill_h } else { bar::H };
        let h = match grown {
            Some((i, s)) if i == p.kind => s.1,
            _ if p.kind == Island::Pill => bar::pill_height(st),
            _ => bar::H,
        };
        // Panels grow away from the edge.
        (p.kind, rect(p.x, if bottom { line + rest / 2.0 - h } else { line - rest / 2.0 }, p.w, h))
    };
    placed.into_iter().map(place).collect()
}

/// Keep the whole row clear, even when a notification makes the pill taller.
pub fn popover(st: &State, ctx: Ctx, from: Rect, size: (f32, f32)) -> Rect {
    let m = margin(st);
    let gap = if st.cfg.bar.magnify { 16.0 } else { 10.0 };
    if st.cfg.bar.edge.vertical() {
        let inset = m + bar::v_width(st) + gap;
        let w = size.0.min((ctx.w - inset - m).max(1.0));
        let h = size.1.min((ctx.h - 2.0 * m).max(1.0));
        let x = if st.cfg.bar.edge == Edge::Left { inset } else { ctx.w - inset - w };
        let y = (from.cy() - h / 2.0).clamp(m, (ctx.h - h - m).max(m));
        return rect(x, y, w, h);
    }
    let inset = m + bar::pill_height(st) + gap;
    let w = size.0.min((ctx.w - 2.0 * m).max(1.0));
    let h = size.1.min((ctx.h - inset - m).max(1.0));
    let x = (from.cx() - w / 2.0).clamp(m, (ctx.w - w - m).max(m));
    let y = if st.cfg.bar.edge == Edge::Bottom { ctx.h - inset - h } else { inset };
    rect(x, y, w, h)
}

/// A panel of size `s` that floats next to `from`, away from the edge.
pub fn above(st: &State, ctx: Ctx, from: Rect, s: (f32, f32), gap: f32) -> Rect {
    let m = margin(st);
    if st.cfg.bar.edge.vertical() {
        let bw = bar::v_width(st);
        let y = (from.cy() - s.1 / 2.0).clamp(m, (ctx.h - s.1 - m).max(m));
        let right = ctx.w - m - bw;
        let x = if st.cfg.bar.edge == Edge::Left {
            from.right().max(m + bw - 3.0) + gap
        } else {
            from.x.min(right + 3.0) - gap - s.0
        };
        return rect(x.clamp(m, (ctx.w - s.0 - m).max(m)), y, s.0, s.1);
    }
    let pill_h = bar::pill_rest(st);
    let x = (from.cx() - s.0 / 2.0).clamp(m, (ctx.w - s.0 - m).max(m));
    let bottom = ctx.h - m - pill_h;
    let y = if st.cfg.bar.edge == Edge::Bottom { from.y.min(bottom + 3.0) - gap - s.1 } else { from.bottom().max(m + pill_h - 3.0) + gap };
    rect(x, y.clamp(m, (ctx.h - s.1 - m).max(m)), s.0, s.1)
}
/// A menu at a point: beside the pointer, or next to the bar, never off the screen.
pub fn at(st: &State, ctx: Ctx, x: f32, y: f32, s: (f32, f32)) -> Rect {
    let m = margin(st);
    let stp = strip(st);
    match st.cfg.bar.edge {
        Edge::Left if x < stp => return above(st, ctx, rect(stp, y, 0.0, 0.0), s, 4.0),
        Edge::Right if x > ctx.w - stp => return above(st, ctx, rect(ctx.w - stp, y, 0.0, 0.0), s, 4.0),
        Edge::Bottom if y > ctx.h - stp => return above(st, ctx, rect(x, ctx.h - stp, 0.0, 0.0), s, 4.0),
        Edge::Top if y < stp => return above(st, ctx, rect(x, stp, 0.0, 0.0), s, 4.0),
        _ => {}
    }
    let top = if y + s.1 > ctx.h - m { y - s.1 } else { y };
    rect(x.clamp(m, (ctx.w - s.0 - m).max(m)), top.clamp(m, (ctx.h - s.1 - m).max(m)), s.0, s.1)
}
pub fn middle(ctx: Ctx, s: (f32, f32)) -> Rect {
    rect(((ctx.w - s.0) / 2.0).round(), ((ctx.h - s.1) / 2.0 - 12.0).max(MARGIN).round(), s.0, s.1)
}

#[cfg(test)]
mod tests {
    use super::*;
    use smooth_compose::Gfx;
    fn screen(w: f32, h: f32) -> (Ctx, State) {
        let look = smooth_platform::util::SystemLook { dark: true, transparency: true, animations: true, h24: true, language: "en", accent: None };
        (Ctx { apps: 0, label_w: 0.0, monitor: 0, w, h }, State::new(Default::default(), look))
    }
    fn shared() -> Shared {
        Gfx::fonts().unwrap()
    }
    #[test]
    fn tray_only_takes_space_for_visible_pins() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1920.0, 1080.0);
        let original = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.toggle_tray_pin("app:chat:1");
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        let mut icon = smooth_platform::tray::Icon::default();
        icon.pin_key = "app:chat:1".into();
        icon.image = Some(smooth_platform::image::Pixels { w: 1, h: 1, bgra: vec![255; 4] }.into());
        st.tray.push(icon);
        let shown = islands(&st, &sh, &mut ctx, None);
        assert!(shown.iter().any(|(i, r)| *i == Island::Tray && r.w > 0.0));
        st.tray[0].hidden = true;
        assert_eq!(islands(&st, &sh, &mut ctx, None), original);
        st.tray[0].hidden = false;
        assert_eq!(islands(&st, &sh, &mut ctx, None), shown);
        for i in 2..=30 {
            let mut other = st.tray[0].clone();
            other.pin_key = format!("app:chat:{i}");
            st.cfg.bar.toggle_tray_pin(&other.pin_key);
            st.tray.push(other);
        }
        let width = bar::size(&st, &sh, ctx, Island::Tray).0;
        assert!(width > 42.0 && width <= ctx.w * 0.7);
    }

    #[test]
    fn neighbours_make_room_for_an_open_panel() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (2560.0, 1440.0), (1366.0, 768.0), (1080.0, 1920.0)] {
            for grown in [None, Some((Island::Pill, (456.0, 700.0))), Some((Island::Status, (384.0, 500.0)))] {
                let (mut ctx, st) = screen(w, h);
                let v = islands(&st, &sh, &mut ctx, grown);
                assert!(v.iter().any(|i| i.0 == Island::Pill));
                if let Some((i, s)) = grown {
                    let r = v.iter().find(|x| x.0 == i).unwrap().1;
                    assert_eq!((r.w, r.h), s);
                }
                for (i, r) in &v {
                    assert!(r.x >= 0.0 && r.right() <= w && r.y >= 0.0 && r.bottom() <= h, "{i:?} {r:?} on {w}x{h}");
                }
            }
        }
    }
    #[test]
    fn popovers_clear_the_bar_on_both_edges() {
        let sh = shared();
        for (w, h) in [(1920.0, 1080.0), (1366.0, 768.0), (800.0, 600.0), (540.0, 960.0)] {
            let (mut ctx, mut st) = screen(w, h);
            for edge in [Edge::Bottom, Edge::Top, Edge::Left, Edge::Right] {
                st.cfg.bar.edge = edge;
                let row = islands(&st, &sh, &mut ctx, None);
                for (_, from) in &row {
                    for size in [(640.0, 740.0), (800.0, 478.0), (384.0, 500.0)] {
                        let r = popover(&st, ctx, *from, size);
                        assert!(r.x >= MARGIN && r.right() <= w - MARGIN && r.y >= MARGIN && r.bottom() <= h - MARGIN, "{r:?} on {w}x{h}");
                        for (_, island) in &row {
                            match edge {
                                Edge::Bottom => assert!(r.bottom() + 10.0 <= island.y),
                                Edge::Top => assert!(r.y >= island.bottom() + 10.0),
                                Edge::Left => assert!(r.x >= island.right() + 10.0),
                                Edge::Right => assert!(r.right() + 10.0 <= island.x),
                            }
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn start_and_search_share_an_anchor() {
        let (ctx, mut st) = screen(1920.0, 1080.0);
        st.cfg.bar.magnify = false;
        let button = rect(902.0, 1033.0, 36.0, 32.0);
        for size in [(640.0, 615.0), (800.0, 478.0)] {
            let r = popover(&st, ctx, button, size);
            assert_eq!((r.w, r.h), size);
            assert_eq!(r.cx(), button.cx());
            assert_eq!(r.bottom(), ctx.h - MARGIN - bar::PILL_H - 10.0);
        }
    }
    #[test]
    fn the_button_for_the_desktop_goes_to_the_corner() {
        let sh = shared();
        let (mut ctx, mut st) = screen(1536.4, 864.0);
        let before = islands(&st, &sh, &mut ctx, None);
        st.cfg.bar.order.push(Island::ShowDesktop);
        let mut after = islands(&st, &sh, &mut ctx, None);
        let (i, r) = after.pop().unwrap();
        assert_eq!((i, r.w, r.h), (Island::ShowDesktop, bar::H, bar::H));
        assert!((ctx.w - MARGIN - 1.0..=ctx.w - MARGIN).contains(&r.right()));
        assert_eq!(after, before, "the others do not make room for it");
        // It gives way to a panel that needs its place.
        for (w, stays) in [(300.0, true), (1500.0, false)] {
            let v = islands(&st, &sh, &mut ctx, Some((Island::Pill, (w, 500.0))));
            assert_eq!(v.iter().any(|(i, _)| *i == Island::ShowDesktop), stays);
        }
        // Anywhere else, and without room to stand apart, it is one of the row.
        st.cfg.bar.order.rotate_right(1);
        let v = islands(&st, &sh, &mut ctx, None);
        assert_eq!((v[0].0, v[0].1.right() + GAP), (Island::ShowDesktop, v[1].1.x));
        st.cfg.bar.order.rotate_left(1);
        let w = before.last().unwrap().1.right() - before[0].1.x + 2.0 * MARGIN + GAP + bar::H;
        let v = islands(&st, &sh, &mut screen(w, 864.0).0, None);
        assert_eq!(v[v.len() - 2].1.right() + GAP, v[v.len() - 1].1.x);
    }
    #[test]
    fn a_full_bar_gives_up_widgets_before_apps() {
        let sh = shared();
        let mut st = screen(0.0, 0.0).1;
        // One that may stand apart from the row has a test of its own.
        st.cfg.bar.order = Island::ALL.iter().copied().filter(|i| *i != Island::ShowDesktop).collect();
        for w in [1920.0, 1366.0, 1080.0, 800.0] {
            let mut ctx = screen(w, 900.0).0;
            let v = islands(&st, &sh, &mut ctx, None);
            for must in [Island::Pill, Island::Status, Island::Apps] {
                assert!(v.iter().any(|i| i.0 == must), "{must:?} on {w}");
            }
            let (first, last) = (v[0].1, v[v.len() - 1].1);
            assert!(first.x >= MARGIN && (first.x - (w - last.right())).abs() <= 1.0, "{first:?} {last:?} on {w}");
        }
    }
    #[test]
    fn panels_and_menus_stay_on_the_screen() {
        let (ctx, st) = screen(1366.0, 768.0);
        for x in [0.0, 700.0, 1366.0] {
            let r = above(&st, ctx, rect(x, 720.0, 40.0, 40.0), (400.0, 600.0), 10.0);
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.y >= MARGIN && r.bottom() < 720.0);
            let r = at(&st, ctx, x, 767.0, (200.0, 300.0));
            assert!(r.x >= MARGIN && r.right() <= ctx.w - MARGIN && r.bottom() <= ctx.h);
        }
    }
}
