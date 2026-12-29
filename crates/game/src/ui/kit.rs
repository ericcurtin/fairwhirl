// SPDX-License-Identifier: Apache-2.0
//! Colours, type, spacing and the few parts every screen is made of.

use super::{
    Tap,
    draw::{self, Icon},
};
use crate::insets::Insets;
use bevy::{
    platform::collections::HashMap,
    prelude::*,
    render::render_resource::AsBindGroup,
    shader::ShaderRef,
    text::{FontSource, LineHeight},
};

pub type Kids<'a> = ChildSpawnerCommands<'a>;

pub const INK: u32 = 0x0E1B33;
pub const INK_SOFT: u32 = 0x24365A;
pub const MUTED: u32 = 0x5E6E8E;
pub const PAPER: u32 = 0xFFF9EF;
pub const SAND: u32 = 0xF3E9D8;
pub const WHITE: u32 = 0xFFFFFF;
pub const CORAL: u32 = 0xFF5A4E;
pub const SUN: u32 = 0xFFC531;
pub const TEAL: u32 = 0x12B5A6;
pub const SKY: u32 = 0x2E8BFF;

pub const SMALL: f32 = 14.0;
pub const BODY: f32 = 17.0;
pub const LEAD: f32 = 21.0;
pub const HEAD: f32 = 28.0;
pub const TITLE: f32 = 42.0;
pub const HUGE: f32 = 76.0;

pub fn hue(v: u32) -> Color {
    let [r, g, b, _] = draw::hex(v);
    Color::srgb(r, g, b)
}
pub fn fade(v: u32, a: f32) -> Color {
    hue(v).with_alpha(a)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Face {
    Regular,
    Semi,
    Bold,
    Heavy,
    Slant,
}

/// Where a shade is darkest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Side {
    Left,
    Right,
    Top,
    Bottom,
}

/// The shades that the pages use, in hundredths of full darkness.
const SHADES: [(Side, u32); 8] = [
    (Side::Left, 62),
    (Side::Left, 55),
    (Side::Right, 35),
    (Side::Right, 50),
    (Side::Right, 55),
    (Side::Top, 45),
    (Side::Top, 50),
    (Side::Bottom, 50),
];

/// Dark that fades away over a large part of the screen.
#[derive(AsBindGroup, Asset, TypePath, Clone, Default)]
pub struct Shade {
    #[texture(0)]
    #[sampler(1)]
    picture: Handle<Image>,
    #[uniform(2)]
    tint: LinearRgba,
    /// 1 across or down to look at the picture the other way round.
    #[uniform(3)]
    turned: Vec4,
}

impl UiMaterial for Shade {
    fn fragment_shader() -> ShaderRef {
        "embedded://fairwhirl/shaders/shade.wesl".into()
    }
}

/// All of them, made once from the pictures of `Theme::fades`.
pub fn shades([across, down]: &[Handle<Image>; 2], all: &mut Assets<Shade>) -> HashMap<(Side, u32), Handle<Shade>> {
    let one = |(side, a): (Side, u32)| {
        let picture = if matches!(side, Side::Top | Side::Bottom) { down.clone() } else { across.clone() };
        let turned = Vec4::new((side == Side::Right) as u32 as f32, (side == Side::Bottom) as u32 as f32, 0.0, 0.0);
        let tint = fade(INK, a as f32 / 100.0).to_linear();
        ((side, a), all.add(Shade { picture, tint, turned }))
    };
    SHADES.map(one).into_iter().collect()
}

/// Everything needed to draw the interface.
#[derive(Resource, Clone)]
pub struct Theme {
    pub fonts: [Handle<Font>; 5],
    pub icons: HashMap<Icon, Handle<Image>>,
    pub emblem: Handle<Image>,
    pub dial: Handle<Image>,
    pub needle: Handle<Image>,
    pub ball: Handle<Image>,
    /// White that fades away to the right, and downwards.
    pub fades: [Handle<Image>; 2],
    /// Dark that fades away, by side and strength in hundredths.
    pub shades: HashMap<(Side, u32), Handle<Shade>>,
    /// Behind the words while a hole is made.
    pub deep: Handle<Image>,
    /// Size of the free part of the screen in design units, and how large one unit is.
    pub size: Vec2,
    pub unit: f32,
    /// A phone held sideways.
    pub small: bool,
    /// Held upright: one thing below the other, and what is pressed is low.
    pub tall: bool,
    /// The picture can be turned, so there is a setting for it.
    pub turns: bool,
    /// What holes, round corners and bars take away around it.
    pub rim: Insets,
    /// Space kept free at the left and right edge.
    pub edge: f32,
    pub text: f32,
    /// Height of the line with the buttons of a controller, part of `rim`.
    pub foot: f32,
    pub calm: bool,
    pub safe: bool,
    /// Where the line of a real ball is, see `Settings::line`. Always in the middle where the picture is upright.
    pub line: f32,
    /// The size of the screen is known. Before that no page is in view.
    pub known: bool,
}

