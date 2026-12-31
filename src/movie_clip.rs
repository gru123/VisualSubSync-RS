// Device pixels. Host is (x, y, width, height), popup and result use LTRB.
pub fn overlap(host: [i32; 4], popup: Option<[i32; 4]>) -> Option<[i32; 4]> {
    let [x, y, w, h] = host;
    let [l, t, r, b] = popup?;
    let left = (l - x).max(0);
    let top = (t - y).max(0);
    let right = (r - x).min(w);
    let bottom = (b - y).min(h);
    (left < right && top < bottom).then_some([left, top, right, bottom])
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_the_covered_part_of_the_movie_is_cut_out() {
        let menu = Some([350, 190, 535, 335]);
        assert_eq!(overlap([960, 200, 480, 270], menu), None);
        assert_eq!(overlap([450, 200, 990, 270], menu), Some([0, 0, 85, 135]));
        assert_eq!(
            overlap([300, 200, 1140, 270], menu),
            Some([50, 0, 235, 135])
        );
        assert_eq!(overlap([300, 200, 1140, 270], None), None);
    }
    #[test]
    fn clip_tracks_dpi_and_edges() {
        assert_eq!(
            overlap([675, 300, 1485, 405], Some([525, 285, 803, 503])),
            Some([0, 0, 128, 203])
        );
        assert_eq!(
            overlap([400, 100, 500, 300], Some([700, 350, 930, 475])),
            Some([300, 250, 500, 300])
        );
        assert_eq!(
            overlap([400, 100, 500, 300], Some([200, 150, 400, 200])),
            None
        );
    }
}
