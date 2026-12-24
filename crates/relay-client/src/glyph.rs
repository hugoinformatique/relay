//! Dessins de l'icône de la barre de menus, calculés plutôt que livrés en images.
//!
//! macOS n'en garde que la transparence et choisit lui-même la couleur : claire, sombre ou teintée.
//! Chaque dessin fait 22 × 18 points, à deux pixels par point.

use crate::pulse::Mood;

pub const WIDTH: u32 = 44;
pub const HEIGHT: u32 = 36;
/// Durée d'une image.
pub const BEAT_MS: u64 = 90;

type Point = (f32, f32);

/// Distance signée à une forme : négative dedans.
fn circle((x, y): Point, center: Point, radius: f32) -> f32 {
    (x - center.0).hypot(y - center.1) - radius
}

fn segment((x, y): Point, from: Point, to: Point, half: f32) -> f32 {
    let (dx, dy) = (to.0 - from.0, to.1 - from.1);
    let along = ((x - from.0) * dx + (y - from.1) * dy) / (dx * dx + dy * dy).max(f32::EPSILON);
    let along = along.clamp(0.0, 1.0);
    (x - from.0 - along * dx).hypot(y - from.1 - along * dy) - half
}

fn stroke(at: Point, points: &[Point], half: f32) -> f32 {
    points.windows(2).map(|pair| segment(at, pair[0], pair[1], half)).fold(f32::INFINITY, f32::min)
}

fn arc(center: Point, radius: f32, from: f32, to: f32) -> Vec<Point> {
    (0_u8..=12)
        .map(|step| {
            let angle = (from + (to - from) * f32::from(step) / 12.0).to_radians();
            (center.0 + radius * angle.cos(), center.1 + radius * angle.sin())
        })
        .collect()
}

/// Bulle de discussion, avec sa pointe en bas à gauche.
fn bubble((x, y): Point) -> f32 {
    const RADIUS: f32 = 10.0;
    let (dx, dy) = ((x - 22.0).abs() - 18.0 + RADIUS, (y - 15.5).abs() - 12.5 + RADIUS);
    let body = dx.max(0.0).hypot(dy.max(0.0)) + dx.max(dy).min(0.0) - RADIUS;
    let tail = segment((x, y), (12.0, 25.0), (9.5, 31.5), 1.6)
        .min(segment((x, y), (16.5, 25.0), (9.5, 31.5), 1.6))
        .min(segment((x, y), (13.5, 26.0), (10.5, 30.0), 2.0));
    body.min(tail)
}

/// Part du pixel couverte par la forme.
fn cover(distance: f32) -> f32 {
    (0.5 - distance).clamp(0.0, 1.0)
}

fn draw(shade: impl Fn(Point) -> f32) -> Vec<u8> {
    let mut pixels = Vec::with_capacity((WIDTH * HEIGHT * 4) as usize);
    for y in 0..HEIGHT {
        for x in 0..WIDTH {
            #[allow(clippy::cast_precision_loss)]
            let alpha = shade((x as f32 + 0.5, y as f32 + 0.5)).clamp(0.0, 1.0);
            #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
            pixels.extend([0, 0, 0, (alpha * 255.0).round() as u8]);
        }
    }
    pixels
}

const LINE: f32 = 1.35;

fn outline(at: Point) -> f32 {
    cover((bubble(at) + LINE).abs() - LINE)
}

/// Le logo : deux points et le fil qui les relie.
fn logo() -> Vec<u8> {
    let mut wire = vec![(11.5, 28.0), (11.5, 22.5)];
    wire.extend(arc((16.0, 22.5), 4.5, 180.0, 270.0));
    wire.extend(arc((28.0, 13.5), 4.5, 90.0, 0.0));
    wire.push((32.5, 8.0));
    draw(|at| {
        let ring = circle(at, (32.5, 7.6), 4.2);
        let line = cover(stroke(at, &wire, LINE)) * (1.0 - cover(ring));
        line.max(cover(circle(at, (11.5, 28.4), 5.2))).max(cover(ring.abs() - LINE))
    })
}

