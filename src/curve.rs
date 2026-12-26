use glam::Vec2;

const CURVE_STEPS: usize = 12;

fn catmull_rom(before: Vec2, from: Vec2, to: Vec2, after: Vec2, t: f32) -> Vec2 {
    let linear = (to - before) * t;
    let square = (2.0 * before - 5.0 * from + 4.0 * to - after) * t * t;
    let cube = (3.0 * from - before - 3.0 * to + after) * t * t * t;
    0.5 * (2.0 * from + linear + square + cube)
}

pub fn closed_curve(points: &[Vec2]) -> Vec<Vec2> {
    let count = points.len();
    (0..count * CURVE_STEPS)
        .map(|step| {
            let index = step / CURVE_STEPS;
            let t = (step % CURVE_STEPS) as f32 / CURVE_STEPS as f32;
            let at = |offset: usize| points[(index + offset) % count];
            catmull_rom(at(count - 1), at(0), at(1), at(2), t)
        })
        .collect()
}

pub fn open_curve(points: &[Vec2]) -> Vec<Vec2> {
    let last = points.len() - 1;
    let mut curve: Vec<Vec2> = (0..last * CURVE_STEPS)
        .map(|step| {
            let index = step / CURVE_STEPS;
            let t = (step % CURVE_STEPS) as f32 / CURVE_STEPS as f32;
            let after = points[(index + 2).min(last)];
            catmull_rom(points[index.saturating_sub(1)], points[index], points[index + 1], after, t)
        })
        .collect();
    curve.push(points[last]);
    curve
}

pub fn project(point: Vec2, from: Vec2, to: Vec2) -> f32 {
    let edge = to - from;
    ((point - from).dot(edge) / edge.length_squared().max(f32::EPSILON)).clamp(0.0, 1.0)
}

pub fn polygon_distance(polygon: &[Vec2], point: Vec2) -> f32 {
    let mut nearest = f32::MAX;
    let mut is_inside = false;
    let mut from = polygon[polygon.len() - 1];
    for &to in polygon {
        let along = project(point, from, to);
        nearest = nearest.min(point.distance_squared(from.lerp(to, along)));
        if (from.y > point.y) != (to.y > point.y)
            && point.x < (to.x - from.x) * (point.y - from.y) / (to.y - from.y) + from.x
        {
            is_inside = !is_inside;
        }
        from = to;
    }
    if is_inside { -nearest.sqrt() } else { nearest.sqrt() }
}

pub fn coverage(distance: f32, soft: f32) -> f32 {
    let t = (0.5 - distance / (2.0 * soft)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}
