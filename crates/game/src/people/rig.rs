// SPDX-License-Identifier: Apache-2.0
//! Turns a pose (where hands, feet, hips and club are) into bone rotations.
//!
//! A person faces +Z with their own left at +X. All sizes in a [`Pose`] are for
//! a person with hips at [`HIP`] metres and are scaled to each skeleton.

use bevy::{math::Affine3A, platform::collections::HashMap, prelude::*};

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
    /// 1 holds the club.
    pub lock: f32,
    /// Moves the elbow: added to its usual direction.
    pub elbow: Vec3,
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
    /// The whole person moved and turned (degrees) from the usual place.
    pub root: Vec3,
    pub root_yaw: f32,
    pub face: [f32; 11],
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
            a.lock += b.lock * w;
            a.elbow += b.elbow * w;
        }
        self.grip += o.grip * w;
        self.shaft += o.shaft * w;
        self.club_face += o.club_face * w;
        self.spread += o.spread * w;
        self.root += o.root * w;
        self.root_yaw += o.root_yaw * w;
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
    pub fn with(mut self, f: impl FnOnce(&mut Pose)) -> Pose {
        f(&mut self);
        self
    }
    /// The same for a left-handed player.
    pub fn mirror(&self) -> Pose {
        let x = |v: Vec3| Vec3::new(-v.x, v.y, v.z);
        let a = |v: Vec3| Vec3::new(-v.x, v.y, -v.z);
        let foot = |f: Foot| Foot { at: x(f.at), yaw: -f.yaw, heel: f.heel };
        let hand = |h: Hand| Hand { at: x(h.at), palm: x(h.palm), fingers: x(h.fingers), elbow: x(h.elbow), ..h };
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
            root: x(self.root),
            root_yaw: -self.root_yaw,
            face,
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
    ids: Ids,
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
}

