// SPDX-License-Identifier: Apache-2.0
//! Turns a pose (where hands, feet, hips and club are) into bone rotations.
//!
//! A person faces +Z with their own left at +X. All sizes in a [`Pose`] are for
//! a person with hips at [`HIP`] metres and are scaled to each skeleton.

use super::{
    body::{self, Line, Part, Placed, Tube},
    grip::{Hold, Kind, Shape},
    moves::smooth,
};
use bevy::{
    math::{Affine3A, Vec3Swizzles},
    platform::collections::HashMap,
    prelude::*,
};
use std::{
    f32::consts::{PI, TAU},
    sync::OnceLock,
};

pub const HIP: f32 = 0.985;

/// Order of the face shapes in the models.
pub const FACE: [&str; 11] =
    ["blink_l", "blink_r", "smile", "laugh", "frown", "angry", "surprise", "sad", "jaw_open", "smirk", "brows_up"];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Foot {
    /// Ball of the foot, from under the body.
    pub at: Vec3,
    /// Degrees turned outwards or inwards about up, positive to the own left.
    pub yaw: f32,
    /// Degrees the heel is raised.
    pub heel: f32,
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Hand {
    /// Middle of the palm.
    pub at: Vec3,
    /// Way the palm faces, and way the fingers point.
    pub palm: Vec3,
    pub fingers: Vec3,
    /// 0 open, 1 fist.
    pub curl: f32,
    /// 1 keeps the first finger straight whatever the others do, -1 the thumb, up from the fist, and 2 both.
    pub point: f32,
    /// How many fingers stay straight, from the first one on, as in counting.
    pub count: f32,
    /// 1 holds the club.
    pub lock: f32,
    /// Moves the elbow: added to its usual direction.
    pub elbow: Vec3,
    /// 1 goes along with the head, wherever that is: `by` from the chin, in the axes of the head.
    pub chin: f32,
    pub by: Vec3,
}

impl Hand {
    /// Fingers and palm on the way to those of another hand, round and not straight across.
    pub fn turned(&self, to: &Hand, k: f32) -> (Vec3, Vec3) {
        match (self.lies(), to.lies()) {
            (Some(a), Some(b)) => {
                let q = a.slerp(b, k);
                (q * Vec3::Z, q * Vec3::X)
            }
            _ => (self.fingers.lerp(to.fingers, k), self.palm.lerp(to.palm, k)),
        }
    }

    /// How it is turned: fingers along Z, the palm looks along X. None where the pose does not say.
    fn lies(&self) -> Option<Quat> {
        let f = self.fingers.try_normalize()?;
        let n = self.palm.reject_from(f).try_normalize()?;
        Some(Quat::from_mat3(&Mat3::from_cols(n, f.cross(n), f)))
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Pose {
    /// Hips from where they rest.
    pub hips: Vec3,
    /// Degrees: turn (left positive), lean forward, lean to the own left.
    pub hip: Vec3,
    pub chest: Vec3,
    /// Way the eyes look.
    pub look: Vec3,
    pub tilt: f32,
    /// Left, then right.
    pub feet: [Foot; 2],
    pub hands: [Hand; 2],
    /// End of the grip, way down the shaft, way the face looks.
    pub grip: Vec3,
    pub shaft: Vec3,
    pub club_face: Vec3,
    /// How far down the grip the trail hand slides, metres.
    pub spread: f32,
    /// 1 holds the club as for a putt, and 1 with the right hand above the left.
    pub putt: f32,
    /// 1 in a swing, from the address to the finish.
    pub swing: f32,
    pub left: f32,
    /// 1 keeps the lead arm stretched, wherever the club is.
    pub taut: f32,
    /// 1 rolls the club with the lead forearm, so that the back of that wrist stays flat.
    pub flat: f32,
    /// How far above his feet the ground at the club is, in the face of a bunker.
    pub bank: f32,
    /// 1 keeps the shoulders as broad as at rest with both hands on a club.
    pub broad: f32,
    /// 1 lets the club turn in the fingers like a baton.
    pub baton: f32,
    /// 1 stands the club on the ground: `grip` then says where its head is, and the height of that does not count.
    pub stands: f32,
    /// Length of the club and how far its head sticks out, metres. No length: nothing keeps it out of the body.
    pub long: f32,
    pub toe: f32,
    /// How far it goes on above the hands, for a pole.
    pub over: f32,
    /// The whole person moved and turned (degrees) from the usual place.
    pub root: Vec3,
    pub root_yaw: f32,
    pub face: [f32; 11],
    /// How far wrists and body turned and moved the club in the last frame. None for a new pose.
    pub off: Option<(Quat, Vec3)>,
    /// How far a hand alone rolled it, radians.
    pub roll: Option<f32>,
    pub own: super::style_c::Own,
}

impl Pose {
    /// Adds a share of another pose. The base of all blending.
    pub fn add(&mut self, o: &Pose, w: f32) {
        self.hips += o.hips * w;
        self.hip += o.hip * w;
        self.chest += o.chest * w;
        self.look += o.look * w;
        self.tilt += o.tilt * w;
        for i in 0..2 {
            let (a, b) = (&mut self.feet[i], &o.feet[i]);
            a.at += b.at * w;
            a.yaw += b.yaw * w;
            a.heel += b.heel * w;
            let (a, b) = (&mut self.hands[i], &o.hands[i]);
            a.at += b.at * w;
            a.palm += b.palm * w;
            a.fingers += b.fingers * w;
            a.curl += b.curl * w;
            a.point += b.point * w;
            a.count += b.count * w;
            a.lock += b.lock * w;
            a.elbow += b.elbow * w;
            a.chin += b.chin * w;
            a.by += b.by * w;
        }
        self.grip += o.grip * w;
        self.shaft += o.shaft * w;
        self.club_face += o.club_face * w;
        self.spread += o.spread * w;
        self.putt += o.putt * w;
        self.swing += o.swing * w;
        self.left += o.left * w;
        self.taut += o.taut * w;
        self.flat += o.flat * w;
        self.bank += o.bank * w;
        self.broad += o.broad * w;
        self.baton += o.baton * w;
        self.stands += o.stands * w;
        self.long += o.long * w;
        self.toe += o.toe * w;
        self.over += o.over * w;
        self.root += o.root * w;
        self.root_yaw += o.root_yaw * w;
        self.own.add(&o.own, w);
        for (a, b) in self.face.iter_mut().zip(&o.face) {
            *a += b * w;
        }
    }
    pub fn sum(list: &[(&Pose, f32)]) -> Pose {
        let mut p = Pose::default();
        for (o, w) in list {
            p.add(o, *w);
        }
        p
    }
    pub fn mix(&self, o: &Pose, t: f32) -> Pose {
        Pose::sum(&[(self, 1.0 - t), (o, t)])
    }
    /// A step of `dt` seconds towards another pose. Between swings the club turns
    /// at an even pace, also right round.
    pub fn follow(&self, to: &Pose, rate: f32, dt: f32) -> Pose {
        let t = 1.0 - (-dt * rate).exp();
        // Only for a club that one hand carries.
        let alone = rate < 50.0 && to.hands[0].lock.min(to.hands[1].lock) < 0.5;
        let to = &if alone { self.over_shoulder(to) } else { *to };
        // As the chest turns home from a swing the arms go round with it.
        let way = to.chest.x - self.chest.x;
        let home = if alone { way * t * smooth(((way.abs() - 3.0) / 12.0).clamp(0.0, 1.0)) } else { 0.0 };
        let mut old = self.carried(home);
        // Whoever went right round does not come back the same way.
        old.root_yaw -= ((old.root_yaw - to.root_yaw) / 360.0).round() * 360.0;
        let mut p = old.mix(to, t);
        if rate < 50.0 {
            // Feet go from place to place on the ground: one that stands stays there while the body turns over it.
            for i in 0..2 {
                let ((a, from), (b, to)) = (self.stands(i), to.stands(i));
                p.feet[i].at = Quat::from_rotation_y(-p.root_yaw.to_radians()) * (a.lerp(b, t) - p.root);
                p.feet[i].yaw = from + (to - from) * t - p.root_yaw;
            }
        }
        let most = if rate < 50.0 { TURN * dt } else { 9.0 };
        let from = old.shaft.normalize_or(to.shaft);
        let next = from.lerp(to.shaft.normalize_or(from), t).normalize_or(to.shaft);
        p.shaft = from.slerp_to(next, (most / from.angle_between(next).max(1e-4)).min(1.0));
        // The face goes along with the shaft and rolls about it, also at an even pace.
        let flat = |v: Vec3| v.reject_from(p.shaft).normalize_or(p.shaft.any_orthonormal_vector());
        let now = flat(Quat::from_rotation_arc(old.shaft.normalize_or(p.shaft), p.shaft) * old.club_face);
        let goal = flat(Quat::from_rotation_arc(to.shaft.normalize_or(p.shaft), p.shaft) * to.club_face);
        let roll = now.cross(goal).dot(p.shaft).atan2(now.dot(goal));
        p.club_face = Quat::from_axis_angle(p.shaft, (roll * t).clamp(-most, most)) * now;
        (p.off, p.roll) = (self.off, self.roll);
        p
    }
    /// Where a foot is, and which way it points, wherever the body has gone.
    pub fn stands(&self, i: usize) -> (Vec3, f32) {
        let turn = Quat::from_rotation_y(self.root_yaw.to_radians());
        (self.root + turn * self.feet[i].at, self.root_yaw + self.feet[i].yaw)
    }
    /// Arms and club turned about the hips.
    fn carried(&self, degrees: f32) -> Pose {
        let q = Quat::from_rotation_y(degrees.to_radians());
        let hub = self.hips.with_y(0.0);
        self.with(|p| {
            for h in &mut p.hands {
                h.at = hub + q * (h.at - hub);
                (h.palm, h.fingers, h.elbow) = (q * h.palm, q * h.fingers, q * h.elbow);
            }
            p.grip = hub + q * (p.grip - hub);
            (p.shaft, p.club_face) = (q * p.shaft, q * p.club_face);
        })
    }
    /// Where to go first with a club that lies over a shoulder: up, the hands staying before the chest as it turns back. A
    /// straight way down leads through the neck.
    fn over_shoulder(&self, to: &Pose) -> Pose {
        let (chest, goal) = (Quat::from_rotation_y(self.chest.x.to_radians()), Quat::from_rotation_y(to.chest.x.to_radians()));
        let (now, then) = (chest.inverse() * self.shaft.normalize_or(Vec3::Y), goal.inverse() * to.shaft.normalize_or(Vec3::Y));
        let back = smooth(((OVER.0 - now.z) / OVER.1).clamp(0.0, 1.0))
            * smooth(((self.grip.y - 1.1) / 0.2).clamp(0.0, 1.0))
            * smooth((then.z / 0.3).clamp(0.0, 1.0));
        if back <= 0.0 {
            return *to;
        }
        let hub = self.hips.with_y(0.0);
        let side = if self.left > 0.5 { -1.0 } else { 1.0 };
        let up = chest * Vec3::new(UP.x * side, UP.y, UP.z);
        to.with(|p| {
            p.grip = p.grip.lerp(hub + chest * Vec3::new(FRONT.x * side, FRONT.y, FRONT.z), back);
            p.shaft = p.shaft.normalize_or(up).lerp(up, back);
            // The elbow stays in front as well, or the wrist has to bend for a club that points back.
            let elbow = &mut p.hands[usize::from(self.left > 0.5)].elbow;
            *elbow = elbow.lerp(chest * Vec3::new(-0.4 * side, 0.3, 1.0), back);
            // The other hand lets go, in front of the chest.
            for (i, h) in p.hands.iter_mut().enumerate() {
                if self.hands[i].lock > h.lock {
                    let out = if i == 0 { 1.0 } else { -1.0 };
                    h.at = h.at.lerp(hub + chest * Vec3::new(out * ASIDE.x, ASIDE.y, ASIDE.z), back);
                }
            }
        })
    }
    pub fn with(mut self, f: impl FnOnce(&mut Pose)) -> Pose {
        f(&mut self);
        self
    }
    /// A club that stands on the ground, told like one that is held. Somebody of size `k` bows deeper to a short one.
    fn stood(&self, k: f32, ground: [f32; 2], slope: [Vec2; 2]) -> Pose {
        let on = self.stands.clamp(0.0, 1.0);
        if on <= 0.0 || self.long <= 0.0 {
            return *self;
        }
        let (long, down) = (self.long / k, self.shaft.normalize_or(Vec3::NEG_Y));
        let feet = self.feet[0].at.midpoint(self.feet[1].at);
        let rise = (slope[0] + slope[1]).dot((self.grip - feet).xz()) * 0.5;
        let head = self.grip.with_y((ground[0] + ground[1]) * 0.5 / k + rise + 0.02);
        self.with(|p| {
            p.grip = p.grip.lerp(head - down * long, on);
            p.chest.y += (0.98 - long).clamp(0.0, 0.2) * 90.0 * on;
            p.stands = 0.0;
        })
    }
    /// The same club held in the hand, `long` in this measure, instead of standing on the ground.
    pub fn lifted(&self, long: f32) -> Pose {
        let on = self.stands.clamp(0.0, 1.0);
        self.with(|p| {
            p.grip = p.grip.lerp(p.grip.with_y(0.02) - p.shaft.normalize_or(Vec3::NEG_Y) * long, on);
            p.stands = 0.0;
        })
    }

    /// The same for a left-handed player.
    pub fn mirror(&self) -> Pose {
        let x = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        let a = |v: Vec3| Vec3::new(-v.x, v.y, -v.z);
        let foot = |f: Foot| Foot { at: x(f.at), yaw: -f.yaw, heel: f.heel };
        let hand = |h: Hand| Hand { at: x(h.at), palm: x(h.palm), fingers: x(h.fingers), elbow: x(h.elbow), by: x(h.by), ..h };
        let mut face = self.face;
        face.swap(0, 1);
        Pose {
            hips: x(self.hips),
            hip: a(self.hip),
            chest: a(self.chest),
            look: x(self.look),
            tilt: -self.tilt,
            feet: [foot(self.feet[1]), foot(self.feet[0])],
            hands: [hand(self.hands[1]), hand(self.hands[0])],
            grip: x(self.grip),
            shaft: x(self.shaft),
            club_face: x(self.club_face),
            spread: self.spread,
            putt: self.putt,
            swing: self.swing,
            left: 1.0 - self.left,
            taut: self.taut,
            flat: self.flat,
            bank: self.bank,
            broad: self.broad,
            baton: self.baton,
            stands: self.stands,
            long: self.long,
            toe: -self.toe,
            over: self.over,
            root: x(self.root),
            root_yaw: -self.root_yaw,
            face,
            off: None,
            roll: None,
            own: self.own.mirror(),
        }
    }
}

/// Smooth curve through keyed poses.
pub fn play(keys: &[(f32, Pose)], t: f32) -> Pose {
    let n = keys.len();
    if n == 1 || t <= keys[0].0 {
        return keys[0].1;
    }
    if t >= keys[n - 1].0 {
        return keys[n - 1].1;
    }
    let i = keys.partition_point(|k| k.0 <= t).clamp(1, n - 1);
    let (a, b) = (&keys[i - 1], &keys[i]);
    let h = (b.0 - a.0).max(1e-4);
    let u = (t - a.0) / h;
    let (u2, u3) = (u * u, u * u * u);
    let (h00, h10, h01, h11) = (2.0 * u3 - 3.0 * u2 + 1.0, u3 - 2.0 * u2 + u, 3.0 * u2 - 2.0 * u3, u3 - u2);
    let mut p = Pose::sum(&[(&a.1, h00), (&b.1, h01)]);
    if i >= 2 {
        let c = &keys[i - 2];
        let k = h10 * h / (b.0 - c.0);
        p.add(&b.1, k);
        p.add(&c.1, -k);
    }
    if i + 1 < n {
        let d = &keys[i + 1];
        let k = h11 * h / (d.0 - a.0);
        p.add(&d.1, k);
        p.add(&a.1, -k);
    }
    // The curve swings past its keys, but nobody sinks into the ground, and a foot that stands does not slide.
    p.root.y = p.root.y.max(a.1.root.y.min(b.1.root.y));
    for (f, (a, b)) in p.feet.iter_mut().zip(a.1.feet.iter().zip(&b.1.feet)) {
        f.at.y = f.at.y.max(a.at.y.min(b.at.y));
        f.heel = f.heel.max(a.heel.min(b.heel));
        if a.at.y.max(b.at.y) < 0.01 {
            f.at = f.at.clamp(a.at.min(b.at), a.at.max(b.at));
            f.yaw = f.yaw.clamp(a.yaw.min(b.yaw), a.yaw.max(b.yaw));
        }
    }
    p
}

#[derive(Clone, Copy, Debug)]
struct Bone {
    parent: Option<usize>,
    local: Transform,
    pos: Vec3,
    rot: Quat,
}

/// The resting skeleton of one model.
#[derive(Clone, Debug)]
pub struct Skeleton {
    bones: Vec<Bone>,
    /// Size against the reference person.
    pub size: f32,
    pub arm: f32,
    /// Size of the clubs that fit: short people play shorter ones.
    pub fit: f32,
    ids: Ids,
    hands: Option<Hands>,
    body: Vec<Tube>,
    /// The underside of each shoe from the ball of the foot, and what goes with the toes.
    soles: [Vec<(Vec3, bool)>; 2],
    /// The chin, from the joint of the head.
    chin: Vec3,
}

/// Both hands at rest, and on the club: lead and trail hand for right and left
/// handed players, for a swing and for a putt.
#[derive(Clone, Debug)]
struct Hands {
    rest: [Shape; 2],
    on: [[[Hold; 2]; 2]; 2],
    /// The same with the hands apart, in steps of [`APART`], worked out when somebody first holds a club so.
    apart: [[OnceLock<Vec<[Hold; 2]>>; 2]; 2],
    /// The left and the right hand on a pole.
    pole: [Hold; 2],
    /// How the fingers of both turn from the hand in a fist.
    fist: [[[Quat; 3]; 5]; 2],
}

const APART: f32 = 0.03;

impl Hands {
    fn new(rest: [Shape; 2]) -> Self {
        let on = [0, 1].map(|left| {
            [Kind::Swing, Kind::Putt].map(|kind| {
                let (top, a, b) = (top(left == 1), left, 1 - left);
                let lead = rest[a].lead(side(a), top, kind, 0.0);
                [lead, rest[b].trail(side(b), top, kind, (&rest[a], &lead))]
            })
        });
        let pole = [0, 1].map(|s| rest[s].pole(side(s), top(false), 0.05 + 0.11 * s as f32));
        let fist = [0, 1].map(|s| {
            let hold = rest[s].fist(side(s), top(false));
            hold.fingers.map(|f| f.map(|q| hold.turn.inverse() * q))
        });
        Self { rest, on, apart: default(), pole, fist }
    }

    /// Lead and trail hand `spread` apart.
    fn apart(&self, left: usize, putt: usize, spread: f32) -> [Hold; 2] {
        let all = self.apart[left][putt].get_or_init(|| {
            let (top, a, b) = (top(left == 1), left, 1 - left);
            let down = self.on[left][putt][1].down;
            (0..16)
                .map(|i| i as f32 * APART)
                .map(|x| {
                    [
                        self.rest[a].lead(side(a), top, Kind::Swing, (x / 0.14).min(1.0)),
                        self.rest[b].split(side(b), top, down + x),
                    ]
                })
                .collect()
        });
        let at = (spread / APART).clamp(0.0, all.len() as f32 - 1.001);
        let (i, t) = (at as usize, at.fract());
        [0, 1].map(|h| all[i][h].mix(&all[i + 1][h], t))
    }
}

fn side(s: usize) -> f32 {
    if s == 0 { 1.0 } else { -1.0 }
}

/// The front of the grip, in the frame of the club.
fn top(left: bool) -> Vec3 {
    if left { Vec3::NEG_Z } else { Vec3::Z }
}

#[derive(Clone, Debug, Default)]
struct Ids {
    pelvis: usize,
    spine: [usize; 3],
    neck: usize,
    head: usize,
    eyes: [usize; 2],
    clavicle: [usize; 2],
    upper: [usize; 2],
    upper_twist: [usize; 2],
    lower: [usize; 2],
    lower_twist: [usize; 2],
    hand: [usize; 2],
    /// thumb, index, middle, ring, pinky; three joints each.
    fingers: Option<[[[usize; 3]; 5]; 2]>,
    thigh: [usize; 2],
    calf: [usize; 2],
    foot: [usize; 2],
    ball: [usize; 2],
    /// Down the back, and in front of each shoulder.
    hair: [Vec<usize>; 3],
    /// Round the hem of a skirt or a loose shirt.
    hem: Vec<usize>,
    /// A hat that can be taken off.
    hat: Option<usize>,
}

pub(super) fn euler(v: Vec3) -> Quat {
    // Lean first, then turn about the leaning spine.
    Quat::from_rotation_x(v.y.to_radians()) * Quat::from_rotation_z(-v.z.to_radians()) * Quat::from_rotation_y(v.x.to_radians())
}

/// Rotation that carries one pair of directions onto another.
fn turn(from: (Vec3, Vec3), to: (Vec3, Vec3)) -> Quat {
    let frame = |(a, b): (Vec3, Vec3)| {
        let x = a.normalize_or(Vec3::Y);
        let z = x.cross(b).normalize_or(x.any_orthonormal_vector());
        Mat3::from_cols(x, z.cross(x), z)
    };
    Quat::from_mat3(&(frame(to) * frame(from).transpose())).normalize()
}

impl Skeleton {
    /// `list` holds name, parent and resting transform, parents first.
    pub fn new(list: &[(String, Option<usize>, Transform)]) -> Option<Self> {
        let mut names: HashMap<String, usize> = default();
        let mut bones: Vec<Bone> = Vec::new();
        for (i, (name, parent, local)) in list.iter().enumerate() {
            let (p, r) = parent.map_or((Vec3::ZERO, Quat::IDENTITY), |p| (bones[p].pos, bones[p].rot));
            bones.push(Bone { parent: *parent, local: *local, pos: p + r * local.translation, rot: r * local.rotation });
            names.insert(name.clone(), i);
        }
        let id = |n: &str| names.get(n).copied();
        let two = |n: &str| Some([id(&format!("{n}_l"))?, id(&format!("{n}_r"))?]);
        let finger = |n: &str, s: &str| {
            let j = |k: usize| id(&format!("{n}_0{k}_{s}"));
            Some([j(1)?, j(2)?, j(3)?])
        };
        let hand = |s: &str| {
            Some([finger("thumb", s)?, finger("index", s)?, finger("middle", s)?, finger("ring", s)?, finger("pinky", s)?])
        };
        let hair = ["hair", "hairl", "hairr"].map(|n| (1..8).map_while(|i| id(&format!("{n}_0{i}"))).collect());
        let hem = (1..13).map_while(|i| id(&format!("hem_{i:02}"))).collect();
        let ids = Ids {
            pelvis: id("pelvis")?,
            spine: [id("spine_01")?, id("spine_02")?, id("spine_03")?],
            neck: id("neck_01")?,
            head: id("head")?,
            eyes: two("eye").unwrap_or([id("head")?; 2]),
            clavicle: two("clavicle")?,
            upper: two("upperarm")?,
            upper_twist: two("upperarm_twist").or_else(|| two("upperarm"))?,
            lower: two("lowerarm")?,
            lower_twist: two("lowerarm_twist").or_else(|| two("lowerarm"))?,
            hand: two("hand")?,
            fingers: hand("l").zip(hand("r")).map(|(l, r)| [l, r]),
            thigh: two("thigh")?,
            calf: two("calf")?,
            foot: two("foot")?,
            ball: two("ball")?,
            hair,
            hem,
            hat: id("hat"),
        };
        let size = bones[ids.pelvis].pos.y / HIP;
        let arm =
            bones[ids.upper[0]].pos.distance(bones[ids.lower[0]].pos) + bones[ids.lower[0]].pos.distance(bones[ids.hand[0]].pos);
        // How high the wrists hang.
        let wrists = bones[ids.upper[0]].pos.y - arm;
        let fit = (1.0 - (0.885 - wrists) / 0.35).clamp(0.80, 1.05 + ((wrists - 1.10) * 1.5).clamp(0.0, 0.10));
        // Short arms on a small person do not ask for a long club.
        let fit = fit.min(size * 1.02);
        let mut me = Self {
            bones,
            size,
            arm,
            fit,
            ids,
            hands: None,
            body: vec![],
            soles: default(),
            chin: Vec3::new(0.0, -0.10, 0.08) * size,
        };
        me.hands = me.ids.fingers.map(|all| {
            Hands::new([0, 1].map(|s| {
                let (f, a, n, long) = me.palm(s);
                let wrist = me.bones[me.ids.hand[s]].pos;
                let joints = [0, 1, 2, 3, 4].map(|i| {
                    let [a, b, c] = all[s][i].map(|j| me.bones[j].pos - wrist);
                    // The last bone has no end: it is as long as such fingertips are.
                    [a, b, c, c + (c - b).normalize_or(f) * long * [0.29, 0.26, 0.25, 0.26, 0.20][i]]
                });
                Shape { axes: [f, a, n], long, joints, fit }
            }))
        });
        Some(me)
    }

    /// Measures the body: `skin` holds points of the resting model and the bone each one follows most.
    pub fn wear(&mut self, skin: &[(Vec3, usize)]) {
        let (b, id) = (&self.bones, &self.ids);
        let [_, low, high] = id.spine;
        let arm = |s: usize, l: usize| (Part::Arm(s, l), if l == 0 { id.upper[s] } else { id.lower[s] });
        let mut parts: Vec<((Part, usize), &str, Vec3, Vec<usize>)> = vec![
            ((Part::Bone(id.pelvis), id.pelvis), "hips", Vec3::Y, [vec![id.pelvis, id.spine[0]], id.hem.clone()].concat()),
            ((Part::Bone(low), low), "waist", Vec3::Y, vec![low]),
            ((Part::Bone(high), high), "chest", Vec3::Y, vec![high, id.clavicle[0], id.clavicle[1]]),
            ((Part::Bone(id.neck), id.neck), "neck", Vec3::Y, vec![id.neck]),
            ((Part::Bone(id.head), id.head), "head", Vec3::Y, vec![id.head, id.eyes[0], id.eyes[1]]),
        ];
        let way = |a: usize, c: usize| b[c].pos - b[a].pos;
        for s in 0..2 {
            let (t, c, f) = (id.thigh[s], id.calf[s], id.foot[s]);
            parts.push(((Part::Bone(t), t), "thigh", way(t, c), vec![t]));
            parts.push(((Part::Bone(c), c), "calf", way(c, f), vec![c]));
            parts.push(((Part::Bone(f), f), "foot", way(f, id.ball[s]), vec![f, id.ball[s]]));
            let (u, l) = (id.upper[s], id.lower[s]);
            parts.push((arm(s, 0), "arm", way(u, l), vec![u, id.upper_twist[s]]));
            parts.push((arm(s, 1), "forearm", way(l, id.hand[s]), vec![l, id.lower_twist[s]]));
        }
        for h in id.hair.iter().flatten() {
            parts.push(((Part::Bone(*h), *h), "hair", b[*h].rot * Vec3::Y, vec![*h]));
        }
        let ahead =
            skin.iter().filter(|p| p.1 == id.head).map(|p| p.0 - b[id.head].pos).filter(|p| p.x.abs() < 0.012 && p.z > 0.07);
        self.chin = ahead.reduce(|a, b| if b.y < a.y { b } else { a }).unwrap_or(self.chin);
        for s in 0..2 {
            // The lowest points of the shoe, one for each two centimetres.
            let mut low = std::collections::HashMap::new();
            for (p, bone) in skin.iter().filter(|p| p.1 == id.foot[s] || p.1 == id.ball[s]) {
                let q = *p - b[id.ball[s]].pos;
                let old = low.entry(((q.x / 0.02) as i32, (q.z / 0.02) as i32, *bone)).or_insert(q);
                if q.y < old.y {
                    *old = q;
                }
            }
            self.soles[s] = low.into_iter().map(|((_, _, bone), q)| (q, bone == id.ball[s])).collect();
        }
        self.body = parts
            .iter()
            .filter_map(|((part, bone), name, along, own)| {
                let list: Vec<Vec3> = skin.iter().filter(|s| own.contains(&s.1)).map(|s| s.0 - b[*bone].pos).collect();
                Tube::new(*part, name, *along, &list)
            })
            .collect();
    }

    /// How an arm is bent, for the tests.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn limb(&self, s: &Solved, side: usize) -> Limb {
        let (b, id) = (&self.bones, &self.ids);
        let mut now: Vec<Transform> = vec![];
        for (i, t) in s.bones.iter().enumerate() {
            now.push(b[i].parent.map_or(*t, |p| now[p] * *t));
        }
        let turn = |i: usize| (now[i].rotation * b[i].rot.inverse()).normalize();
        let (u, l, h) = (id.upper[side], id.lower[side], id.hand[side]);
        let way = |a: usize, c: usize| (now[c].translation - now[a].translation).normalize();
        let rest = |a: usize, c: usize| (b[c].pos - b[a].pos).normalize();
        let (up, fore) = (way(u, l), way(l, h));
        let line = way(u, h);
        let out = up.reject_from(line).normalize_or(Vec3::NEG_Y);
        let axes = self.hands.as_ref().map_or([Vec3::NEG_Y, Vec3::Z, Vec3::X], |a| a.rest[side].axes);
        let [f, a, n] = axes.map(|x| turn(h) * x);
        let (bend, cock) = (fore.dot(n), -fore.dot(a));
        let k = fore.dot(f).clamp(-1.0, 1.0).acos() / bend.hypot(cock).max(1e-5);
        let frame = |l: Vec3, x: Vec3| {
            let x = x.reject_from(l).normalize();
            Mat3::from_cols(l, x, l.cross(x))
        };
        let was = frame(rest(l, h), rest(u, l).cross(rest(l, h)));
        let arm = Quat::from_mat3(&(frame(fore, up.cross(fore).normalize_or(Vec3::X)) * was.transpose()));
        let hand = arm.inverse() * turn(h);
        let twist = 2.0 * hand.xyz().dot(rest(l, h)).atan2(hand.w);
        Limb {
            elbow: now[l].translation,
            flex: up.angle_between(fore).to_degrees(),
            down: out.angle_between(Vec3::NEG_Y.reject_from(line).normalize_or(out)).to_degrees(),
            twist: ((twist + PI).rem_euclid(TAU) - PI).to_degrees(),
            bend: (bend * k).to_degrees(),
            cock: (cock * k).to_degrees(),
        }
    }

    /// Where a knee is.
    #[cfg(test)]
    pub fn knee(&self, s: &Solved, h: usize) -> Vec3 {
        let mut now: Vec<Transform> = vec![];
        for (i, t) in s.bones.iter().enumerate() {
            now.push(self.bones[i].parent.map_or(*t, |p| now[p] * *t));
        }
        now[self.ids.calf[h]].translation
    }

    /// How far the knees are bent, degrees, the middle of both.
    pub fn knees(&self, s: &Solved) -> f32 {
        let (b, id) = (&self.bones, &self.ids);
        let mut now: Vec<Transform> = vec![];
        for (i, t) in s.bones.iter().enumerate() {
            now.push(b[i].parent.map_or(*t, |p| now[p] * *t));
        }
        let at = |i: usize| now[i].translation;
        let bend = |h: usize| (at(id.calf[h]) - at(id.thigh[h])).angle_between(at(id.foot[h]) - at(id.calf[h]));
        (bend(0) + bend(1)).to_degrees() * 0.5
    }

    /// Free space at the ball, metres: from the hands to hips and thighs, and from the club to shoes and shins.
    pub fn room(&self, pose: &Pose, s: &Solved, long: f32, toe: f32) -> [f32; 2] {
        let club = |p: Vec3| s.grip + s.club * p;
        let fingers = (0..2).filter_map(|h| Some((self.shape(h)?, self.hold(pose, h)?))).flat_map(|(shape, hold)| {
            let bones = shape.parts(&hold, &[0, 1, 2, 3, 4]);
            bones.into_iter().flat_map(|(a, b, thick)| [(a, thick), (b, thick)]).collect::<Vec<_>>()
        });
        let hands = fingers.map(|(p, thick)| (club(p), thick)).chain([(s.grip, 0.014)]);
        let heel = -0.03 * toe.signum();
        let head = [heel, 0.0, toe * 0.5, toe].map(|z| (club(Vec3::new(0.0, -long, z)), 0.024));
        let shaft = (6..20).map(|i| (club(Vec3::NEG_Y * long * i as f32 / 20.0), 0.008));
        [
            body::air(&self.body, &s.placed, &["hips", "thigh"], hands),
            body::air(&self.body, &s.placed, &["foot", "calf", "thigh"], head.into_iter().chain(shaft)),
        ]
    }

    /// Free space between the middle of each arm, from below the armpit to half way down the forearm, and the shirt, metres.
    pub fn arms_free(&self, s: &Solved) -> [f32; 2] {
        [0, 1].map(|h| {
            let (elbow, wrist) = (self.limb(s, h).elbow, s.hands[h]);
            let upper = (4..=10).map(|i| s.shoulders[h].lerp(elbow, i as f32 * 0.1));
            let line = upper.chain((1..=5).map(|i| elbow.lerp(wrist, i as f32 * 0.1)));
            body::air(&self.body, &s.placed, &["chest", "waist"], line.map(|p| (p, 0.0)))
        })
    }

    #[cfg_attr(not(test), allow(dead_code))]
    pub fn tubes(&self) -> &[Tube] {
        &self.body
    }

    /// The middle of a ball between the fingers of a hand.
    pub fn between_fingers(&self, s: &Solved, side: usize) -> Vec3 {
        let (fingers, _, palm, long) = self.palm(side);
        let hand = s.palms[side];
        Vec3::from(hand.translation)
            + hand.transform_vector3(fingers) * long * PINCH.0
            + hand.transform_vector3(palm) * long * PINCH.1
    }

    /// Works out how the hands lie apart on a club, which takes a phone a third of a picture. For whoever holds it so.
    pub fn split_hands(&self) {
        for (left, putt) in [(0, 0), (0, 1), (1, 0), (1, 1)] {
            self.hands.as_ref().map(|h| h.apart(left, putt, 0.0));
        }
    }

    /// Whether that is done.
    #[cfg(test)]
    pub fn hands_split(&self) -> bool {
        self.hands.as_ref().is_some_and(|h| h.apart.iter().flatten().all(|a| a.get().is_some()))
    }

    /// How a hand holds the club now, in the frame of the club.
    pub fn hold(&self, pose: &Pose, s: usize) -> Option<Hold> {
        let h = self.hands.as_ref()?;
        if pose.over > 0.5 {
            return Some(h.pole[s]);
        }
        let left = pose.left > 0.5;
        let lead = usize::from(left);
        let putt = usize::from(pose.putt > 0.5);
        let hand = usize::from(s != lead);
        Some(if pose.spread > 0.001 { h.apart(lead, putt, pose.spread)[hand] } else { h.on[lead][putt][hand] })
    }

    #[allow(dead_code)]
    pub fn shape(&self, s: usize) -> Option<&Shape> {
        Some(&self.hands.as_ref()?.rest[s])
    }

    fn palm(&self, s: usize) -> (Vec3, Vec3, Vec3, f32) {
        let i = &self.ids;
        let p = |b: usize| self.bones[b].pos;
        let side = if s == 0 { 1.0 } else { -1.0 };
        let Some(all) = i.fingers else {
            // Far people have mittens: thumbs forward, fingers in line with the bone.
            let f = self.bones[i.hand[s]].rot * Vec3::Y;
            let across = Vec3::Z.reject_from(f).normalize();
            return (f, across, f.cross(across) * side, 0.09 * self.size);
        };
        let [_, index, middle, _, pinky] = all[s];
        let f = p(middle[0]) - p(i.hand[s]);
        let fingers = f.normalize();
        let across = (p(index[0]) - p(pinky[0])).reject_from(fingers).normalize();
        let n = fingers.cross(across) * side;
        (fingers, across, n, f.length())
    }

    /// Elbow and wrist of an arm, and the way the elbow points. `both`: how much of the club is held with two hands,
    /// which keep the elbows down.
    fn arm_to(&self, s: usize, shoulder: Vec3, wrist: Vec3, chest: Quat, h: &Hand, both: f32) -> (Vec3, Vec3, Vec3) {
        let (b, id) = (&self.bones, &self.ids);
        let len = (b[id.upper[s]].pos.distance(b[id.lower[s]].pos), b[id.lower[s]].pos.distance(b[id.hand[s]].pos));
        // A hand on the club goes where the club is.
        let round = past(chest.inverse() * (wrist - shoulder), side(s), len, 1.0 - h.lock.clamp(0.0, 1.0));
        let wrist = wrist.lerp(shoulder + chest * round, 1.0 - both);
        let two = Vec3::new(side(s) * (0.45 - 0.30 * h.lock.clamp(0.0, 1.0)), -0.75, -0.50);
        let way = chest.inverse() * (wrist - shoulder).normalize_or(Vec3::NEG_Y);
        let fold = smooth(((1.0 - wrist.distance(shoulder) / (len.0 + len.1)) / 0.55).clamp(0.0, 1.0));
        // The forearm goes along with the hand, and a move may ask for more. That shifts an elbow, but never as far as
        // to leave it without a way.
        let hand = h.fingers.normalize_or_zero() * ALONG * (1.0 - h.lock.clamp(0.0, 1.0));
        let shift = (chest.inverse() * (h.elbow - hand)).reject_from(way);
        let free = elbow_way(side(s), way, fold) + shift * HINT / (HINT * HINT + shift.length_squared()).sqrt();
        let pole = (chest * free.lerp(two, both) + h.elbow * both).normalize_or(Vec3::NEG_Y);
        let (elbow, wrist) = two_bone(shoulder, wrist, len, pole);
        (elbow, wrist, pole)
    }

    /// A hand no further from its forearm than a wrist bends and a forearm turns. A wrist is `straight` behind a fist.
    fn eased(&self, s: usize, upper: Vec3, fore: Vec3, hand: Quat, straight: f32) -> Quat {
        let (f, a, n, _) = self.palm(s);
        let axes = self.shape(s).map_or([f, a, n], |shape| shape.axes);
        let [f, a, n] = axes.map(|x| hand * x);
        let all = fore.angle_between(f);
        let (bend, cock) = (fore.dot(n), -fore.dot(a));
        let k = all / bend.hypot(cock).max(1e-5);
        let (bend, cock) = (bend * k, cock * k);
        let far = (bend / if bend > 0.0 { WRIST.0 } else { WRIST.1 }).hypot(cock / if cock > 0.0 { WRIST.2 } else { WRIST.3 });
        let far = far / (1.0 - 0.75 * straight);
        let (b, c) = (bend / far.max(1.0), cock / far.max(1.0));
        let all = b.hypot(c);
        let to = f * all.cos() + (n * b - a * c) * (all.sin() / all.max(1e-5));
        let hand = Quat::from_rotation_arc(to.normalize_or(fore), fore) * hand;
        // With the thumb towards the shoulder a forearm is not turned at all. A hand quite the wrong way round comes back
        // to that from either side, so it never flips from one end to the other.
        let (zero, thumb) = ((-upper).reject_from(fore), (hand * axes[1]).reject_from(fore));
        let turned = zero.cross(thumb).dot(fore).atan2(zero.dot(thumb));
        let most = turned.signum() * turned.abs().min(ROLL).min(ROLL * (PI - turned.abs()) / 0.6);
        let sure =
            smooth(((zero.length() - 0.10) / 0.25).clamp(0.0, 1.0)) * smooth(((thumb.length() - 0.10) / 0.25).clamp(0.0, 1.0));
        (Quat::from_axis_angle(fore, (most - turned) * sure) * hand).normalize()
    }

    /// Bone transforms for a pose. `ground` is the height under each foot, and
    /// `reach` pulls the club closer when the arms are too short.
    pub fn solve(&self, pose: &Pose, ground: [f32; 2], hair: [Vec2; 2]) -> Solved {
        self.solve_on(pose, ground, [Vec2::ZERO; 2], hair)
    }

    /// The next frame of a move. The club goes where wrists and body let it, the same place in every frame of
    /// a pose that is held. Where that place jumps, to the other side of an arm for example, the club goes there
    /// at an even pace. `rate` tells a swing from other moves.
    #[allow(clippy::too_many_arguments)]
    pub fn go_on(
        &self,
        whole: &Pose,
        pose: &mut Pose,
        ground: [f32; 2],
        slope: [Vec2; 2],
        hair: [Vec2; 2],
        rate: f32,
        dt: f32,
    ) -> Solved {
        let whole = &whole.stood(self.size, ground, slope);
        let fast = if rate < 50.0 { 1.0 } else { 3.0 };
        let last = pose.roll.map(|r| (r, TURN * fast * dt));
        let mut s = self.pose(whole, ground, slope, hair, last);
        let old = pose.off.filter(|_| whole.long > 0.0);
        if let Some(old) =
            old.filter(|o| o.0.angle_between(s.push.0) > TURN * fast * dt || o.1.distance(s.push.1) > SHIFT * fast * dt)
        {
            // A step on the way there, with no more than the body in the way.
            let (turn, way) = ((s.push.0 * old.0.inverse()).normalize(), s.push.1 - old.1);
            let part = |far: f32, most: f32| (most * fast * dt / far.max(1e-6)).min(1.0);
            let part = part(old.0.angle_between(s.push.0), TURN).min(part(way.length(), SHIFT)).min(1.0 - (-dt * rate).exp());
            let kept = (Quat::IDENTITY.slerp(turn, part) * old.0, old.1 + way * part);
            let from = whole.with(|p| {
                p.grip += kept.1 / self.size;
                p.shaft = kept.0 * p.shaft.normalize_or(Vec3::NEG_Y);
                p.club_face = kept.0 * p.club_face;
                p.taut = 0.0;
            });
            s = self.pose(&from, ground, slope, hair, last);
            s.push = ((s.push.0 * kept.0).normalize(), s.push.1 + kept.1);
        }
        pose.off = (whole.long > 0.0).then_some(s.push);
        pose.roll = (whole.long > 0.0).then_some(s.roll);
        s
    }

    /// On uneven ground: its height under each foot, and how much it rises there per metre along x and z.
    pub fn solve_on(&self, pose: &Pose, ground: [f32; 2], slope: [Vec2; 2], hair: [Vec2; 2]) -> Solved {
        self.pose(&pose.stood(self.size, ground, slope), ground, slope, hair, None)
    }

    /// `last`: how a hand alone had rolled the club, and how far it may roll it now.
    fn pose(&self, pose: &Pose, ground: [f32; 2], slope: [Vec2; 2], hair: [Vec2; 2], last: Option<(f32, f32)>) -> Solved {
        let b = &self.bones;
        let id = &self.ids;
        let k = self.size;
        let n = b.len();
        // Turn of every bone from rest, in model space.
        let mut d: Vec<Option<Quat>> = vec![None; n];
        let mut at: Vec<Vec3> = b.iter().map(|x| x.pos).collect();

        // On a slope a player's hips go with the ground, from one foot to the other.
        let apart = (pose.feet[0].at.x - pose.feet[1].at.x).abs().max(0.3) * k;
        let slant = ((ground[0] - ground[1]) / apart).clamp(-0.2, 0.2) * pose.swing;
        let hip = euler(pose.hip - Vec3::Z * slant.atan().to_degrees());
        let drop = ground[0].min(ground[1]).max(-0.35) * 0.5 + ground[0].max(ground[1]).min(0.35) * 0.5;
        let sloping = (slant.abs() / 0.05).min(1.0);
        at[id.pelvis] = b[id.pelvis].pos + pose.hips * k + Vec3::new(0.0, drop, sloping * 0.032 * k);
        // The sole lies on the ground, and no part of the shoe goes into it.
        let shoes = [0, 1].map(|s| {
            let f = &pose.feet[s];
            let (ifo, ib) = (id.foot[s], id.ball[s]);
            let up = Vec3::new(-slope[s].x, 1.0, -slope[s].y).normalize();
            let yaw = Quat::from_rotation_y(f.yaw.to_radians());
            let turned = Quat::from_rotation_arc(Vec3::Y, up) * yaw;
            let foot = turned * Quat::from_rotation_x(f.heel.to_radians());
            let front = turned * Quat::from_rotation_x((f.heel * 0.12).to_radians());
            let low =
                self.soles[s].iter().map(|(p, toes)| (if *toes { front } else { foot } * *p).dot(up)).fold(f32::MAX, f32::min);
            let high = if low < f32::MAX { b[ib].pos.y.max(-low) } else { b[ib].pos.y };
            let toe = f.at * k + Vec3::Y * ground[s] + up * high;
            (yaw, foot, front, toe + foot * (b[ifo].pos - b[ib].pos))
        });
        // The hips come down until both feet reach the ground they stand on.
        let deeper = [0, 1].map(|s| {
            let (it, ic, ifo) = (id.thigh[s], id.calf[s], id.foot[s]);
            let long = (b[it].pos.distance(b[ic].pos) + b[ic].pos.distance(b[ifo].pos)) * 0.995;
            let v = at[id.pelvis] + hip * (b[it].pos - b[id.pelvis].pos) - shoes[s].3;
            let most = (long * long - v.xz().length_squared()).max(0.0).sqrt();
            (v.y - most).max(0.0) * (1.0 - pose.feet[s].at.y / 0.06).clamp(0.0, 1.0)
        });
        let deeper = deeper[0].max(deeper[1]).min(0.25);
        at[id.pelvis].y -= deeper;
        // He makes up for that with a straighter back, so that the arms still hang.
        let up = deeper * sloping * 0.6 / (0.42 * k * pose.chest.y.to_radians().sin().max(0.4));
        let chest = euler(pose.chest - Vec3::Y * up.min(0.12).to_degrees());
        d[id.pelvis] = Some(hip);
        for (i, s) in id.spine.iter().enumerate() {
            d[*s] = Some(hip.slerp(chest, [0.30, 0.66, 1.0][i]));
        }
        let place = |at: &mut Vec<Vec3>, d: &[Option<Quat>], i: usize| {
            if let Some(p) = b[i].parent {
                at[i] = at[p] + d[p].unwrap_or(Quat::IDENTITY) * (b[i].pos - b[p].pos);
            }
        };
        for s in id.spine {
            place(&mut at, &d, s);
        }
        // Head: looks along `look`, half upright and half with the chest.
        place(&mut at, &d, id.neck);
        let ahead = chest * Vec3::Z;
        let look = pose.look.normalize_or(ahead);
        // A neck turns only so far.
        let far = ahead.angle_between(look);
        let look = if far > 1.45 { ahead.slerp_to(look, 1.45 / far) } else { look };
        let up = (Vec3::Y + chest * Vec3::Y * 0.7).normalize();
        let head = turn((Vec3::Z, Vec3::Y), (look, up)) * Quat::from_rotation_z(-pose.tilt.to_radians());
        d[id.neck] = Some(chest.slerp(head, 0.42));
        place(&mut at, &d, id.head);
        d[id.head] = Some(head);
        // A hand at the chin.
        let chin = at[id.head] + head * self.chin;
        let pose = &pose.with(|p| {
            for h in &mut p.hands {
                h.at = h.at.lerp((chin + head * h.by * k) / k, h.chin.clamp(0.0, 1.0));
            }
        });
        for (chain, i, h) in id.hair.iter().flat_map(|c| c.iter().enumerate().map(move |(i, h)| (c, i, h))) {
            let s = [0.35, 0.65, 0.85, 1.0].get(i).copied().unwrap_or(1.0);
            // The ends come after the roots.
            let hair = hair[0].lerp(hair[1], i as f32 / (chain.len() - 1).max(1) as f32);
            let hang = Quat::from_rotation_x(hair.x * s) * Quat::from_rotation_z(hair.y * s);
            // Long hair hangs down whatever the head does.
            let next = chain.get(i + 1).copied();
            let lie = next.map_or(b[*h].rot * Vec3::Y, |n| (b[n].pos - b[*h].pos).normalize_or(Vec3::Y));
            let now = head * hang * lie;
            let fall = if chain.len() > 2 { [0.35, 0.75, 0.9, 0.95].get(i).copied().unwrap_or(0.95) } else { 0.0 };
            let rest = hang * lie;
            let droop = Quat::IDENTITY.slerp(Quat::from_rotation_arc(now, now.slerp_to(rest, 1.0)), fall);
            d[*h] = Some(droop * head * hang);
            place(&mut at, &d, *h);
        }

        // Legs.
        for s in 0..2 {
            let (it, ic, ifo, ib) = (id.thigh[s], id.calf[s], id.foot[s], id.ball[s]);
            place(&mut at, &d, it);
            let (yaw, foot, front, ankle) = shoes[s];
            let len = (b[it].pos.distance(b[ic].pos), b[ic].pos.distance(b[ifo].pos));
            // Knees bend forwards, and to the ground when lying on the front.
            let prone = ((-(hip * Vec3::Z).y - 0.96) * 40.0).clamp(0.0, 1.0);
            let pole = (yaw * Vec3::Z * (1.0 - prone) + hip * Vec3::Z * (0.4 + prone)).normalize_or(Vec3::Z);
            let (knee, ankle) = two_bone(at[it], ankle, len, pole);
            let u = (knee - at[it]).normalize();
            let l = (ankle - knee).normalize();
            let side_axis = u.cross(l).normalize_or(pole.cross(u) * -1.0).normalize_or(Vec3::X);
            let u0 = (b[ic].pos - b[it].pos).normalize();
            let l0 = (b[ifo].pos - b[ic].pos).normalize();
            let side0 = Vec3::X;
            let q = if side_axis.dot(yaw * Vec3::X) >= 0.0 { side_axis } else { -side_axis };
            d[it] = Some(turn((u0, side0), (u, q)));
            d[ic] = Some(turn((l0, side0), (l, q)));
            at[ic] = knee;
            at[ifo] = ankle;
            d[ifo] = Some(foot);
            d[ib] = Some(front);
        }

        // Two hands on a club.
        let both = smooth(pose.hands[0].lock.min(pose.hands[1].lock).clamp(0.0, 1.0)) * (1.0 - pose.over.clamp(0.0, 1.0));

        // The shoulders give way again where the hands go up over them.
        let round = both.max(pose.swing.clamp(0.0, 1.0))
            * (1.0 - (pose.spread / 0.10).min(1.0))
            * (1.0 - pose.broad.clamp(0.0, 1.0))
            * (1.0 - smooth(((pose.grip.y - HIGH) / 0.30).clamp(0.0, 1.0)));

        // Shoulders first, so the club can be brought within reach of both arms.
        let mut shoulder = [Vec3::ZERO; 2];
        let mut blade = [chest; 2];
        for s in 0..2 {
            place(&mut at, &d, id.clavicle[s]);
            let c = id.clavicle[s];
            let rest = b[id.upper[s]].pos - b[c].pos;
            let aim = if pose.hands[s].lock > 0.5 { pose.grip } else { pose.hands[s].at } * k;
            let want = (chest.inverse() * (aim - at[c])).normalize_or(rest);
            // The shoulder blade follows the arm part of the way.
            let lift = Quat::from_rotation_arc(rest.normalize(), want);
            let (axis, angle) = lift.to_axis_angle();
            let q = Quat::from_axis_angle(axis, (angle * 0.20).min(0.42));
            // With both hands on a club the shoulders come round to the front, and the arms in front of the chest.
            let q = Quat::from_rotation_y(-side(s) * ROUND * round * (1.0 - 0.45 * pose.putt)) * q;
            blade[s] = chest * q;
            d[c] = Some(blade[s]);
            shoulder[s] = at[c] + chest * q * rest;
        }
        let shaft = pose.shaft.normalize_or(Vec3::NEG_Y);
        let club_face = pose.club_face.reject_from(shaft).normalize_or(shaft.any_orthonormal_vector());
        // Between standing and a swing the club comes round the front too.
        let swing = pose.swing.clamp(0.0, 1.0);
        let mut grip = (pose.grip + Vec3::Z * AHEAD * 4.0 * swing * (1.0 - swing)) * k;
        let palm = [self.palm(0), self.palm(1)];
        let mut club = turn((Vec3::NEG_Y, Vec3::X), (shaft, club_face));
        let mut holds = [0, 1].map(|s| if pose.hands[s].lock > 0.0 { self.hold(pose, s) } else { None });
        let locked = |s: usize| pose.hands[s].lock > 0.5;
        let lead = usize::from(pose.left > 0.5);
        // The hand that carries the club: the lead hand, but for a club held in the other one.
        let lead = if locked(1 - lead) && !locked(lead) { 1 - lead } else { lead };
        let tied = both.max(swing);
        let mut rolled = 0.0;
        // An upright pole is held with the thumbs up, and round as it is each hand takes it from its own side.
        let pole = pose.over > 0.5;
        if let (true, Some(hands)) = (pole, &self.hands) {
            for s in 0..2 {
                let Some(hold) = holds[s].as_mut() else { continue };
                let middle = Vec3::NEG_Y * hold.down;
                let (elbow, wrist, _) = self.arm_to(s, shoulder[s], grip + club * middle, chest, &pose.hands[s], tied);
                let up = Quat::from_rotation_x(PI);
                let fore = (club.inverse() * (wrist - elbow)).with_y(0.0);
                let fingers = (up * hold.turn * hands.rest[s].axes[0]).with_y(0.0);
                let turn = Quat::from_rotation_arc(fingers.normalize_or(Vec3::Z), fore.normalize_or(Vec3::Z)) * up;
                hold.wrist = middle + turn * (hold.wrist - middle);
                hold.turn = turn * hold.turn;
                for q in hold.fingers.iter_mut().flatten() {
                    *q = turn * *q;
                }
            }
        }
        // One hand alone takes hold so that its wrist is at ease: the club rolls in it.
        if let (Some(hold), Some(hands), true) = (&holds[lead], &self.hands, locked(lead) && !pole) {
            // On the way into a swing it is done with that before the other one has taken hold.
            let alone = 1.0 - smooth((pose.hands[1 - lead].lock * if pose.swing > 0.0 { 1.5 } else { 1.0 }).clamp(0.0, 1.0));
            let down = club * Vec3::NEG_Y;
            let [f, a, _] = hands.rest[lead].axes.map(|x| club * hold.turn * x);
            let over = {
                let middle = grip + down * hold.down;
                let elbow = self.arm_to(lead, shoulder[lead], middle, chest, &pose.hands[lead], tied).0;
                let fore = (middle - elbow).normalize_or(Vec3::Z) + chest * Vec3::Z * 0.25;
                let hand = f.reject_from(down);
                hand.cross(fore).dot(down).atan2(hand.dot(fore))
            };
            let mut roll = 0.0;
            // The wrist goes along with the hand, and the arm with it.
            for _ in 0..3 {
                let wrist = grip + Quat::from_axis_angle(down, roll) * (club * hold.wrist);
                let (elbow, wrist, _) = self.arm_to(lead, shoulder[lead], wrist, chest, &pose.hands[lead], tied);
                let fore = (wrist - elbow).normalize_or(Vec3::Z);
                // Fingers along the forearm, thumb towards the shoulder: the one turn that comes nearest to both.
                let thumb = (shoulder[lead] - elbow).normalize_or(Vec3::Y).reject_from(fore);
                let pairs = [(f, fore, 1.0), (a, thumb, THUMB)];
                let (x, y) = pairs.iter().fold((0.0, 0.0), |(x, y), (is, want, w)| {
                    let (is, want) = (is.reject_from(down), want.reject_from(down));
                    (x + is.dot(want) * w, y + is.cross(want).dot(down) * w)
                });
                roll = y.atan2(x);
            }
            // From there downhill to where both are most at ease, in even steps.
            let axes = hands.rest[lead].axes.map(|x| club * hold.turn * x);
            let strain = |roll: f32| {
                let q = Quat::from_axis_angle(down, roll);
                let wrist = grip + q * (club * hold.wrist);
                let (elbow, wrist, _) = self.arm_to(lead, shoulder[lead], wrist, chest, &pose.hands[lead], tied);
                let way = |from: Vec3, to: Vec3| (to - from).normalize_or(Vec3::NEG_Y);
                strain(way(shoulder[lead], elbow), way(elbow, wrist), axes.map(|x| q * x))
            };
            let settle = |mut roll: f32| {
                for i in 0..EASE {
                    let slope = (strain(roll + 0.02) - strain(roll - 0.02)) / 0.04;
                    let most = 0.16 * (1.0 - i as f32 / EASE as f32);
                    roll -= (slope * 0.06).clamp(-most, most);
                }
                // A valley may be sharp: close in on its lowest place from both sides.
                let (mut lo, mut hi) = (roll - 0.12, roll + 0.12);
                for _ in 0..16 {
                    let third = (hi - lo) / 3.0;
                    if strain(lo + third) < strain(hi - third) { hi -= third } else { lo += third }
                }
                (lo + hi) * 0.5
            };
            roll = settle(roll);
            // The hand stays as it is unless another way is much better.
            if let Some((old, _)) = last.filter(|_| alone > 0.99) {
                let old = settle(old);
                roll = if strain(old) < strain(roll) + 0.5 { old } else { roll };
            }
            // A club over the shoulder lies in the hand with the fingers along the forearm.
            let back = smooth(((-0.15 - (chest.inverse() * down).z) / 0.35).clamp(0.0, 1.0));
            let roll = roll + ((over - roll + PI).rem_euclid(TAU) - PI) * back;
            let roll = (roll + PI).rem_euclid(TAU) - PI;
            rolled = roll * alone * (1.0 - pose.baton.clamp(0.0, 1.0));
        }
        if !pole {
            let down = club * Vec3::NEG_Y;
            if let Some((old, most)) = last {
                let way = (rolled - old + PI).rem_euclid(TAU) - PI;
                // Softly, or the head of a held club jerks when the hand shifts its hold.
                let soft = SHIFTS.0 + SHIFTS.1 * smooth(((way.abs() - 0.6) / 0.8).clamp(0.0, 1.0));
                let way = way * (1.0 - (-most * soft).exp());
                rolled = (old + way.clamp(-most, most) + PI).rem_euclid(TAU) - PI;
            }
            club = (Quat::from_axis_angle(down, rolled) * club).normalize();
        }
        // A club that is twirled turns in the fingers: the hand stays as the forearm has it, round the same place of the grip.
        let twirl = pose.baton.clamp(0.0, 1.0) * (1.0 - smooth(((pose.hands[1 - lead].lock - 0.8) / 0.2).clamp(0.0, 1.0)));
        if let (Some(hold), Some(hands), true) = (holds[lead].as_mut(), &self.hands, twirl > 0.0 && locked(lead)) {
            let middle = Vec3::NEG_Y * hold.down;
            let shape = hands.rest[lead].axes;
            let to_middle = hold.turn.inverse() * (middle - hold.wrist);
            let mut still = club * hold.turn;
            for _ in 0..3 {
                let wrist = grip + club * middle - still * to_middle;
                let (elbow, wrist, _) = self.arm_to(lead, shoulder[lead], wrist, chest, &pose.hands[lead], tied);
                let fore = (wrist - elbow).normalize_or(Vec3::X);
                let thumb = (Vec3::Y + chest * Vec3::Z * 0.6).reject_from(fore).normalize_or(fore.any_orthonormal_vector());
                still = turn((shape[0], shape[1]), (fore, thumb));
            }
            let (still, was) = (club.inverse() * still, hold.turn);
            hold.turn = was.slerp(still, twirl).normalize();
            hold.wrist = middle - hold.turn * to_middle;
            for (q, bent) in hold.fingers.iter_mut().flatten().zip(hands.fist[lead].iter().flatten()) {
                *q = q.slerp(hold.turn * *bent, twirl);
            }
        }
        let mut stretch = Vec3::ZERO;
        if let Some(hold) = &holds[lead] {
            let v = grip + club * hold.wrist - shoulder[lead];
            stretch = v.normalize_or_zero() * (self.arm * 0.985 - v.length()) * pose.taut.clamp(0.0, 1.0);
            grip += stretch;
        }
        let blades = shoulder;
        let mut wrists = shoulder;
        // The body the club has to keep out of.
        let around = |at: &[Vec3], d: &[Option<Quat>], shoulder: &[Vec3; 2], grip: Vec3, club: Quat| -> Vec<Option<Placed>> {
            let arms = [0, 1].map(|s| {
                let h = &pose.hands[s];
                let mut wrist = h.at * k - h.fingers.normalize_or(Vec3::NEG_Y) * palm[s].3 * 0.74;
                if let Some(hold) = &holds[s] {
                    wrist = wrist.lerp(grip + club * hold.wrist, h.lock.clamp(0.0, 1.0));
                }
                self.arm_to(s, shoulder[s], wrist, chest, h, tied)
            });
            let place = |t: &Tube| match t.part {
                Part::Bone(i) => (at[i], d[i].unwrap_or_default()),
                Part::Arm(s, l) => {
                    let (elbow, wrist, _) = arms[s];
                    let line = [(shoulder[s], elbow, id.upper[s], id.lower[s]), (elbow, wrist, id.lower[s], id.hand[s])][l];
                    let rest = (b[line.3].pos - b[line.2].pos).normalize();
                    (line.0, Quat::from_rotation_arc(rest, (line.1 - line.0).normalize_or(rest)))
                }
            };
            self.body.iter().map(|t| Some(place(t))).collect()
        };
        let held = [0, 1].map(|s| holds[s].as_ref().map(|h| h.down));
        let near = 0.005 - 0.035 * pose.putt.clamp(0.0, 1.0);
        // All that arms, wrists and body moved the club: turn and way.
        let mut push = (Quat::IDENTITY, stretch);
        let mut need = [0.0; 2];
        let mut give = 1.0;
        for round in 0..9 {
            // The arms go along with the club: look again until it is out.
            if round >= 4 {
                let line = Line { grip, turn: club, long: pose.long, toe: pose.toe, over: pose.over, held, near };
                let caught = |c: &Line| body::touch(&self.body, &around(&at, &d, &shoulder, c.grip, c.turn), c);
                let Some(t) = caught(&line).filter(|t| pose.long > 0.0 && t.deep > 0.003) else { break };
                let mut last = (0, 0);
                let line = body::escape(&line, &t, holds[lead].map_or(0.06, |h| h.down), |c, most| {
                    body::less_deep(&self.body, &around(&at, &d, &shoulder, c.grip, c.turn), c, most, &mut last)
                });
                push = (line.turn * club.inverse() * push.0, push.1 + line.grip - grip);
                (grip, club) = (line.grip, line.turn);
            }
            // The shoulders come forward for a club that is far away.
            for s in 0..2 {
                let Some(hold) = holds[s].filter(|_| locked(s)) else { continue };
                let c = id.clavicle[s];
                let wrist = grip + club * hold.wrist;
                let (from, to) = ((blades[s] - at[c]).normalize_or(Vec3::Y), (wrist - at[c]).normalize_or(Vec3::Y));
                let far = |more: f32| (at[c] + from.slerp_to(to, more) * blades[s].distance(at[c])).distance(wrist);
                let most = (0.36 / from.angle_between(to).max(0.36)).min(1.0);
                let (mut lo, mut hi) = (0.0, most);
                for _ in 0..8 {
                    let mid = (lo + hi) * 0.5;
                    if far(mid) > self.arm * if s == lead { 0.990 } else { 0.975 } { lo = mid } else { hi = mid }
                }
                // Back again as the hand lets go, not at once.
                let hi = hi * smooth(((pose.hands[s].lock - 0.5) * 2.5).clamp(0.0, 1.0));
                let q = Quat::IDENTITY.slerp(Quat::from_rotation_arc(from, to), hi);
                shoulder[s] = at[c] + q * (blades[s] - at[c]);
                d[c] = Some(q * blade[s]);
                if round == 0 {
                    wrists[s] = wrist;
                    need[s] = wrist.distance(shoulder[s]) / self.arm;
                }
            }
            for _ in 0..8 {
                for s in 0..2 {
                    // In need the lower hand lets go for a moment rather than pull the club into the body.
                    let Some(hold) = holds[s].filter(|_| locked(s) && (round < 4 || s == lead)) else { continue };
                    let v = grip + club * hold.wrist - shoulder[s];
                    let most = self.arm * 0.997;
                    if v.length() > most {
                        let hard = if s == lead { 0.95 } else { ((pose.hands[s].lock - 0.5) * 2.4).clamp(0.0, 0.95) };
                        grip -= v.normalize() * (v.length() - most) * hard;
                    }
                }
            }
            // A wrist bends only so far: off the ground the club follows the lead arm. A pole turns in the hands.
            if round < 3
                && pose.over <= 0.0
                && let (Some(hold), Some(hands), true) = (holds[lead], &self.hands, locked(lead))
            {
                let head = (grip + shaft * 0.95).y - pose.bank * k;
                let free = ((head - 0.12) / 0.60).clamp(0.0, 1.0) * (1.0 - pose.baton.clamp(0.0, 1.0));
                let wrist = grip + club * hold.wrist;
                let elbow = self.arm_to(lead, shoulder[lead], wrist, chest, &pose.hands[lead], tied).0;
                let fore = (wrist - elbow).normalize_or(Vec3::NEG_Y);
                let before = (grip, club);
                let axes = |club: Quat| hands.rest[lead].axes.map(|x| club * hold.turn * x);
                let free = smooth(free);
                let flat = pose.flat.clamp(0.0, 1.0);
                let [f, _, n] = axes(club);
                let down = club * Vec3::NEG_Y;
                let (x, y) = (fore.dot(n), fore.dot(down.cross(n)));
                let (most, want) = (x.hypot(y), x.clamp(BEND.0.sin(), BEND.1.sin()));
                if flat > 0.0 && most > 1e-4 {
                    let way = |s: f32| {
                        let a = y.atan2(x) + s * (want / most).clamp(-1.0, 1.0).acos();
                        (a + PI).rem_euclid(TAU) - PI
                    };
                    let good = |a: f32| fore.dot(Quat::from_axis_angle(down, a) * f);
                    let (one, two) = (way(1.0), way(-1.0));
                    let better = good(one) - good(two);
                    let roll = if better > 0.0 { one } else { two };
                    // Nothing where both ways are as good or half a turn is asked for, so it never flips.
                    let sure = smooth(better.abs() / 0.30) * (1.0 - smooth((roll.abs() - 1.6) / 1.2));
                    club = (Quat::from_axis_angle(down, roll * free * sure * flat) * club).normalize();
                }
                let [f, a, n] = axes(club);
                // One swing away from the resting way, split in two: this never flips over.
                let (bend, cock) = (fore.dot(n), -fore.dot(a));
                let all = fore.dot(f).clamp(-1.0, 1.0).acos();
                let k = all / bend.hypot(cock).max(1e-5);
                let (bend, cock) = (bend * k, cock * k);
                // One hand alone holds it more loosely.
                let more = LOOSE * (1.0 - pose.hands[1 - lead].lock.clamp(0.0, 1.0));
                let (b, c) = (bend.clamp(BEND.0 - more, BEND.1 + more), cock.clamp(COCK.0 - more, COCK.1 + more));
                let far = b.hypot(c);
                let to = f * far.cos() + (n * b - a * c) * (far.sin() / far.max(1e-5));
                // Half a turn the wrong way has no nearest way back: there the move decides.
                if round == 0 {
                    give = 1.0 - smooth((all - 1.5) / 0.9);
                }
                let ease = Quat::IDENTITY.slerp(Quat::from_rotation_arc(to.normalize(), fore), free * give);
                club = (ease * club).normalize();
                grip = wrist - club * hold.wrist;
                push = (club * before.1.inverse() * push.0, push.1 + grip - before.0);
            }
            if round < 4 && pose.long > 0.0 && locked(lead) {
                let mut line = Line { grip, turn: club, long: pose.long, toe: pose.toe, over: pose.over, held, near };
                let placed = around(&at, &d, &shoulder, grip, club);
                body::clear(&self.body, &placed, &mut line, holds[lead].map_or(0.06, |h| h.down));
                push = (line.turn * club.inverse() * push.0, push.1 + line.grip - grip);
                (grip, club) = (line.grip, line.turn);
                // High hands keep the forearms in front of the chest.
                let high = both * pose.swing.clamp(0.0, 1.0) * smooth(((grip.y / k - 0.86) / 0.14).clamp(0.0, 1.0));
                for s in 0..2 {
                    let Some(hold) = holds[s].filter(|_| locked(s) && high > 0.0) else { continue };
                    let (elbow, wrist, _) = self.arm_to(s, shoulder[s], grip + club * hold.wrist, chest, &pose.hands[s], tied);
                    let points = [
                        shoulder[s].lerp(elbow, 0.75),
                        elbow,
                        elbow.lerp(wrist, 0.3),
                        elbow.lerp(wrist, 0.6),
                        elbow.lerp(wrist, 0.85),
                    ];
                    if let Some((deep, out)) = body::deepest(&self.body, &placed, &["chest", "waist"], &points, 0.045) {
                        let way = out * deep * high;
                        (grip, push.1) = (grip + way, push.1 + way);
                    }
                }
            }
        }

        for s in 0..2 {
            let h = &pose.hands[s];
            let side = if s == 0 { 1.0 } else { -1.0 };
            let (f0, a0, n0, long) = palm[s];
            let lock = h.lock.clamp(0.0, 1.0);

            let fingers = h.fingers.normalize_or(Vec3::NEG_Y);
            let palm_n = h.palm.reject_from(fingers).normalize_or(fingers.any_orthonormal_vector());
            // Curled all the way the fingers are a fist.
            let tight = smooth(((h.curl - 0.9) / 0.4).clamp(0.0, 1.0));
            let own = turn((f0, a0), (fingers, palm_n.cross(fingers) * side));
            debug_assert!((own * n0).dot(palm_n) > 0.5);
            // A hand on its way to the club or off it goes round the body, with the elbow outside.
            let bow = 4.0 * lock * (1.0 - lock) * (1.0 - pose.over.clamp(0.0, 1.0));
            // But under a club that lies over the shoulder it stays in front, or the wrist has to bend for it.
            let behind = smooth(((-0.15 + (chest.inverse() * (club * Vec3::Y)).z) / 0.35).clamp(0.0, 1.0)) * lock;
            let out = bow.max(10.0 * swing * (1.0 - swing) * (1.0 - behind));
            let h = &Hand { elbow: h.elbow + chest * Vec3::X * side * OUT * out, ..*h };
            let free = h.at * k - fingers * long * 0.74;
            let wrist = holds[s].as_ref().map_or(free, |hold| free.lerp(grip + club * hold.wrist, lock));
            // A little more room before the chest itself.
            let high = wrist.y / k;
            let high = smooth(((high - 1.05) / 0.15).clamp(0.0, 1.0)) * smooth(((1.56 - high) / 0.10).clamp(0.0, 1.0));
            let round = chest * Vec3::new(side * BOW.x, BOW.y, BOW.z + CHEST * high) * bow * k;
            let (elbow, wrist, pole) = self.arm_to(s, shoulder[s], wrist + round, chest, h, tied);
            // A free hand bends no further than a wrist does. The arm stays where it is, or it would run after the hand.
            let upper = (elbow - shoulder[s]).normalize_or(Vec3::NEG_Y);
            let own = self.eased(s, upper, (wrist - elbow).normalize_or(upper), own, tight);
            let dh = holds[s].as_ref().map_or(own, |hold| {
                // Half on the club it is still a hand: as it lets go its wrist comes back to what a wrist does.
                let half = own.slerp(club * hold.turn, lock);
                half.slerp(
                    self.eased(s, upper, (wrist - elbow).normalize_or(upper), half, 0.0),
                    smooth(((1.0 - lock) / 0.3).clamp(0.0, 1.0)),
                )
            });
            let u = (elbow - shoulder[s]).normalize_or(Vec3::NEG_Y);
            let l = (wrist - elbow).normalize_or(u);
            let (iu, il, ih) = (id.upper[s], id.lower[s], id.hand[s]);
            let hinge0 = b[iu].rot * Vec3::X;
            let mut hinge = u.cross(l);
            if hinge.length() < 0.02 {
                hinge = pole.cross(u) * -1.0;
            }
            let hinge = hinge.normalize_or(Vec3::X);
            // Which way the resting hinge bends.
            let u0 = (b[il].pos - b[iu].pos).normalize();
            let l0 = (b[ih].pos - b[il].pos).normalize();
            let sign = if u0.cross(l0).dot(hinge0) >= 0.0 { 1.0 } else { -1.0 };
            let du = turn((u0, hinge0 * sign), (u, hinge));
            let dl = turn((l0, hinge0 * sign), (l, hinge));
            at[iu] = shoulder[s];
            at[il] = elbow;
            at[ih] = wrist;
            d[iu] = Some(du);
            // Spread the roll of the wrist along the forearm.
            let rel = dl.inverse() * dh;
            let axis = l0;
            let part =
                Quat::from_xyzw(axis.x * rel.xyz().dot(axis), axis.y * rel.xyz().dot(axis), axis.z * rel.xyz().dot(axis), rel.w);
            let twist = if part.length_squared() > 1e-6 { part.normalize() } else { Quat::IDENTITY };
            d[il] = Some(dl * Quat::IDENTITY.slerp(twist, 0.18));
            if id.lower_twist[s] != il {
                d[id.lower_twist[s]] = Some(dl * Quat::IDENTITY.slerp(twist, 0.62));
            }
            // The upper arm keeps its shoulder end calm.
            if id.upper_twist[s] != iu {
                d[id.upper_twist[s]] = Some(du);
            }
            d[ih] = Some(dh);
            let fist = self.hands.as_ref().map(|a| &a.fist[s]);
            for (fi, joints) in id.fingers.iter().flat_map(|f| f[s].iter()).enumerate() {
                let mut q = dh;
                let up = (-h.point).max(h.point - 1.0).clamp(0.0, 1.0);
                let counts = 1.0 - (h.count + 1.0 - fi as f32).clamp(0.0, 1.0);
                let bent = [1.0 - up, (1.0 - h.point.clamp(0.0, 1.0)).min(counts), counts][fi.min(2)];
                for (j, bone) in joints.iter().enumerate() {
                    let step = if fi == 0 {
                        Quat::from_axis_angle(
                            f0.cross(n0),
                            [0.16, 0.30, 0.22][j] * h.curl * bent * (1.0 + 1.6 * h.point.clamp(0.0, 1.0)),
                        ) * Quat::from_axis_angle(n0 * side, -[0.10, 0.06, 0.0][j] * h.curl * bent + [0.55, 0.15, -0.1][j] * up)
                    } else {
                        Quat::from_axis_angle(
                            f0.cross(n0),
                            [1.02, 1.42, 0.86][j] * h.curl * bent * if fi == 1 { 0.86 } else { 1.0 },
                        )
                    };
                    q *= step;
                    let own = fist.map_or(q, |f| q.slerp(dh * f[fi][j], tight * bent));
                    d[*bone] = Some(holds[s].map_or(own, |hold| own.slerp(club * hold.fingers[fi][j], lock)));
                }
            }
        }

        // A hem goes where the hips and the nearer thigh take it.
        let hem = id.hem.iter().map(|h| {
            let (top, down) = (b[*h].pos, b[*h].rot * Vec3::Y);
            let tip = top + down * HEM * k;
            let out = (tip - b[id.pelvis].pos).with_y(0.0).normalize_or(Vec3::Z);
            // A shirt ends about where the legs begin and hangs from the hips in front, a skirt goes with the thighs.
            let (joint, knee) = (b[id.thigh[0]].pos.y, b[id.calf[0]].pos.y);
            let shirt = ((0.03 - (joint - top.y) / (joint - knee)) / 0.08).clamp(0.0, 1.0);
            let l = (tip.x / ((0.14 + 0.16 * shirt) * k) + 0.5).clamp(0.0, 1.0);
            let l = l * l * (3.0 - 2.0 * l);
            // Behind somebody who sits it hangs down and does not go under the seat with the thighs.
            let behind = (-out.z / 0.5).clamp(0.0, 1.0) * shirt;
            let stays = [0, 1].map(|s| {
                let way = |a: usize, c: usize| (at[c] - at[a]).normalize_or(Vec3::NEG_Y);
                let up = (hip.inverse() * way(id.thigh[s], id.calf[s])).z;
                1.0 - behind * smooth(((up - 0.55) / 0.35).clamp(0.0, 1.0))
            });
            let carry = |p: Vec3, legs: f32, free: bool| {
                let own = [legs * l * stays[0], legs * (1.0 - l) * stays[1]];
                [(id.pelvis, 1.0 - own[0] - own[1]), (id.thigh[0], own[0]), (id.thigh[1], own[1])]
                    .iter()
                    .map(|(i, w)| {
                        let q = d[*i].unwrap_or_default();
                        if free { q * p * *w } else { (at[*i] + q * (p - b[*i].pos)) * *w }
                    })
                    .sum::<Vec3>()
            };
            // Cloth in front lies on the thighs, at the back it hangs from the hips.
            let front = ((out.z + 0.7) / 0.9).clamp(0.0, 1.0);
            let middle = ((out.z - 0.35) / 0.55).clamp(0.0, 1.0) * shirt;
            let (high, low) = (0.30 + 0.38 * front, 0.85 + 0.12 * front);
            let (high, low) = (high + (0.30 - high) * middle, low + (0.55 - low) * middle);
            let out_now = carry(out, low, true).normalize_or(out);
            // Where a thigh comes up against the cloth it pushes it out, as far as the leg is thick there.
            let legs = [0, 1].map(|s| (id.thigh[s], id.calf[s]));
            let along =
                |p: Vec3, a: Vec3, b: Vec3| p - a - (b - a) * ((p - a).dot(b - a) / (b - a).length_squared()).clamp(-0.1, 1.0);
            let clear = |rest: Vec3, now: Vec3| {
                let thick = legs.map(|(t, c)| along(rest, b[t].pos, b[c].pos).length()).into_iter().fold(f32::MAX, f32::min);
                legs.iter().fold(now, |p, (t, c)| {
                    let v = along(p, at[*t], at[*c]);
                    let deep = (thick * 0.85 * shirt - v.length()).max(0.0);
                    p + (v.normalize_or(out_now) + out_now * 0.5).normalize_or(out_now) * deep
                })
            };
            Hem {
                top: clear(top, carry(top, high, false)),
                tip: clear(tip, carry(tip, low, false)),
                out: out_now,
                skirt: shirt < 0.5,
            }
        });
        let hem = hem.collect();

        // Eyes finish what the neck could not.
        for e in id.eyes {
            if e != id.head {
                let q = Quat::from_rotation_arc(head * Vec3::Z, look);
                let (axis, a) = q.to_axis_angle();
                d[e] = Some(Quat::from_axis_angle(axis, a.min(0.35)) * head);
            }
        }

        let placed = around(&at, &d, &shoulder, grip, club);
        // From model space back to each parent.
        let mut out = Vec::with_capacity(n);
        for i in 0..n {
            let whole = |i: usize, d: &[Option<Quat>]| -> Quat { d[i].unwrap_or(Quat::IDENTITY) };
            if d[i].is_none() {
                d[i] = Some(b[i].parent.map_or(Quat::IDENTITY, |p| whole(p, &d)));
            }
            let g = whole(i, &d) * b[i].rot;
            let mut t = b[i].local;
            t.rotation = match b[i].parent {
                Some(p) => (whole(p, &d) * b[p].rot).inverse() * g,
                None => g,
            }
            .normalize();
            if i == id.pelvis {
                t.translation = match b[i].parent {
                    Some(p) => b[p].rot.inverse() * (at[i] - b[p].pos),
                    None => at[i],
                };
            }
            out.push(t);
        }
        Solved {
            bones: out,
            grip,
            club,
            fit: self.fit,
            hands: [at[id.hand[0]], at[id.hand[1]]],
            palms: [0, 1].map(|s| Affine3A::from_rotation_translation(d[id.hand[s]].unwrap_or_default(), at[id.hand[s]])),
            head: Affine3A::from_rotation_translation(d[id.head].unwrap_or_default() * b[id.head].rot, at[id.head]),
            shoulders: shoulder,
            wrists,
            need,
            push: (push.0.normalize(), push.1),
            roll: rolled,
            touch: if pose.long > 0.0 {
                let line = Line { grip, turn: club, long: pose.long, toe: pose.toe, over: pose.over, held, near };
                body::touch(&self.body, &placed, &line)
            } else {
                None
            },
            hem,
            legs: [0, 1].map(|s| [at[id.thigh[s]], at[id.calf[s]]]),
            placed,
            seat: (at[id.pelvis], d[id.pelvis].unwrap_or_default() * b[id.pelvis].rot),
        }
    }

    /// Lets the hem hang away from where the body holds it.
    pub fn sway(&self, s: &mut Solved, by: &[Vec3]) {
        for ((h, i), by) in s.hem.iter().zip(&self.ids.hem).zip(by) {
            let rest = &self.bones[*i];
            let out = (rest.pos - self.bones[self.ids.pelvis].pos).with_y(0.0).normalize_or(Vec3::Z);
            // Cloth swings round the legs, not into them.
            let tip = s.legs.iter().filter(|_| h.skirt).fold(h.tip + *by, |p, [hip, knee]| {
                let from = |p: Vec3| {
                    let along = *knee - *hip;
                    p - *hip - along * ((p - *hip).dot(along) / along.length_squared()).clamp(0.0, 1.0)
                };
                let (now, held) = (from(p), from(h.tip));
                p + now.normalize_or(h.out) * (held.length() - now.length()).max(0.0)
            });
            let g = turn((rest.rot * Vec3::Y, out), (tip - h.top, h.out)) * rest.rot;
            let back = s.seat.1.inverse();
            s.bones[*i].translation = back * (h.top - s.seat.0);
            s.bones[*i].rotation = (back * g).normalize();
        }
    }

    pub fn hips(&self) -> usize {
        self.ids.pelvis
    }

    /// The bone of the head, and which way is up on it.
    pub fn crown(&self) -> (usize, Vec3) {
        (self.ids.head, self.bones[self.ids.head].rot.inverse() * Vec3::Y)
    }

    /// Where a hand is now: along the fingers, out of the palm, the wrist, and how far the knuckles are from it.
    pub fn held(&self, now: &Solved, s: usize) -> (Vec3, Vec3, Vec3, f32) {
        let (f, _, n, long) = self.palm(s);
        let hand = now.palms[s];
        (hand.transform_vector3(f), hand.transform_vector3(n), hand.translation.into(), long)
    }

    /// A bone against the whole model.
    fn whole(&self, s: &Solved, i: usize) -> Affine3A {
        let up = self.bones[i].parent.map_or(Affine3A::IDENTITY, |p| self.whole(s, p));
        up * s.bones[i].compute_affine()
    }

    pub fn hat(&self, s: &Solved) -> Option<Affine3A> {
        Some(self.whole(s, self.ids.hat?))
    }

    /// Front of the peak, from the bone of the hat.
    pub fn peak(&self) -> Option<Vec3> {
        Some(self.bones[self.ids.hat?].rot.inverse() * Vec3::new(0.0, -0.035, 0.150))
    }

    pub fn chest(&self, s: &Solved) -> Affine3A {
        self.whole(s, self.ids.spine[2])
    }

    pub fn put_hat(&self, s: &mut Solved, at: Affine3A) {
        let Some(i) = self.ids.hat else { return };
        let up = self.bones[i].parent.map_or(Affine3A::IDENTITY, |p| self.whole(s, p));
        s.bones[i] = Transform::from_matrix(Mat4::from(up.inverse() * at));
    }

    /// Takes the hat off: `off` 0 on the head, 1 at `at`. `tall` 1 is its full height.
    pub fn doff(&self, s: &mut Solved, at: Vec3, turn: Quat, off: f32, tall: f32) {
        let Some(hat) = self.ids.hat else { return };
        let mut above = Transform::IDENTITY;
        let mut up = self.bones[hat].parent;
        while let Some(i) = up {
            above = s.bones[i] * above;
            up = self.bones[i].parent;
        }
        let worn = above * s.bones[hat];
        // On its way it goes over the head, never through it.
        let mut place = worn.translation.lerp(at * self.size, off);
        let aside = (place - worn.translation).xz().length() / self.size;
        let low = worn.translation.y - 2.0 * super::moves::smooth((aside - 0.16) / 0.36);
        place.y += (low - place.y).max(0.0) * super::moves::smooth((1.0 - off) / 0.25);
        let now = Transform {
            translation: place,
            rotation: worn.rotation.slerp(turn * self.bones[hat].rot, off),
            scale: Vec3::new(1.0 + 0.10 * (1.0 - tall), tall, 1.0 + 0.10 * (1.0 - tall)),
        };
        s.bones[hat] = Transform::from_matrix(above.to_matrix().inverse() * now.to_matrix());
    }

    /// The bone of a hand, and a place in its palm: z along the fingers, y towards the thumb.
    pub fn grasp(&self, s: usize) -> (usize, Transform) {
        let (f, across, n, long) = self.palm(s);
        let hand = self.ids.hand[s];
        let b = &self.bones[hand];
        let turn = Quat::from_mat3(&Mat3::from_cols(across.cross(f), across, f));
        let back = b.rot.inverse();
        (hand, Transform { translation: back * (f * long * 1.02 + n * 0.034 * self.size), rotation: back * turn, ..default() })
    }

    pub fn palm_rest(&self, s: usize) -> (Vec3, Vec3, f32) {
        let (f, _, n, l) = self.palm(s);
        (f, n, l)
    }
}

/// How far the lead wrist goes with a club, radians: back and bowed, then
/// towards the little finger and the thumb.
const BEND: (f32, f32) = (0.0, 0.42);
const COCK: (f32, f32) = (-0.62, 0.90);
const LOOSE: f32 = 0.35;

/// How far a wrist bends: back, down, to the thumb and to the little finger, radians. American Academy of
/// Orthopaedic Surgeons, "Joint Motion: Method of Measuring and Recording", a little less at the ends.
const WRIST: (f32, f32, f32, f32) = (1.15, 1.30, 0.40, 0.56);
/// How far a forearm turns either way, from the same table.
const ROLL: f32 = 1.40;
/// How far an elbow folds, well short of its end.
const FOLD: f32 = 2.30;
/// How near its shoulder a hand comes on the way up, in arms.
const WIDE: f32 = 0.70;
/// How softly it starts to keep away, in arms.
const SOFT: f32 = 0.05;

/// A club lies over the shoulder while it points further back than this, all of it so much further, and the way up.
const OVER: (f32, f32) = (0.15, 0.40);
const UP: Vec3 = Vec3::new(0.35, 0.90, 0.30);
/// Where the hands go meanwhile, from between the feet: with the club, and the other one.
const FRONT: Vec3 = Vec3::new(0.32, 1.64, 0.32);
const ASIDE: Vec3 = Vec3::new(0.22, 1.20, 0.50);

/// Where a ball lies between the fingers of a hand, along it and out of the palm, in lengths of the hand to its middle knuckle.
const PINCH: (f32, f32) = (1.16, 0.52);

/// The most a move shifts an elbow: 42 degrees.
const HINT: f32 = 0.9;
/// How much of that comes from the way the fingers point.
const ALONG: f32 = 0.9;

/// How far a hand is from being at ease, in shares of what its wrist and its forearm can do.
fn strain(upper: Vec3, fore: Vec3, [f, a, n]: [Vec3; 3]) -> f32 {
    let (bend, cock) = (fore.dot(n), -fore.dot(a));
    let k = fore.angle_between(f) / bend.hypot(cock).max(1e-5);
    let (bend, cock) = (bend * k, cock * k);
    let wrist = (bend / if bend > 0.0 { WRIST.0 } else { WRIST.1 }).hypot(cock / if cock > 0.0 { WRIST.2 } else { WRIST.3 });
    // With the thumb towards the shoulder a forearm is not turned at all. A straight arm turns in the shoulder too.
    let (zero, thumb) = ((-upper).reject_from(fore), a.reject_from(fore));
    let turned = zero.cross(thumb).dot(fore).atan2(zero.dot(thumb)).abs() / ROLL;
    let sure = smooth((zero.length() / 0.35).clamp(0.0, 1.0)) * smooth((thumb.length() / 0.35).clamp(0.0, 1.0));
    wrist * wrist + turned * turned * (0.3 + 0.7 * sure)
}

/// How much the turn of the forearm counts against the bend of the wrist when a hand takes hold of a club.
const THUMB: f32 = 0.6;
/// How quickly a hand shifts its hold on a club, for each radian it might turn it at most, and how much quicker when it is far off.
const SHIFTS: (f32, f32) = (0.55, 8.0);
/// Steps from there to where wrist and forearm are most at ease.
const EASE: usize = 12;

/// The way round for a hand that is half on a club, outwards, up and forward, metres, and its elbow outwards.
const BOW: Vec3 = Vec3::new(0.20, 0.0, 0.22);
const CHEST: f32 = 0.05;
const OUT: f32 = 0.9;
const AHEAD: f32 = 0.04;

/// How far the shoulders come forward round a club, radians.
const ROUND: f32 = 0.40;
const HIGH: f32 = 1.20;

/// The fastest turn of a club that is only carried, radians a second.
const TURN: f32 = 10.0;
/// And the fastest it gives way, metres a second.
const SHIFT: f32 = 1.5;

/// Length of the bones round a hem.
const HEM: f32 = 0.17;

/// One of the bones round a hem, held by the body alone.
#[derive(Clone, Copy, Debug)]
pub struct Hem {
    pub top: Vec3,
    pub tip: Vec3,
    /// Away from the body.
    pub out: Vec3,
    /// It goes with the thighs and lies close round them, a loose shirt does not.
    pub skirt: bool,
}

#[cfg(test)]
impl Hem {
    pub fn new(top: Vec3, tip: Vec3, out: Vec3) -> Self {
        Self { top, tip, out, skirt: false }
    }
}

/// An arm in degrees.
#[derive(Clone, Copy, Debug)]
#[cfg_attr(not(test), allow(dead_code))]
pub struct Limb {
    pub elbow: Vec3,
    /// Bend of the elbow, and where it points from straight down.
    pub flex: f32,
    pub down: f32,
    /// Turn of the forearm from rest.
    pub twist: f32,
    /// Wrist: back of the hand towards the forearm, and thumb towards it.
    pub bend: f32,
    pub cock: f32,
}

pub struct Solved {
    pub bones: Vec<Transform>,
    /// Club: end of the grip and turn.
    pub grip: Vec3,
    pub club: Quat,
    /// Its size.
    pub fit: f32,
    #[allow(dead_code)]
    pub hands: [Vec3; 2],
    pub palms: [Affine3A; 2],
    /// The bone of the head.
    pub head: Affine3A,
    pub shoulders: [Vec3; 2],
    /// Where the club wants the wrists.
    pub wrists: [Vec3; 2],
    /// How far each arm has to stretch to the club, 1 is straight.
    pub need: [f32; 2],
    /// How far a hand alone rolled it, radians.
    pub roll: f32,
    /// How far wrists and body turned and moved the club.
    pub push: (Quat, Vec3),
    #[cfg_attr(not(test), allow(dead_code))]
    pub touch: Option<body::Touch>,
    pub hem: Vec<Hem>,
    /// Hip and knee of each leg, as the hem has them.
    legs: [[Vec3; 2]; 2],
    pub placed: Vec<Option<Placed>>,
    seat: (Vec3, Quat),
}

trait SlerpTo {
    fn slerp_to(self, o: Vec3, t: f32) -> Vec3;
}
impl SlerpTo for Vec3 {
    fn slerp_to(self, o: Vec3, t: f32) -> Vec3 {
        Quat::IDENTITY.slerp(Quat::from_rotation_arc(self, o), t) * self
    }
}

/// Out in front of a shoulder, where arms are most at ease.
fn ahead(out: f32) -> Vec3 {
    Vec3::new(out * 0.35, -0.25, 0.90).normalize()
}

/// From the shoulder to a wrist. An elbow folds only so far, and a hand on its way past the shoulder goes round it in
/// front: right behind it there is no room for one. Below the shoulder and outside of it a hand comes up well in front, or
/// its elbow would have to go up like a wing. All in the frame of the chest.
fn past(way: Vec3, out: f32, (a, b): (f32, f32), free: f32) -> Vec3 {
    let ahead = ahead(out);
    let near = (a * a + b * b - 2.0 * a * b * (PI - FOLD).cos()).sqrt();
    let low =
        smooth((-way.y / (way.length().max(1e-4) * 0.5)).clamp(0.0, 1.0)) * smooth(((way.x * out + 0.02) / 0.10).clamp(0.0, 1.0));
    let near = near + (WIDE * (a + b) - near) * low * free;
    let front = way.dot(ahead);
    let aside = (way - ahead * front).length();
    let least = if aside < near { (near * near - aside * aside).sqrt() } else { (near - aside) * 2.0 };
    // It begins softly, or the hand jerks there.
    let (more, soft) = (least - front, SOFT * (a + b));
    way + ahead * if more.abs() < soft { (more + soft).powi(2) / (4.0 * soft) } else { more.max(0.0) }
}

/// Where the elbow of an arm at ease points while the hand is off that `way` from the shoulder, both in the frame of the
/// chest: down with the hand in front, back with a hanging arm, forward and out with a raised one. It goes along with the
/// arm, further out the more the arm is folded, and only a hand straight through the back would leave it without an
/// answer. A fixed direction had another such spot up in front of the face, where an elbow flipped over.
fn elbow_way(out: f32, way: Vec3, fold: f32) -> Vec3 {
    let ahead = ahead(out);
    // Out from a hand below the shoulder would be up: there the elbow goes back.
    let fold = fold * smooth(((way.y + 0.65) / 0.65).clamp(0.0, 1.0));
    let down = Vec3::new(out * (0.40 + 0.75 * fold), -0.85, 0.0).reject_from(ahead).normalize();
    Quat::from_rotation_arc(ahead, way) * down
}

/// Middle joint and end point of a two-part limb.
fn two_bone(from: Vec3, to: Vec3, (a, b): (f32, f32), pole: Vec3) -> (Vec3, Vec3) {
    let v = to - from;
    let dir = v.normalize_or(Vec3::NEG_Y);
    let c = v.length().clamp((a - b).abs() + 0.02, (a + b) * 0.9985);
    let cos = ((a * a + c * c - b * b) / (2.0 * a * c)).clamp(-1.0, 1.0);
    let out = pole.reject_from(dir).normalize_or(dir.any_orthonormal_vector());
    let mid = from + dir * a * cos + out * a * (1.0 - cos * cos).max(0.0).sqrt();
    (mid, from + dir * c)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn two_bone_keeps_lengths() {
        for to in [Vec3::new(0.3, -0.2, 0.1), Vec3::new(2.0, 0.0, 0.0), Vec3::new(0.01, 0.0, 0.0)] {
            let (m, e) = two_bone(Vec3::ZERO, to, (0.3, 0.25), Vec3::NEG_Z);
            assert!((m.length() - 0.3).abs() < 1e-4);
            assert!((m.distance(e) - 0.25).abs() < 1e-3);
        }
    }

    #[test]
    fn play_hits_its_keys() {
        let k = |x: f32| Pose { hips: Vec3::X * x, ..Default::default() };
        let keys = [(0.0, k(0.0)), (0.5, k(1.0)), (2.0, k(-1.0))];
        for (t, p) in &keys {
            assert!((play(&keys, *t).hips.x - p.hips.x).abs() < 1e-4);
        }
    }

    #[test]
    fn mirror_twice_is_the_same() {
        let p = Pose { chest: Vec3::new(10.0, 20.0, 5.0), grip: Vec3::new(0.1, 0.8, 0.3), ..Default::default() };
        assert_eq!(p.mirror().mirror(), p);
    }
}
