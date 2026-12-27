// SPDX-FileCopyrightText: 2026 stringwright
// SPDX-License-Identifier: GPL-3.0-or-later

/// Returns the float that a float of two bytes stands for, from its bits.
pub fn half(bits: u16) -> f32 {
    let half = u32::from(bits);
    let (sign, exponent, fraction) = ((half & 0x8000) << 16, half >> 10 & 0x1f, half & 0x3ff);
    f32::from_bits(sign | match exponent {
        // A subnormal: a multiple of the smallest half.
        0 => (fraction as f32 * 2f32.powi(-24)).to_bits(),
        31 => 0x7f80_0000 | fraction << 13,
        _ => (exponent + 127 - 15) << 23 | fraction << 13,
    })
}

#[cfg(test)]
mod tests {
    use super::half;

    #[test]
    fn half_floats_of_every_kind_are_read() {
        let read = [0x3c00, 0xc000, 0x3555, 0x7bff, 0x0001, 0x83ff, 0x7c00].map(half);
        assert_eq!(read, [1.0, -2.0, 0.333_251_95, 65504.0, 5.960_464_5e-8, -6.097_555e-5, f32::INFINITY]);
        assert!(half(0x7e01).is_nan() && half(0x8000).is_sign_negative());
    }
}
