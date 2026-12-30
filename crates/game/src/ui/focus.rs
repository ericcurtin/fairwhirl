// SPDX-License-Identifier: Apache-2.0
//! The selection for controllers and the keyboard. It names a button and remembers its place,
//! and is looked up again after every layout, so it survives whatever a page does.

use super::{Desk, Places, Tap, Tapped, hud::OverRoot, kit::*};
use crate::{
    app::{Act, Hud, Play, Screen, Stage},
    pad::Pads,
    play::input::Busy,
};
use bevy::{
    camera::visibility::VisibilitySystems,
    ecs::system::SystemParam,
    input::keyboard::Key,
    platform::collections::HashMap,
    prelude::*,
    ui::{ComputedNode, UiSystems},
};

/// Where the selection is and how it moves.
#[derive(Resource, Default)]
pub struct Focus {
    pub on: bool,
    pub tap: Option<Tap>,
    /// The button itself, as long as the page stands.
    pub button: Option<Entity>,
    /// No button but a list of things to read, by its name.
    pub reads: Option<&'static str>,
    /// The way back to a page finds the button that led away from it.
    pub back: bool,
    /// Seconds that the button still looks pressed.
    pub push: f32,
    pub can: Can,
    at: Vec2,
    page: Option<(Screen, bool)>,
    homes: HashMap<Screen, Tap>,
    moves: Again,
    erase: Again,
}

/// What the buttons of a controller would do here.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Can {
    pub change: bool,
    pub tabs: bool,
    pub panes: bool,
    pub scroll: bool,
}

/// Something held: once, then after a while again and again.
#[derive(Default)]
struct Again {
    what: IVec2,
    left: f32,
}

impl Again {
    fn tick(&mut self, what: IVec2, dt: f32, each: f32) -> bool {
        if what == IVec2::ZERO {
            *self = default();
            return false;
        }
        let new = what != self.what;
        self.left = if new { 0.38 } else { self.left - dt };
        self.what = what;
        if !new && self.left <= 0.0 {
            self.left = each;
            return true;
        }
        new
    }
}

/// One place for the selection.
#[derive(Clone, Debug)]
pub struct Item {
    pub e: Entity,
    pub tap: Tap,
    down: Option<Tap>,
    pub area: Rect,
    /// For somebody outside of its list: at the edge of it, if it is scrolled away.
    place: Rect,
    pub list: Option<Entity>,
    pane: Option<Entity>,
    tab: bool,
    begin: bool,
    first: bool,
    /// In view, not scrolled away.
    seen: bool,
}

impl Item {
    /// Left and right change its value.
    pub fn dial(&self) -> bool {
        self.down.is_some()
    }
    #[cfg(test)]
    pub fn seen(&self) -> bool {
        self.seen
    }
    fn main(&self) -> bool {
        self.begin && !self.tab
    }
}

struct List {
    e: Entity,
    name: &'static str,
    area: Rect,
    y: f32,
    most: f32,
    /// Pixels to units of the interface.
    k: f32,
}

impl List {
    fn room(&self, down: f32) -> f32 {
        if down > 0.0 { self.most - self.y } else { self.y }
    }
}

type Spot = (
    Entity,
    Option<&'static Press>,
    Option<&'static Dial>,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    Has<Begin>,
    Has<Lead>,
);
type Scrolls = (
    Entity,
    &'static Scroll,
    &'static ComputedNode,
    &'static UiGlobalTransform,
    &'static InheritedVisibility,
    &'static mut ScrollPosition,
);

/// Everything on the page that can be chosen.
#[derive(SystemParam)]
pub struct Board<'w, 's> {
    spots: Query<'w, 's, Spot, (Or<(With<Press>, With<Dial>)>, Without<Part>)>,
    lists: Query<'w, 's, Scrolls>,
    tabs: Query<'w, 's, &'static Tabs>,
    panes: Query<'w, 's, (), With<Solid>>,
    tops: Query<'w, 's, (), With<Top>>,
    parents: Query<'w, 's, &'static ChildOf>,
}