impl Theme {
    /// The free part of the screen. Every root holds its text and buttons in one of these.
    pub fn area(&self) -> Node {
        let r = self.rim;
        pinned(Node { left: px(r.left), top: px(r.top), right: px(r.right), bottom: px(r.bottom), ..default() })
    }
    /// The whole screen, from inside [`Theme::area`]. For shades and backgrounds only.
    pub fn whole(&self) -> Node {
        let r = self.rim;
        pinned(Node { left: px(-r.left), top: px(-r.top), right: px(-r.right), bottom: px(-r.bottom), ..default() })
    }
    /// The side of something to press: at least as large as a thumb where it is all there is.
    pub fn touch(&self, usual: f32) -> f32 {
        if self.tall { usual.max(60.0) } else { usual }
    }
    /// Height of the whole screen.
    pub fn high(&self) -> f32 {
        self.size.y + self.rim.top + self.rim.bottom
    }
    /// First free place at the sides, for a root of its own.
    pub fn left(&self) -> f32 {
        self.rim.left + self.edge
    }
    pub fn right(&self) -> f32 {
        self.rim.right + self.edge
    }
    /// Good and bad, never told by colour alone.
    pub fn good(&self) -> u32 {
        if self.safe { 0x1F7AE0 } else { 0x22A45D }
    }
    pub fn bad(&self) -> u32 {
        if self.safe { 0xE8890C } else { 0xE5484D }
    }
    pub fn font(&self, f: Face, size: f32) -> TextFont {
        TextFont {
            font: FontSource::Handle(self.fonts[f as usize].clone()),
            font_size: FontSize::Px(size * self.text),
            ..default()
        }
    }
}

pub fn row(gap: f32) -> Node {
    Node { display: Display::Flex, align_items: AlignItems::Center, column_gap: px(gap), ..default() }
}
pub fn col(gap: f32) -> Node {
    Node { display: Display::Flex, flex_direction: FlexDirection::Column, row_gap: px(gap), ..default() }
}
/// Fixed to the edges given in `f`.
pub fn pinned(n: Node) -> Node {
    Node { position_type: PositionType::Absolute, ..n }
}
pub fn round(r: f32) -> BorderRadius {
    BorderRadius::all(px(r))
}

pub fn text(p: &mut Kids, t: &Theme, s: impl Into<String>, size: f32, f: Face, c: Color) -> Entity {
    let tall = if matches!(f, Face::Regular) { 1.38 } else { 1.12 };
    p.spawn((Text::new(s), t.font(f, size), TextColor(c), LineHeight::RelativeToFont(tall))).id()
}
/// Text on top of the 3D picture.
pub fn over(p: &mut Kids, t: &Theme, s: impl Into<String>, size: f32, f: Face, c: Color) -> Entity {
    p.spawn((
        Text::new(s),
        t.font(f, size),
        TextColor(c),
        LineHeight::RelativeToFont(1.12),
        TextShadow { offset: Vec2::new(0.0, size * 0.045 + 1.0), color: fade(INK, 0.75) },
    ))
    .id()
}

pub fn icon(p: &mut Kids, t: &Theme, i: Icon, size: f32, c: Color) -> Entity {
    let image = t.icons.get(&i).cloned().unwrap_or_default();
    p.spawn((
        ImageNode { image, color: c, ..default() },
        Node { width: px(size), height: px(size), flex_shrink: 0.0, ..default() },
    ))
    .id()
}
pub fn image(p: &mut Kids, image: Handle<Image>, w: f32, h: f32) -> Entity {
    p.spawn((ImageNode { image, ..default() }, Node { width: px(w), height: px(h), flex_shrink: 0.0, ..default() })).id()
}