fn euler(v: Vec3) -> Quat {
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
    /// Finds the forward lean, up to `most`, that lets both hands reach the club.
    pub fn fit(&self, mut p: Pose, most: f32) -> f32 {
        let mut best = (f32::MAX, p.chest.y);
        for i in 0..22 {
            p.chest.y = (14.0 + i as f32 * 2.0).min(most);
            let s = self.solve(&p, [0.0; 2], [Vec2::ZERO; 2]);
            let miss = s.grip.distance(p.grip * self.size) * 100.0 + (p.chest.y - 33.0).abs() * 0.05;
            // Arms should hang nearly straight, not folded.
            let hand = (s.hands[0].distance(s.shoulders[0]) / self.arm).min(1.0);
            let cost = miss + (0.965 - hand).max(0.0) * 30.0;
            if cost < best.0 {
                best = (cost, p.chest.y);
            }
        }
        best.1
    }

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
        };
        let size = bones[ids.pelvis].pos.y / HIP;
        let arm =
            bones[ids.upper[0]].pos.distance(bones[ids.lower[0]].pos) + bones[ids.lower[0]].pos.distance(bones[ids.hand[0]].pos);
        Some(Self { bones, size, arm, ids })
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

    /// Bone transforms for a pose. `ground` is the height under each foot, and
    /// `reach` pulls the club closer when the arms are too short.
    pub fn solve(&self, pose: &Pose, ground: [f32; 2], hair: [Vec2; 2]) -> Solved {
        let b = &self.bones;
        let id = &self.ids;
        let k = self.size;
        let n = b.len();
        // Turn of every bone from rest, in model space.
        let mut d: Vec<Option<Quat>> = vec![None; n];
        let mut at: Vec<Vec3> = b.iter().map(|x| x.pos).collect();

        let hip = euler(pose.hip);
        let chest = euler(pose.chest);
        let drop = ground[0].min(ground[1]).max(-0.35) * 0.5 + ground[0].max(ground[1]).min(0.35) * 0.5;
        at[id.pelvis] = b[id.pelvis].pos + pose.hips * k + Vec3::Y * drop;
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
        }

        // Shoulders first, so the club can be brought within reach of both arms.
        let mut shoulder = [Vec3::ZERO; 2];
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
            d[c] = Some(chest * q);
            shoulder[s] = at[c] + chest * q * rest;
        }
        let shaft = pose.shaft.normalize_or(Vec3::NEG_Y);
        let club_face = pose.club_face.reject_from(shaft).normalize_or(shaft.any_orthonormal_vector());
        let mut grip = pose.grip * k;
        let palm = [self.palm(0), self.palm(1)];
        let mut holds = [HOLD[0] * k.max(0.9), HOLD[1] * k.max(0.9)];
        holds[1] += pose.spread;
        let locked = |s: usize| pose.hands[s].lock > 0.5;
        for _ in 0..6 {
            for s in 0..2 {
                if !locked(s) {
                    continue;
                }
                let p = grip + shaft * holds[s];
                let v = p - shoulder[s];
                let most = self.arm * 0.992 + palm[s].3 * 0.62;
                if v.length() > most {
                    grip -= v.normalize() * (v.length() - most) * 0.9;
                }
            }
        }

        for s in 0..2 {
            let h = &pose.hands[s];
            let side = if s == 0 { 1.0 } else { -1.0 };
            let (f0, a0, n0, long) = palm[s];
            let lock = h.lock.clamp(0.0, 1.0);
            // The usual place for an elbow: down, a little out and back.
            let pole = (chest * Vec3::new(side * 0.45, -0.75, -0.50) + h.elbow).normalize_or(Vec3::NEG_Y);
            let len = (b[id.upper[s]].pos.distance(b[id.lower[s]].pos), b[id.lower[s]].pos.distance(b[id.hand[s]].pos));
            let bend = |wrist: Vec3| two_bone(shoulder[s], wrist, len, pole);

            let mut fingers = h.fingers.normalize_or(Vec3::NEG_Y);
            let mut palm_n = h.palm.reject_from(fingers).normalize_or(fingers.any_orthonormal_vector());
            let mut centre = h.at * k;
            if lock > 0.0 {
                let on = grip + shaft * holds[s];
                // The lead palm turns a little over the top of the grip.
                let roll = if s == 0 { 0.30 } else { -0.22 };
                let n = Quat::from_axis_angle(shaft, roll) * club_face * -side;
                let e = shaft.cross(n) * side;
                // The hand follows the forearm as far as the shaft allows.
                let mut fore = (on - shoulder[s]).normalize_or(Vec3::NEG_Y);
                let mut fg = shaft;
                for _ in 0..3 {
                    let t = fore.dot(shaft).clamp(0.17, 0.90).asin();
                    fg = shaft * t.sin() + e * t.cos();
                    let wrist = on - fg * long * 0.74 - n * long * 0.26;
                    let (elbow, w) = bend(wrist);
                    fore = (w - elbow).normalize_or(fore);
                }
                centre = centre.lerp(on - n * long * 0.26, lock);
                fingers = fingers.lerp(fg, lock).normalize_or(fg);
                palm_n = palm_n.lerp(n, lock).reject_from(fingers).normalize_or(n);
            }
            let wrist = centre - fingers * long * 0.74;
            let (elbow, wrist) = bend(wrist);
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
            let across = palm_n.cross(fingers) * side;
            let dh = turn((f0, a0), (fingers, across));
            debug_assert!((dh * n0).dot(palm_n) > 0.5);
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
            let curl = h.curl + (0.92 - h.curl) * lock;
            if let (Some(f), true) = (&id.fingers, lock > 0.6) {
                // The thumb lies down the top of the grip.
                let on = grip + shaft * holds[s];
                let top = (fingers - shaft * fingers.dot(shaft)).normalize_or(fingers) * -1.0;
                let [a, m, t] = f[s][0];
                let goal = [on + shaft * 0.022 + top * 0.030 - palm_n * 0.006, on + shaft * 0.062 + top * 0.023 + palm_n * 0.002];
                let mut q = dh;
                let mut p = wrist + dh * (b[a].pos - b[ih].pos);
                for (j, (bone, next)) in [(a, Some(m)), (m, Some(t)), (t, None)].into_iter().enumerate() {
                    let rest = next.map_or(b[bone].rot * Vec3::Y * 0.03, |n| b[n].pos - b[bone].pos);
                    let aim = goal.get(j).map_or(shaft - top * 0.25, |g| *g - p).normalize_or(shaft);
                    q = Quat::from_rotation_arc((q * rest).normalize_or(shaft), aim) * q;
                    d[bone] = Some(q);
                    p += q * rest;
                }
            }
            let skip = usize::from(lock > 0.6);
            for (fi, joints) in id.fingers.iter().flat_map(|f| f[s].iter()).enumerate().skip(skip) {
                let mut q = dh;
                for (j, bone) in joints.iter().enumerate() {
                    let step = if fi == 0 {
                        // The thumb lies along the grip.
                        Quat::from_axis_angle(f0.cross(n0), [0.16, 0.30, 0.22][j] * curl)
                            * Quat::from_axis_angle(n0 * side, -[0.10, 0.06, 0.0][j] * curl)
                    } else {
                        Quat::from_axis_angle(f0.cross(n0), [1.02, 1.42, 0.86][j] * curl * if fi == 1 { 0.86 } else { 1.0 })
                    };
                    q *= step;
                    d[*bone] = Some(q);
                }
            }
        }

        // Legs.
        for s in 0..2 {
            let f = &pose.feet[s];
            let (it, ic, ifo, ib) = (id.thigh[s], id.calf[s], id.foot[s], id.ball[s]);
            place(&mut at, &d, it);
            let yaw = Quat::from_rotation_y(f.yaw.to_radians());
            let foot = yaw * Quat::from_rotation_x(f.heel.to_radians());
            let toe = Vec3::new(f.at.x * k, b[ib].pos.y + f.at.y * k + ground[s], f.at.z * k);
            let ankle = toe + foot * (b[ifo].pos - b[ib].pos);
            let len = (b[it].pos.distance(b[ic].pos), b[ic].pos.distance(b[ifo].pos));
            let pole = (yaw * Vec3::Z + hip * Vec3::Z * 0.4).normalize_or(Vec3::Z);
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
            d[ib] = Some(yaw * Quat::from_rotation_x((f.heel * 0.12).to_radians()));
        }

        // A hem goes where the hips and the nearer thigh take it.
        let hem = id.hem.iter().map(|h| {
            let (top, down) = (b[*h].pos, b[*h].rot * Vec3::Y);
            let tip = top + down * HEM * k;
            let out = (tip - b[id.pelvis].pos).with_y(0.0).normalize_or(Vec3::Z);
            let l = (tip.x / (0.14 * k) + 0.5).clamp(0.0, 1.0);
            let l = l * l * (3.0 - 2.0 * l);
            let carry = |p: Vec3, legs: f32, free: bool| {
                [(id.pelvis, 1.0 - legs), (id.thigh[0], legs * l), (id.thigh[1], legs * (1.0 - l))]
                    .iter()
                    .map(|(i, w)| {
                        let q = d[*i].unwrap_or_default();
                        if free { q * p * *w } else { (at[*i] + q * (p - b[*i].pos)) * *w }
                    })
                    .sum::<Vec3>()
            };
            // Cloth in front lies on the thighs, at the back it hangs from the hips.
            let front = ((out.z + 0.7) / 0.9).clamp(0.0, 1.0);
            let (high, low) = (0.30 + 0.38 * front, 0.85 + 0.12 * front);
            Hem { top: carry(top, high, false), tip: carry(tip, low, false), out: carry(out, low, true).normalize_or(out) }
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
            club: turn((Vec3::NEG_Y, Vec3::X), (shaft, club_face)),
            hands: [at[id.hand[0]], at[id.hand[1]]],
            palms: [0, 1].map(|s| Affine3A::from_rotation_translation(d[id.hand[s]].unwrap_or_default(), at[id.hand[s]])),
            shoulders: shoulder,
            hem,
            seat: (at[id.pelvis], d[id.pelvis].unwrap_or_default() * b[id.pelvis].rot),
        }
    }

    /// Lets the hem hang away from where the body holds it.
    pub fn sway(&self, s: &mut Solved, by: &[Vec3]) {
        for ((h, i), by) in s.hem.iter().zip(&self.ids.hem).zip(by) {
            let rest = &self.bones[*i];
            let out = (rest.pos - self.bones[self.ids.pelvis].pos).with_y(0.0).normalize_or(Vec3::Z);
            let g = turn((rest.rot * Vec3::Y, out), (h.tip + *by - h.top, h.out)) * rest.rot;
            let back = s.seat.1.inverse();
            s.bones[*i].translation = back * (h.top - s.seat.0);
            s.bones[*i].rotation = (back * g).normalize();
        }
    }

    pub fn palm_rest(&self, s: usize) -> (Vec3, Vec3, f32) {
        let (f, _, n, l) = self.palm(s);
        (f, n, l)
    }
}

/// Where the hands hold the grip, metres from its end.
pub const HOLD: [f32; 2] = [0.060, 0.150];

/// Length of the bones round a hem.
const HEM: f32 = 0.17;

/// One of the bones round a hem, held by the body alone.
#[derive(Clone, Copy, Debug)]
pub struct Hem {
    top: Vec3,
    pub tip: Vec3,
    /// Away from the body.
    pub out: Vec3,
}

#[cfg(test)]
impl Hem {
    pub fn new(top: Vec3, tip: Vec3, out: Vec3) -> Self {
        Self { top, tip, out }
    }
}

pub struct Solved {
    pub bones: Vec<Transform>,
    /// Club: end of the grip and turn.
    pub grip: Vec3,
    pub club: Quat,
    pub hands: [Vec3; 2],
    pub palms: [Affine3A; 2],
    pub shoulders: [Vec3; 2],
    pub hem: Vec<Hem>,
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
