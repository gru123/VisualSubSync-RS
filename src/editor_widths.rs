pub const EQUAL: [[f32; 3]; 2] = [[0.5, 0.5, 0.], [1. / 3.; 3]];

pub fn valid(widths: &[[f32; 3]; 2]) -> bool {
    widths.iter().enumerate().all(|(i, row)| {
        let visible = &row[..i + 2];
        visible.iter().all(|&x| x >= 0.12) && (visible.iter().sum::<f32>() - 1.).abs() < 0.00001
    })
}

#[derive(Clone, Copy)]
pub struct Drag {
    pub layout: usize,
    pub left: usize,
    pub start: f32,
    pub original: [f32; 3],
}

impl Drag {
    pub fn moved(self, x: f32, width: f32) -> [f32; 3] {
        let mut row = self.original;
        let i = self.left;
        let total = row[i] + row[i + 1];
        let min = (120. / width.max(1.))
            .clamp(0.125, 0.3)
            .min(row[i])
            .min(row[i + 1]);
        row[i] = (row[i] + (x - self.start) / width.max(1.)).clamp(min, (total - min).max(min));
        row[i + 1] = total - row[i];
        row
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_neighbors_move_and_stay_visible() {
        assert!(valid(&EQUAL));
        for (layout, left) in [(0, 0), (1, 0), (1, 1)] {
            let drag = Drag {
                layout,
                left,
                start: 100.,
                original: EQUAL[layout],
            };
            for x in [-5000., 150., 5000.] {
                let mut widths = EQUAL;
                widths[layout] = drag.moved(x, 1000.);
                assert!(valid(&widths));
                assert_eq!(
                    widths[layout][(left + 2) % 3],
                    EQUAL[layout][(left + 2) % 3]
                );
                if x == 150. {
                    assert!((widths[layout][left] - drag.original[left] - 0.05).abs() < 0.00001);
                }
            }
        }
        assert!(!valid(&[[0., 1., 0.], EQUAL[1]]));
    }
}