impl Board<'_, '_> {
    pub fn items(&self) -> Vec<Item> {
        let mut out = Vec::new();
        for (e, press, dial, n, g, seen, begin, first) in &self.spots {
            let Some(tap) = dial.map(|d| d.up).or(press.map(|p| p.tap)) else { continue };
            if !seen.get() || n.size.x < 1.0 || tap == Tap::Spin {
                continue;
            }
            let (mut list, mut pane, mut tab, mut top) = (None, None, false, false);
            for a in self.parents.iter_ancestors(e) {
                list = list.or_else(|| self.lists.contains(a).then_some(a));
                pane = pane.or_else(|| self.panes.contains(a).then_some(a));
                tab |= self.tabs.contains(a);
                top |= self.tops.contains(a);
            }
            if !top {
                continue;
            }
            let area = Rect::from_center_size(g.translation, n.size);
            let window = list.and_then(|l| self.lists.get(l).ok()).map(|l| Rect::from_center_size(l.3.translation, l.2.size));
            let seen = window.is_none_or(|w| w.intersect(area).height() > area.height().min(w.height()) * 0.6);
            let place = window.filter(|_| !seen).map_or(area, |w| {
                let h = area.half_size().min(w.half_size());
                Rect::from_center_half_size(area.center().clamp(w.min + h, w.max - h), h)
            });
            out.push(Item { e, tap, down: dial.map(|d| d.down), area, place, list, pane, tab, begin, first, seen });
        }
        // The order of entities says nothing, reading order does.
        out.sort_by(|a, b| {
            let (p, q) = (a.area.center(), b.area.center());
            p.y.round().total_cmp(&q.y.round()).then(p.x.total_cmp(&q.x)).then(a.e.cmp(&b.e))
        });
        out
    }

    fn lists(&self) -> Vec<List> {
        let all = self.lists.iter().filter(|l| l.4.get() && self.parents.iter_ancestors(l.0).any(|a| self.tops.contains(a)));
        all.map(|(e, name, n, g, _, s)| {
            let most = ((n.content_size.y - n.size.y) * n.inverse_scale_factor).max(0.0);
            let (area, k) = (Rect::from_center_size(g.translation, n.size), n.inverse_scale_factor);
            List { e, name: name.0, area, y: s.y.min(most), most, k }
        })
        .collect()
    }

    fn scroll(&mut self, l: &mut List, to: f32, places: &mut Places) {
        l.y = to.clamp(0.0, l.most);
        if let Ok(mut s) = self.lists.get_mut(l.e) {
            s.5.y = l.y;
            places.0.insert(l.name, l.y);
        }
    }

    /// Brings an item into view, and with the first and the last one whatever stands beyond them.
    fn show(&mut self, x: &Item, items: &[Item], places: &mut Places) {
        let Some(mut l) = self.lists().into_iter().find(|l| Some(l.e) == x.list) else { return };
        let edge = 22.0 / l.k;
        let (up, down) = (l.area.min.y + edge - x.area.min.y, x.area.max.y + edge - l.area.max.y);
        let mut to = l.y - up.max(0.0) * l.k + if up > 0.0 { 0.0 } else { down.max(0.0) * l.k };
        let own = || items.iter().filter(|o| o.list == x.list);
        // Where it would be with the list at either end.
        let (top, end) = (x.area.max.y + l.y / l.k, x.area.min.y - (l.most - l.y) / l.k);
        if own().all(|o| o.area.center().y > x.area.min.y - 1.0) && top + edge < l.area.max.y {
            to = 0.0;
        } else if own().all(|o| o.area.center().y < x.area.max.y + 1.0) && end - edge > l.area.min.y {
            to = l.most;
        }
        if (to - l.y).abs() > 0.5 {
            self.scroll(&mut l, to, places);
        }
    }
}

/// How far `x` is from `now` when going in the direction `d`, if it lies there at all.
fn way(now: Rect, x: Rect, d: Vec2) -> Option<f32> {
    let (v, a, b) = (x.center() - now.center(), now.half_size(), x.half_size());
    let (on, side) = (d.abs(), d.perp().abs());
    let ahead = v.dot(d);
    // Something wide above or below is not beside it.
    if ahead < 4.0 || ahead < a.dot(on) * 0.6 - 4.0 || ahead < b.dot(on) - 4.0 {
        return None;
    }
    let gap = (ahead - (a + b).dot(on)).max(0.0);
    let off = (v.dot(side).abs() - (a + b).dot(side)).max(0.0);
    Some(gap + off * 2.6 + v.dot(side).abs() * 0.12 + ahead * 0.05)
}