/// Trois points qui se soulèvent l'un après l'autre, comme quelqu'un qui écrit.
fn typing(beat: u8) -> Vec<u8> {
    let lift = |dot: f32| {
        let phase = (f32::from(beat) / 14.0 - dot * 0.13).rem_euclid(1.0);
        if phase < 0.45 { (phase / 0.45 * std::f32::consts::PI).sin() } else { 0.0 }
    };
    draw(|at| {
        let dots = [0.0, 1.0, 2.0].map(|dot: f32| {
            let up = lift(dot);
            cover(circle(at, (13.5 + 8.5 * dot, 16.8 - 3.6 * up), 2.7)) * (0.55 + 0.45 * up)
        });
        dots.into_iter().fold(outline(at), f32::max)
    })
}

/// Point d'interrogation découpé dans une bulle pleine : la seule forme pleine, pour qu'elle se voie.
fn asking(lean: f32) -> Vec<u8> {
    let mut hook = arc((22.0, 11.6), 4.4, 185.0, 400.0);
    hook.push((22.0, 17.6));
    hook.push((22.0, 18.6));
    draw(|(x, y)| {
        let (sin, cos) = lean.to_radians().sin_cos();
        let (dx, dy) = (x - 22.0, y - 15.5);
        let at = (22.0 + dx * cos + dy * sin, 15.5 - dx * sin + dy * cos);
        let mark = stroke(at, &hook, 1.55).min(circle(at, (22.0, 23.2), 1.95));
        cover(bubble((x, y))) * (1.0 - cover(mark))
    })
}

/// La coche se trace, puis reste.
fn done(part: f32) -> Vec<u8> {
    const CORNER: Point = (19.6, 20.4);
    let toward = |from: Point, to: Point, part: f32| {
        (from.0 + (to.0 - from.0) * part, from.1 + (to.1 - from.1) * part)
    };
    let start = (15.0, 15.8);
    let mut check = vec![start, toward(start, CORNER, (part * 3.0).min(1.0))];
    if part > 1.0 / 3.0 {
        check.push(toward(CORNER, (29.2, 10.8), (part - 1.0 / 3.0) * 1.5));
    }
    draw(|at| outline(at).max(cover(stroke(at, &check, 1.6))))
}

/// Images d'un état, et celle où l'animation reprend. Une seule image : rien ne bouge.
#[must_use]
pub fn frames(mood: Mood, still: bool) -> (Vec<Vec<u8>>, usize) {
    match mood {
        Mood::Idle => (vec![logo()], 0),
        Mood::Working if still => (vec![typing(12)], 0),
        Mood::Working => ((0..14).map(typing).collect(), 0),
        Mood::Asking if still => (vec![asking(0.0)], 0),
        // Il hoche la tête, puis attend un peu avant d'insister.
        Mood::Asking => {
            let nod = [0.0, 9.0, -8.0, 6.0, -4.0, 2.0];
            (nod.into_iter().chain([0.0; 22]).map(asking).collect(), 0)
        }
        Mood::Done if still => (vec![done(1.0)], 0),
        Mood::Done => {
            let steps: [u8; 5] = [1, 2, 3, 4, 5];
            (steps.map(|step| done(f32::from(step) / 5.0)).into(), 4)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MOODS: [Mood; 4] = [Mood::Idle, Mood::Working, Mood::Asking, Mood::Done];

    #[test]
    fn every_mood_has_its_own_drawing_inside_the_frame() {
        let size = (WIDTH * HEIGHT * 4) as usize;
        let mut first = Vec::new();
        for mood in MOODS {
            for still in [true, false] {
                let (frames, back) = frames(mood, still);
                assert!(back < frames.len());
                for frame in &frames {
                    assert_eq!(frame.len(), size);
                    let ink: u32 = frame.chunks(4).map(|pixel| u32::from(pixel[3])).sum();
                    assert!(ink > 20_000, "{mood:?} est presque vide");
                    // Rien n'est coupé par le bord.
                    let edge = |x: u32, y: u32| frame[((y * WIDTH + x) * 4 + 3) as usize];
                    assert!((0..WIDTH).all(|x| edge(x, 0) == 0 && edge(x, HEIGHT - 1) == 0));
                    assert!((0..HEIGHT).all(|y| edge(0, y) == 0 && edge(WIDTH - 1, y) == 0));
                }
                if still {
                    assert_eq!(frames.len(), 1);
                    first.push(frames[0].clone());
                }
            }
        }
        first.dedup();
        assert_eq!(first.len(), MOODS.len());
    }
}
