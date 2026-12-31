// Magnet pockets that face each other across a joint, on one axis.
use super::*;
/// Depth below the face, so glue or a tall magnet does not hold the joint open.
const RECESS: f64 = 0.15;
const WALL: f64 = 1.6;
const NOTCH: f64 = 0.7;
type Point = [f64; 2];
#[derive(Default)]
pub(super) struct Seats {
    pub pins: Vec<Point>,
    pub magnets: Vec<Point>,
}
impl Options {
    pub fn has_magnets(&self) -> bool {
        self.magnets > 0
    }
    pub(super) fn bore(&self) -> f64 {
        (self.magnet[0] + self.fit) / 2.
    }
    pub(super) fn pocket(&self) -> f64 {
        self.magnet[1] + RECESS
    }
    /// How far the joint reaches into the upper piece.
    pub(super) fn reach(&self) -> f64 {
        if self.pins > 0 { self.depth } else { self.pocket() }
    }
    /// Radius of the widest thing standing on the joint face.
    pub(super) fn widest(&self) -> f64 {
        let magnet = if self.magnets > 0 { self.bore() } else { 0. };
        magnet.max(if self.pins > 0 { self.diameter / 2. } else { 0. })
    }
    /// Face area the pockets need, compared with the section of a cut.
    pub(super) fn magnet_area(&self) -> f64 {
        self.magnets as f64 * (2. * self.bore() + 2.4).powi(2)
    }
    pub(super) fn complete(&self, s: &Seats) -> bool {
        s.pins.len() == self.pins && s.magnets.len() == self.magnets
    }
}
/// Positions for pins and magnets that keep their walls inside both pieces.
pub(super) fn place(s: &Manifold, top: &Manifold, z: f64, o: &Options) -> Seats {
    let r = o.diameter / 2. + o.gap * if o.hex { 1.155 } else { 1. } + 1.2;
    let pin = |taken: &[Point], apart| {
        seats(s, top, z, [r, 1.4, o.depth + o.gap + 1.4], o.pins, taken, apart)
    };
    if o.magnets == 0 {
        return Seats { pins: pin(&[], 0.), magnets: vec![] };
    }
    let rim = o.bore() + WALL;
    let deep = o.pocket() + 1.2;
    let magnet = |taken: &[Point]| seats(s, top, z, [rim, deep, deep], o.magnets, taken, r);
    if o.pins == 0 {
        return Seats { pins: vec![], magnets: magnet(&[]) };
    }
    let pins = pin(&[], 0.);
    let magnets = if pins.len() == o.pins { magnet(&pins) } else { vec![] };
    if magnets.len() == o.magnets {
        return Seats { pins, magnets };
    }
    // A narrow face may only fit both when the wider magnet goes first.
    let magnets = magnet(&[]);
    if magnets.len() != o.magnets {
        return Seats::default();
    }
    let pins = pin(&magnets, rim);
    Seats { pins, magnets }
}
/// Pockets for the lower and the upper piece. One notch marks the lower face
/// and two mark the upper one, so opposite poles end up facing each other.
pub(super) fn pockets(o: &Options, [x, y]: Point, z: f64) -> (Manifold, Manifold) {
    let (r, h) = (o.bore(), o.pocket());
    let hole = Manifold::cylinder(h + 0.4, r, r, 64, false);
    // Notches run the full depth: a shallow one would need its own support.
    let slot = |side: f64| {
        Manifold::cube(NOTCH + 0.5, 1., h + 0.4, false)
            .translate(side * (r + (NOTCH - 0.5) / 2.) - (NOTCH + 0.5) / 2., -0.5, 0.)
    };
    let low = hole.union(&slot(1.)).translate(0., 0., -h);
    let high = hole.union(&slot(1.)).union(&slot(-1.)).translate(0., 0., -0.4);
    (low.translate(x, y, z), high.translate(x, y, z))
}
/// A small plate with five pockets. Notches on the front edge count the steps.
pub const STEPS: [f64; 5] = [0.05, 0.1, 0.15, 0.2, 0.3];
pub fn trial(magnet: [f64; 2]) -> Result<Mesh> {
    check(magnet)?;
    let [d, h] = magnet;
    let (pitch, deep, thick) = (d + 5., h + RECESS, h + RECESS + 1.2);
    let mut plate = Manifold::cube(pitch * STEPS.len() as f64, d + 8., thick, false);
    for (i, fit) in STEPS.iter().enumerate() {
        let (x, r) = (pitch * (i as f64 + 0.5), (d + fit) / 2.);
        let hole = Manifold::cylinder(deep + 1., r, r, 64, false);
        plate = plate.difference(&hole.translate(x, d / 2. + 5., thick - deep));
        for k in 0..=i {
            let at = x + (k as f64 - i as f64 / 2.) * 1.4 - 0.35;
            plate = plate.difference(&Manifold::cube(0.7, 1.6, thick + 2., false).translate(at, -0.8, -1.));
        }
    }
    let mut m = output(&plate, &Mesh::default(), 2)?;
    m.seat();
    Ok(m)
}
pub(super) fn check([d, h]: [f64; 2]) -> Result<()> {
    ensure!(
        (2.0..=20.).contains(&d) && (1.0..=10.).contains(&h),
        "Nam châm cần đường kính 2–20 mm và dày 1–10 mm."
    );
    Ok(())
}