/// The next item in a direction: first in the same list, then elsewhere. Beside a button at the top is the next one
/// at the top, not a list below that reaches further.
pub fn next(items: &[Item], now: Rect, list: Option<Entity>, me: Option<Entity>, d: Vec2) -> Option<&Item> {
    let best = |own: bool| {
        items
            .iter()
            .filter(|x| Some(x.e) != me && (list.is_some() && x.list == list) == own)
            .filter_map(|x| {
                let far = way(now, if own { x.area } else { x.place }, d)?;
                Some((x, far + if own || x.seen { 0.0 } else { 60.0 }))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map(|x| x.0)
    };
    let level = |x: &&Item| x.list.is_none() && x.place.min.y < now.max.y && x.place.max.y > now.min.y;
    let beside = || {
        let all = items.iter().filter(|x| Some(x.e) != me).filter(level);
        all.filter_map(|x| Some((x, way(now, x.place, d)?))).min_by(|a, b| a.1.total_cmp(&b.1)).map(|x| x.0)
    };
    best(true).or_else(|| if list.is_none() && d.x != 0.0 { beside() } else { None }).or_else(|| best(false))
}

/// Where the selection starts on a page: a button, or a list to read.
fn start<'a>(items: &'a [Item], lists: &[List], pad: bool) -> (Option<&'a Item>, Option<&'static str>) {
    let find = |f: &dyn Fn(&Item) -> bool| items.iter().find(|x| x.seen && f(x));
    let main = find(&|x| pad && x.first).or_else(|| find(&Item::main));
    if main.is_some() || !items.iter().any(|x| x.tab) {
        return (
            main.or_else(|| find(&|x| x.tap != Tap::Quit && x.tap != Tap::Back)).or_else(|| find(&|x| x.tap != Tap::Quit)),
            None,
        );
    }
    if let Some(x) = find(&|x| x.list.is_some()) {
        return (Some(x), None);
    }
    let long = lists.iter().find(|l| l.most > 8.0).map(|l| l.name);
    if long.is_some() { (None, long) } else { (find(&|x| x.begin), None) }
}

fn nearest<'a>(items: impl Iterator<Item = &'a Item>, at: Vec2) -> Option<&'a Item> {
    let far = |x: &Item| (at - at.clamp(x.area.min, x.area.max)).length() + (at - x.area.center()).length() * 0.1;
    items.min_by(|a, b| far(a).total_cmp(&far(b)))
}

impl Focus {
    fn set(&mut self, x: &Item) {
        (self.tap, self.button, self.reads, self.at) = (Some(x.tap), Some(x.e), None, x.area.center());
    }
    fn read(&mut self, name: &'static str) {
        (self.tap, self.button, self.reads) = (None, None, Some(name));
    }
    fn now<'a>(&self, items: &'a [Item]) -> Option<&'a Item> {
        items.iter().find(|x| Some(x.e) == self.button)
    }
}

pub fn follow(app: &mut App) {
    let after = (UiSystems::PostLayout, UiSystems::Stack, VisibilitySystems::VisibilityPropagate);
    app.add_systems(PostUpdate, resolve.after(after.0).after(after.1).after(after.2))
        .add_systems(PostUpdate, (ring, corners).chain().after(resolve));
}

/// After the layout: the selection is on something that is there and in view.
pub fn resolve(mut focus: ResMut<Focus>, board: Board, screen: Res<State<Screen>>, hud: Res<Hud>, pads: Res<Pads>) {
    let items = board.items();
    let f = &mut *focus;
    let page = (*screen.get(), hud.paused);
    if f.page != Some(page) {
        if let (Some((s, _)), Some(t)) = (f.page, f.tap) {
            f.homes.insert(s, t);
        }
        f.tap = if std::mem::take(&mut f.back) { f.homes.get(&page.0).copied() } else { None };
        (f.page, f.button, f.reads) = (Some(page), None, None);
    }
    if !f.on || items.is_empty() {
        f.button = None;
        return;
    }
    let lists = board.lists();
    let same = nearest(items.iter().filter(|x| Some(x.tap) == f.tap), f.at);
    if let Some(x) = same.filter(|x| x.seen) {
        f.set(x);
    } else if let Some(l) = same.and_then(|x| x.list) {
        // Scrolled away from it.
        match (nearest(items.iter().filter(|x| x.seen && x.list == Some(l)), f.at), lists.iter().find(|x| x.e == l)) {
            (Some(x), _) => f.set(x),
            (None, Some(l)) => f.read(l.name),
            _ => {}
        }
    } else if f.tap.is_some() {
        // Gone: whatever took its place.
        match nearest(items.iter().filter(|x| x.seen && x.tap != Tap::Quit), f.at) {
            Some(x) => f.set(x),
            None => f.tap = None,
        }
    } else if f.reads.is_none_or(|n| !lists.iter().any(|l| l.name == n && l.most > 8.0)) {
        f.reads = None;
        match start(&items, &lists, pads.used) {
            (Some(x), _) => f.set(x),
            (_, Some(l)) => f.read(l),
            _ => f.button = None,
        }
    }
    let now = f.now(&items);
    let mut panes: Vec<_> = items.iter().filter_map(|x| x.pane).collect();
    panes.sort();
    panes.dedup();
    let tabs = items.iter().any(|x| x.tab);
    f.can = Can {
        change: now.is_some_and(|x| x.down.is_some()),
        tabs,
        panes: panes.len() > 1 && !tabs,
        scroll: lists.iter().any(|l| l.most > 8.0),
    };
}

