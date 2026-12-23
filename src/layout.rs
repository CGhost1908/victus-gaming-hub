//! Window scaling.

/// Scale from logical to physical pixels: the monitor's DPI scale, reduced
/// when the window would not fit in the available area.
pub fn fit_scale(dpi: u32, available: (i32, i32), logical: (i32, i32)) -> f32 {
    let wanted = dpi as f32 / 96.0;
    let width = available.0 as f32 / logical.0 as f32;
    let height = available.1 as f32 / logical.1 as f32;
    wanted.min(width).min(height).max(0.5)
}

/// Moves a window of `size` at `position` so it lies wholly inside `area`
/// (left, top, right, bottom); a window larger than the area keeps its top left.
pub fn keep_inside(
    position: (i32, i32),
    size: (i32, i32),
    area: (i32, i32, i32, i32),
) -> (i32, i32) {
    let (left, top, right, bottom) = area;
    let x = position.0.min(right - size.0).max(left);
    let y = position.1.min(bottom - size.1).max(top);
    (x, y)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_window_inside_the_area_stays_where_it_is() {
        assert_eq!(
            keep_inside((100, 50), (800, 600), (0, 0, 1920, 1040)),
            (100, 50)
        );
    }

    #[test]
    fn a_window_off_the_screen_comes_back_inside() {
        let area = (0, 0, 1920, 1040);
        assert_eq!(keep_inside((1800, 900), (800, 600), area), (1120, 440));
        assert_eq!(keep_inside((-500, -20), (800, 600), area), (0, 0));
        // Larger than the area: the title bar stays reachable.
        assert_eq!(keep_inside((300, 300), (2000, 1200), area), (0, 0));
    }

    #[test]
    fn follows_dpi_when_there_is_room() {
        assert_eq!(fit_scale(96, (1920, 1000), (980, 660)), 1.0);
        assert_eq!(fit_scale(120, (1920, 1000), (980, 660)), 1.25);
    }

    #[test]
    fn shrinks_to_fit_a_scaled_laptop_screen() {
        // 1536x816 work area minus the title bar at 125 %.
        let scale = fit_scale(120, (1520, 780), (980, 660));
        assert!(scale < 1.25 && 660.0 * scale <= 780.0);
    }
}
