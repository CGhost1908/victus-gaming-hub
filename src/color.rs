//! Colour helpers for the keyboard light.

/// Fully saturated, full brightness colour for a hue in degrees.
pub fn hue_to_rgb(hue: f32) -> [u8; 3] {
    let h = hue.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    let (r, g, b) = match h as u32 {
        0 => (1.0, x, 0.0),
        1 => (x, 1.0, 0.0),
        2 => (0.0, 1.0, x),
        3 => (0.0, x, 1.0),
        4 => (x, 0.0, 1.0),
        _ => (1.0, 0.0, x),
    };
    [r, g, b].map(|c: f32| (c * 255.0).round() as u8)
}

/// Mix of two 0xRRGGBB colours; `t` = 0 gives `from`, 1 gives `to`.
pub fn mix(from: u32, to: u32, t: f32) -> [u8; 3] {
    let t = t.clamp(0.0, 1.0);
    let channel = |shift: u32| {
        let a = ((from >> shift) & 0xFF) as f32;
        let b = ((to >> shift) & 0xFF) as f32;
        (a + (b - a) * t).round() as u8
    };
    [channel(16), channel(8), channel(0)]
}

pub fn to_u32(rgb: [u8; 3]) -> u32 {
    u32::from_be_bytes([0, rgb[0], rgb[1], rgb[2]])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn primary_hues() {
        assert_eq!(hue_to_rgb(0.0), [255, 0, 0]);
        assert_eq!(hue_to_rgb(120.0), [0, 255, 0]);
        assert_eq!(hue_to_rgb(240.0), [0, 0, 255]);
        assert_eq!(hue_to_rgb(360.0), [255, 0, 0]);
        assert_eq!(hue_to_rgb(60.0), [255, 255, 0]);
    }

    #[test]
    fn mixing_hits_both_ends() {
        assert_eq!(mix(0xFF0000, 0x0000FF, 0.0), [255, 0, 0]);
        assert_eq!(mix(0xFF0000, 0x0000FF, 1.0), [0, 0, 255]);
        assert_eq!(mix(0x000000, 0xFFFFFF, 0.5), [128, 128, 128]);
        assert_eq!(to_u32([1, 2, 3]), 0x010203);
    }
}