/// The Back of a phone does what Escape does, on every page and in play. Android tells only what the key means and not
/// where it is.
pub fn back(means: Res<ButtonInput<Key>>, mut keys: ResMut<ButtonInput<KeyCode>>) {
    // Both can come in one picture.
    if means.just_pressed(Key::BrowserBack) {
        keys.press(KeyCode::Escape);
    }
    if means.just_released(Key::BrowserBack) {
        keys.release(KeyCode::Escape);
    }
}

/// Controllers and the keyboard on a page. During play they belong to the shot.
pub fn nav(
    (screen, hud): (Res<State<Screen>>, Res<Hud>),
    (keys, pads, time): (Res<ButtonInput<KeyCode>>, Res<Pads>, Res<Time<Real>>),
    mut board: Board,
    mut places: ResMut<Places>,
    mut focus: ResMut<Focus>,
    mut busy: ResMut<Busy>,
    mut desk: ResMut<Desk>,
    mut out: MessageWriter<Tapped>,
    mut sounds: MessageWriter<Play>,
    over: Query<(), With<OverRoot>>,
) {
    use GamepadButton as B;
    let s = *screen.get();
    // Letters belong to the name while one is typed.
    let name = s == Screen::Name;
    let menu = s != Screen::Play || hud.paused || (hud.stage == Stage::HoleOver && !over.is_empty());
    busy.1 = s == Screen::Play && (menu || hud.stage == Stage::HoleOver);
    let f = &mut *focus;
    let shown = f.on;
    if !menu {
        (f.on, f.button, f.tap, f.reads) = (false, None, None, None);
        return;
    }
    f.on |= pads.used;
    if name && pads.woke && !desk.keys {
        desk.keys = true;
    }
    // The keys that opened the pause page close it, too.
    let same = if hud.help { KeyCode::F1 } else { KeyCode::KeyT };
    if s == Screen::Play && hud.paused && keys.just_pressed(same) {
        out.write(Tapped(Tap::Act(Act::Resume)));
        return;
    }
    if keys.just_pressed(KeyCode::Escape) || pads.just(B::East) || (hud.paused && pads.just(B::Start)) {
        if s == Screen::Title {
            #[cfg(target_os = "android")]
            crate::away::android::aside();
            f.tap = Some(Tap::Quit);
        } else if s != Screen::Play {
            out.write(Tapped(Tap::Back));
        } else if hud.paused {
            out.write(Tapped(match () {
                _ if hud.help => Tap::Help,
                _ if hud.balls => Tap::Act(Act::Balls),
                _ if hud.clubs => Tap::Act(Act::Clubs),
                _ => Tap::Act(Act::Resume),
            }));
        }
        return;
    }
    // The first press after the mouse was used only shows where the selection is.
    if pads.woke && !shown && s != Screen::Title {
        return;
    }
    let dt = time.delta_secs();
    let items = board.items();
    let now = f.now(&items).filter(|_| f.on).cloned();
    if name {
        if pads.just(B::North) {
            out.write(Tapped(Tap::Letter(' ')));
        }
        if f.erase.tick(IVec2::X * pads.pressed(B::West) as i32, dt, 0.09) {
            out.write(Tapped(Tap::Erase));
        }
    }
    // Straight to the main button.
    let main = items.iter().find(|x| x.main());
    use Screen::{Courses, Cup, Drills, Games, Golfers, Home, Name, Results, Title, Who};
    let quick = [Title, Home, Who, Courses, Games, Drills, Cup, Name, Golfers, Results];
    if pads.just(B::Start)
        && quick.contains(&s)
        && let Some(x) = main
    {
        f.set(x);
        f.push = 0.12;
        out.write(Tapped(x.tap));
        return;
    }
    let turn = pads.just(B::RightTrigger) as i32 - pads.just(B::LeftTrigger) as i32;
    if turn != 0 {
        if let Some(Tabs(at, n)) = board.tabs.iter().next().copied() {
            out.write(Tapped(Tap::Tab((at as i32 + turn).rem_euclid(n as i32) as u8)));
            (f.tap, f.button, f.reads) = (None, None, None);
        } else if name && desk.keys {
            out.write(Tapped(Tap::Letters((desk.letters as i32 + turn).rem_euclid(5) as u8)));
        } else if s == Screen::Golfers {
            let n = items.iter().filter(|x| matches!(x.tap, Tap::Golfer(_))).count().max(1) as i32;
            out.write(Tapped(Tap::Golfer((desk.golfer as i32 + turn).rem_euclid(n) as usize)));
        } else if let Some(x) = now.as_ref().and_then(|x| other_pane(&items, x, turn)) {
            f.set(x);
            sounds.write(Play("ui_move"));
        }
        return;
    }
    let space = !name && keys.just_pressed(KeyCode::Space);
    let enter = space || keys.any_just_pressed([KeyCode::Enter, KeyCode::NumpadEnter]);
    if enter || pads.just(B::South) {
        let Some(x) = now.as_ref().or(main) else { return };
        let main = main.filter(|_| x.tap == Tap::Hole(desk.hole));
        if let Some(m) = main {
            // This hole it is: on to the first tee.
            f.set(m);
            sounds.write(Play("ui_move"));
            return;
        }
        f.set(x);
        f.push = 0.12;
        out.write(Tapped(if x.tap == Tap::Golfer(desk.golfer) { Tap::Take } else { x.tap }));
        return;
    }
    // The right stick rolls the page.
    if pads.right.y != 0.0 {
        let mut lists = board.lists();
        let own = now.as_ref().and_then(|x| x.list);
        let big =
            |l: &List| l.area.width() * l.area.height() + if Some(l.e) == own || f.reads == Some(l.name) { 1e9 } else { 0.0 };
        if let Some(l) = lists.iter_mut().filter(|l| l.most > 1.0).max_by(|a, b| big(a).total_cmp(&big(b))) {
            let to = l.y - pads.right.y * 900.0 * dt.min(0.05);
            board.scroll(l, to, &mut places);
        }
    }
    let down = |k: [KeyCode; 2]| keys.any_pressed(k.into_iter().take(if name { 1 } else { 2 })) as i32;
    let mut d = IVec2::new(
        down([KeyCode::ArrowRight, KeyCode::KeyD]) - down([KeyCode::ArrowLeft, KeyCode::KeyA]),
        down([KeyCode::ArrowDown, KeyCode::KeyS]) - down([KeyCode::ArrowUp, KeyCode::KeyW]),
    );
    // A stick has to come back further than it had to go.
    let (stick, enough) = (pads.left * Vec2::new(1.0, -1.0), if f.moves.what == IVec2::ZERO { 0.45 } else { 0.3 });
    if d == IVec2::ZERO {
        d = (pads.cross() * Vec2::new(1.0, -1.0)).as_ivec2();
    }
    if d == IVec2::ZERO && stick.length() > enough {
        d = if stick.x.abs() > stick.y.abs() { IVec2::X * stick.x.signum() as i32 } else { IVec2::Y * stick.y.signum() as i32 };
    }
    if d.x != 0 && d.y != 0 {
        d = if f.moves.what.y != 0 { d.with_x(0) } else { d.with_y(0) };
    }
    let dial = now.as_ref().is_some_and(|x| x.down.is_some()) && d.x != 0;
    if !f.moves.tick(d, dt, if dial { 0.07 } else { 0.11 }) {
        return;
    }
    if !f.on {
        // Keys show the selection first, too.
        f.on = true;
        return;
    }
    let dir = d.as_vec2();
    let mut lists = board.lists();
    if let Some(name) = f.reads {
        let Some(l) = lists.iter_mut().find(|l| l.name == name) else { return };
        let by = 110.0f32.min(l.room(dir.y)) * dir.y;
        // Something to press comes into view.
        let view = Rect { min: l.area.min + Vec2::Y * by / l.k, max: l.area.max + Vec2::Y * by / l.k };
        let mut own = items.iter().filter(|x| x.list == Some(l.e) && view.contains(x.area.center()));
        let button = match dir.y {
            0.0 => None,
            y if y < 0.0 => own.next_back(),
            _ => own.find(|x| !x.seen),
        };
        if by.abs() > 1.0 || button.is_some() {
            let to = l.y + by;
            board.scroll(l, to, &mut places);
            if let Some(x) = button {
                f.set(x);
            }
        } else if let Some(x) = next(&items, l.area, None, None, dir) {
            f.set(x);
            sounds.write(Play("ui_move"));
        }
        return;
    }
    let Some(now) = now else { return };
    if let (true, Some(down)) = (dir.x != 0.0, now.down) {
        out.write(Tapped(if dir.x > 0.0 { now.tap } else { down }));
        return;
    }
    let found = next(&items, now.area, now.list, Some(now.e), dir);
    let own = lists.iter_mut().find(|l| Some(l.e) == now.list);
    if let Some(l) = own.filter(|l| dir.y != 0.0 && l.room(dir.y) > 8.0 && found.is_none_or(|x| x.list != now.list)) {
        // The rest of the page is only to be read.
        let to = l.y + 110.0 * dir.y;
        board.scroll(l, to, &mut places);
        let shift = (l.y - to).abs().max(110.0) / l.k;
        if now.area.min.y - shift * dir.y < l.area.min.y || now.area.max.y - shift * dir.y > l.area.max.y {
            f.read(l.name);
        }
        return;
    }
    // A list with nothing to press can still be read.
    let far = found.and_then(|x| way(now.area, x.place, dir)).unwrap_or(f32::MAX);
    let read = |l: &&List| {
        let only = now.list != Some(l.e) && l.most > 8.0 && !items.iter().any(|x| x.list == Some(l.e));
        only && way(now.area, l.area, dir).is_some_and(|w| w < far)
    };
    if let Some(l) = lists.iter().find(read) {
        f.read(l.name);
        sounds.write(Play("ui_move"));
        return;
    }
    let Some(x) = found else { return };
    // Whoever comes from elsewhere finds the one that is chosen: on the way past nothing else is.
    let own = match x.tap {
        Tap::Hole(_) if !matches!(now.tap, Tap::Hole(_)) => Some(Tap::Hole(desk.hole)),
        Tap::Golfer(_) if !matches!(now.tap, Tap::Golfer(_)) => Some(Tap::Golfer(desk.golfer)),
        _ => None,
    };
    let x = own.and_then(|t| items.iter().find(|x| x.tap == t)).unwrap_or(x);
    f.set(x);
    board.show(x, &items, &mut places);
    match x.tap {
        // These are shown as soon as they are looked at. A hole is not: it would change where the round begins.
        Tap::Golfer(_) | Tap::Award(_) => _ = out.write(Tapped(x.tap)),
        _ => _ = sounds.write(Play("ui_move")),
    }
}