/// Dark see-through panel for use over the course.
pub fn glass() -> impl Bundle {
    (
        BackgroundColor(fade(INK, 0.80)),
        BorderColor::all(Color::WHITE.with_alpha(0.12)),
        BoxShadow::new(fade(0x05101F, 0.30), px(0), px(4), px(0), px(14)),
    )
}
/// Light panel for menus.
pub fn paper() -> impl Bundle {
    (BackgroundColor(hue(PAPER)), BoxShadow::new(fade(0x05101F, 0.38), px(0), px(10), px(-2), px(30)))
}
pub fn slope(a: u32, b: u32) -> BackgroundGradient {
    BackgroundGradient(vec![Gradient::Linear(LinearGradient::new(
        LinearGradient::TO_BOTTOM,
        vec![ColorStop::from(hue(a)), ColorStop::from(hue(b))],
    ))])
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Style {
    Main,
    Light,
    Dark,
    Gold,
    /// Chosen one of several.
    On,
    Off,
}

/// Something that can be pressed.
#[derive(Component, Clone, Debug)]
pub struct Press {
    pub tap: Tap,
    /// Moves the scale towards this.
    pub grow: f32,
}
/// Where the selection starts on a screen.
#[derive(Component)]
pub struct Begin;
/// Where it starts for somebody with a controller, if that is another place.
#[derive(Component)]
pub struct Lead;
/// A row with a value: one place for the selection, left and right change it.
#[derive(Component, Clone, Copy)]
pub struct Dial {
    pub down: Tap,
    pub up: Tap,
}
/// A button inside of a [`Dial`], only for pointers.
#[derive(Component)]
pub struct Part;
/// A row of tabs: the open one, and how many.
#[derive(Component, Clone, Copy)]
pub struct Tabs(pub u8, pub u8);
/// Blocks the swing behind it without being a button.
#[derive(Component)]
pub struct Solid;
/// A list that scrolls, with a name so it keeps its place.
#[derive(Component)]
pub struct Scroll(pub &'static str);
/// The page in front. Nothing outside of it can be chosen without a pointer.
#[derive(Component)]
pub struct Top;
/// Slides in when a screen opens: from where, and after how long.
#[derive(Component)]
pub struct Enter(pub Vec2, pub f32);

pub fn face_of(s: Style) -> (u32, u32, u32) {
    match s {
        Style::Main => (0xFF7467, 0xF2463A, WHITE),
        Style::Gold => (0xFFD75E, 0xFFB51F, INK),
        Style::Light => (WHITE, 0xF2F4F8, INK),
        Style::Dark => (0x2A3E66, 0x1A2947, WHITE),
        Style::On => (0x1D3357, INK, WHITE),
        Style::Off => (0xFBF3E4, SAND, INK),
    }
}

/// A button frame. Put anything inside.
pub fn pad(p: &mut Kids, s: Style, node: Node, tap: Tap, fill: impl FnOnce(&mut Kids)) -> Entity {
    let (a, b, _) = face_of(s);
    let deep = if s == Style::Off { 0.10 } else { 0.28 };
    let rad = if node.border_radius == BorderRadius::DEFAULT { round(16.0) } else { node.border_radius };
    p.spawn((
        Node { border_radius: rad, ..node },
        slope(a, b),
        BoxShadow::new(fade(0x05101F, deep), px(0), px(4), px(0), px(10)),
        Press { tap, grow: 1.03 },
        UiTransform::default(),
    ))
    .with_children(fill)
    .id()
}

pub fn button(p: &mut Kids, t: &Theme, s: Style, i: Option<Icon>, label: &str, tap: Tap) -> Entity {
    let node = Node {
        min_height: px(t.touch(54.0)),
        padding: UiRect::axes(px(if label.is_empty() { t.touch(52.0) * 0.5 - 12.0 } else { 22.0 }), px(8)),
        justify_content: JustifyContent::Center,
        ..row(10.0)
    };
    let c = hue(face_of(s).2);
    pad(p, s, node, tap, |p| {
        if let Some(i) = i {
            icon(p, t, i, 24.0, c);
        }
        if !label.is_empty() {
            text(p, t, label, LEAD - 2.0, Face::Bold, c);
        }
    })
}

/// Round button with only an icon, for use over the course.
pub fn knob(p: &mut Kids, t: &Theme, i: Icon, size: f32, tap: Tap) -> Entity {
    p.spawn((
        Node {
            width: px(size),
            height: px(size),
            justify_content: JustifyContent::Center,
            border: UiRect::all(px(1.5)),
            border_radius: round(size),
            ..row(0.0)
        },
        glass(),
        Press { tap, grow: 1.08 },
        UiTransform::default(),
    ))
    .with_children(|p| {
        icon(p, t, i, size * 0.5, Color::WHITE);
    })
    .id()
}

/// A bar filled to a share, with an optional ghost behind it.
pub fn bar(p: &mut Kids, share: f32, ghost: f32, ink: u32, back: Color, h: f32) -> Entity {
    let part = |w: f32| Node {
        position_type: PositionType::Absolute,
        width: percent(w.clamp(0.0, 1.0) * 100.0),
        height: percent(100),
        border_radius: round(h),
        ..default()
    };
    p.spawn((
        Node { height: px(h), flex_grow: 1.0, min_width: px(40), border_radius: round(h), ..default() },
        BackgroundColor(back),
    ))
    .with_children(|p| {
        if ghost > share {
            p.spawn((part(ghost), BackgroundColor(fade(ink, 0.28))));
        }
        if share > 0.004 {
            p.spawn((Node { min_width: px(h), ..part(share) }, BackgroundColor(hue(ink))));
        }
    })
    .id()
}

/// Small rounded label.
pub fn chip(p: &mut Kids, t: &Theme, i: Option<Icon>, s: &str, back: Color, fore: Color) -> Entity {
    p.spawn((
        Node { padding: UiRect::axes(px(11), px(5)), border_radius: round(20.0), flex_shrink: 0.0, ..row(6.0) },
        BackgroundColor(back),
    ))
    .with_children(|p| {
        if let Some(i) = i {
            icon(p, t, i, 16.0, fore);
        }
        text(p, t, s, SMALL, Face::Bold, fore);
    })
    .id()
}

/// Label, value and two arrows.
pub fn stepper(p: &mut Kids, t: &Theme, label: &str, note: &str, value: &str, down: Tap, up: Tap) {
    // Upright the value goes below the words.
    let whole = if t.tall {
        Node { padding: UiRect::all(px(12)), border_radius: round(18.0), flex_shrink: 0.0, ..col(8.0) }
    } else {
        Node {
            padding: UiRect::axes(px(16), px(9)),
            justify_content: JustifyContent::SpaceBetween,
            border_radius: round(14.0),
            ..row(14.0)
        }
    };
    let words = if t.tall {
        Node { padding: UiRect::horizontal(px(4)), ..col(1.0) }
    } else {
        Node { flex_shrink: 1.0, flex_grow: 1.0, flex_basis: px(0), ..col(1.0) }
    };
    p.spawn((whole, BackgroundColor(hue(WHITE)), Dial { down, up })).with_children(|p| {
        p.spawn(words).with_children(|p| {
            text(p, t, label, BODY, Face::Bold, hue(INK));
            if !note.is_empty() {
                text(p, t, note, SMALL, Face::Regular, hue(MUTED));
            }
        });
        p.spawn(Node { flex_shrink: 0.0, ..row(8.0) }).with_children(|p| {
            let small = |p: &mut Kids, i, tap| {
                let n = Node {
                    width: px(t.touch(46.0)),
                    height: px(t.touch(46.0)),
                    justify_content: JustifyContent::Center,
                    border_radius: round(14.0),
                    ..row(0.0)
                };
                let e = pad(p, Style::Off, n, tap, |p| {
                    icon(p, t, i, 20.0, hue(INK));
                });
                p.commands_mut().entity(e).insert(Part);
            };
            small(p, Icon::Left, down);
            let middle = Node { min_width: px(150.0 * t.text.min(1.2)), justify_content: JustifyContent::Center, ..row(0.0) };
            p.spawn(Node { flex_grow: t.tall as u8 as f32, ..middle }).with_children(|p| {
                text(p, t, value, BODY, Face::Bold, hue(INK));
            });
            small(p, Icon::Right, up);
        });
    });
}

/// A soft lower edge for the list beside it, for as long as the list goes on below.
#[derive(Component)]
pub struct Soft;

pub fn soft(p: &mut Kids, t: &Theme, corner: f32, low: f32) {
    let node = Node {
        left: px(0),
        right: px(0),
        bottom: px(low),
        height: px(64),
        border_radius: BorderRadius::bottom(px(corner)),
        justify_content: JustifyContent::Center,
        align_items: AlignItems::End,
        ..row(0.0)
    };
    let image =
        ImageNode { image: t.fades[1].clone(), color: hue(PAPER), flip_y: true, image_mode: NodeImageMode::Stretch, ..default() };
    p.spawn((pinned(node), image, Soft, Visibility::Hidden)).with_children(|p| _ = icon(p, t, Icon::Down, 22.0, hue(MUTED)));
}

pub fn soften(
    mut all: Query<(&ChildOf, &mut Visibility), With<Soft>>,
    kids: Query<&Children>,
    lists: Query<(&ComputedNode, &ScrollPosition), With<Scroll>>,
) {
    for (of, mut seen) in &mut all {
        let list = kids.get(of.parent()).ok().and_then(|k| k.iter().find_map(|e| lists.get(e).ok()));
        let more = list.is_some_and(|(n, at)| (n.content_size.y - n.size.y) * n.inverse_scale_factor - at.y > 6.0);
        seen.set_if_neq(if more { Visibility::Inherited } else { Visibility::Hidden });
    }
}

pub fn gap(p: &mut Kids, h: f32) {
    p.spawn(Node { height: px(h), flex_shrink: 0.0, ..default() });
}
