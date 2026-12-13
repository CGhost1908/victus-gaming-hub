//! Window scaling.

/// Scale from logical to physical pixels: the monitor's DPI scale, reduced
/// when the window would not fit in the available area.
pub fn fit_scale(dpi: u32, available: (i32, i32), logical: (i32, i32)) -> f32 {
    let wanted = dpi as f32 / 96.0;
    let width = available.0 as f32 / logical.0 as f32;
    let height = available.1 as f32 / logical.1 as f32;
    wanted.min(width).min(height).max(0.5)
}

#[cfg(test)]
mod tests {
    use super::*;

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