/// Puts the selection somewhere, for tests.
#[cfg(test)]
pub fn choose(x: In<Item>, mut focus: ResMut<Focus>, mut board: Board, mut places: ResMut<Places>) {
    focus.set(&x);
    let items = board.items();
    board.show(&x, &items, &mut places);
    // It is further up now.
    if let Some(l) = board.lists().iter().find(|l| Some(l.e) == x.list) {
        focus.at = Vec2::new(x.area.center().x, x.area.center().y.clamp(l.area.min.y, l.area.max.y));
    }
}

#[cfg(test)]
pub fn reading(In((name, y)): In<(String, f32)>, mut focus: ResMut<Focus>, mut board: Board, mut places: ResMut<Places>) {
    if let Some(mut l) = board.lists().into_iter().find(|l| l.name == name) {
        focus.read(l.name);
        board.scroll(&mut l, y, &mut places);
    }
}

/// The panel beside this one: its main button, or what is nearest.
fn other_pane<'a>(items: &'a [Item], now: &Item, turn: i32) -> Option<&'a Item> {
    let mut panes: Vec<(f32, Entity)> = Vec::new();
    for x in items.iter().filter(|x| x.seen) {
        let Some(p) = x.pane else { continue };
        match panes.iter_mut().find(|q| q.1 == p) {
            Some(q) => q.0 = q.0.min(x.area.min.x),
            None => panes.push((x.area.min.x, p)),
        }
    }
    panes.sort_by(|a, b| a.0.total_cmp(&b.0));
    let at = panes.iter().position(|p| Some(p.1) == now.pane).unwrap_or(0) as i32;
    let to = panes.get((at + turn).rem_euclid(panes.len().max(1) as i32) as usize)?.1;
    let own = || items.iter().filter(|x| x.seen && x.pane == Some(to));
    own().find(|x| x.main()).or_else(|| nearest(own(), now.area.center()))
}

