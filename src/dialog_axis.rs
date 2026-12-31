// Coordinates are relative to the center of the editor. The surface includes
// headers and footers, while the saved height describes only the content.
pub fn adjust(
    size: f32,
    min: f32,
    center: f32,
    room: f32,
    delta: f32,
    edge: i8,
    moving: bool,
) -> (f32, f32) {
    let room = room.max(0.);
    let center = center.clamp(-room, room);
    if moving {
        return (size, (center + delta).clamp(-room, room));
    }
    if edge == 0 {
        return (size, center);
    }
    let sign = edge as f32;
    let growth = (delta * sign).clamp(min.min(size) - size, room - sign * center);
    (size + growth, center + sign * growth / 2.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn move_and_limit() {
        assert_eq!(adjust(400., 300., 10., 100., -40., 0, true), (400., -30.));
        assert_eq!(adjust(400., 300., 10., 100., 200., 0, true), (400., 100.));
        assert_eq!(adjust(400., 300., -200., -5., 0., 0, true), (400., 0.));
    }
    #[test]
    fn opposite_edge_stays_put() {
        for edge in [-1, 1] {
            for delta in [-500., -30., 30., 500.] {
                let (size, center) = adjust(400., 300., 20., 100., delta, edge, false);
                assert_eq!(center - edge as f32 * size / 2., 20. - edge as f32 * 200.);
                assert!(size >= 300. && center.abs() + size / 2. <= 300.);
            }
        }
    }
}