/// The mark around the selection.
#[derive(Component)]
pub struct Ring(Rect);

/// Light between two dark lines, so it shows on every ground.
pub fn ring(
    mut commands: Commands,
    focus: Res<Focus>,
    t: Res<Theme>,
    time: Res<Time<Real>>,
    nodes: Query<(&ComputedNode, &UiGlobalTransform, &InheritedVisibility)>,
    lists: Query<(Entity, &Scroll)>,
    mut rings: Query<(&mut Ring, &mut Node, &mut Visibility)>,
) {
    let Ok((mut ring, mut n, mut seen)) = rings.single_mut() else {
        let line = |w: f32, c: Color| (UiRect::all(px(w)), BorderColor::all(c));
        let ((dark, ink), (light, sun)) = (line(1.5, fade(INK, 0.95)), line(4.0, hue(SUN)));
        let fill = |border| Node { flex_grow: 1.0, border, ..default() };
        commands
            .spawn((Ring(default()), GlobalZIndex(35), Visibility::Hidden, pinned(Node { border: dark, ..default() }), ink))
            .with_children(|p| {
                p.spawn((fill(light), sun)).with_children(|p| {
                    p.spawn((fill(dark), ink));
                });
            });
        return;
    };
    let list = || focus.reads.and_then(|r| lists.iter().find(|l| l.1.0 == r)).map(|l| l.0);
    let Some((c, g, _)) = focus.button.or_else(list).filter(|_| focus.on).and_then(|e| nodes.get(e).ok()).filter(|x| x.2.get())
    else {
        seen.set_if_neq(Visibility::Hidden);
        return;
    };
    let k = c.inverse_scale_factor;
    // Buttons grow a little when they are chosen.
    let to = Rect::from_center_size(g.translation * k, c.size * k * g.matrix2.x_axis.length()).inflate(5.0);
    let fresh = *seen == Visibility::Hidden || t.calm;
    let step = if fresh { 1.0 } else { 1.0 - (-time.delta_secs() * 30.0).exp() };
    ring.0 = Rect { min: ring.0.min.lerp(to.min, step), max: ring.0.max.lerp(to.max, step) };
    if ring.0.min.distance(to.min) + ring.0.max.distance(to.max) < 0.5 {
        ring.0 = to;
    }
    let (r, size) = (ring.0, ring.0.size());
    let want = Node {
        left: px(r.min.x),
        top: px(r.min.y),
        width: px(size.x),
        height: px(size.y),
        border_radius: round(
            c.border_radius.top_left.x.max(c.border_radius.bottom_right.x) * k + if focus.button.is_some() { 5.0 } else { 22.0 },
        ),
        ..n.clone()
    };
    if *n != want {
        *n = want;
    }
    seen.set_if_neq(Visibility::Inherited);
}

/// The lines inside the ring have its round corners.
pub fn corners(
    rings: Query<(&Node, &Children), (With<Ring>, Changed<Node>)>,
    mut inner: Query<(&mut Node, Option<&Children>), Without<Ring>>,
) {
    let Ok((n, kids)) = rings.single() else { return };
    let Val::Px(r) = n.border_radius.top_left.x else { return };
    let mut next = kids.first().copied();
    for less in [1.5, 5.5] {
        let Some(Ok((mut n, kids))) = next.map(|e| inner.get_mut(e)) else { return };
        let want = round((r - less).max(0.0));
        if n.border_radius != want {
            n.border_radius = want;
        }
        next = kids.and_then(|k| k.first().copied());
    }
}
