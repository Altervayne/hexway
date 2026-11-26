//! The dark palettes pinned to the bit: every dark family with every curated
//! accent, and a few seeds, fingerprinted over each colour role's exact
//! channels. A change to the derivations that moves one dark value by one
//! bit fails here.

use super::{
    AccentChoice, AccentPreset, Ground, Palette, Rgb8, SurfaceChoice, SurfaceFamily, ThemeChoice,
};
use crate::render::color::Color;

/// FNV-1a 64 over the exact bits of every role a dark palette has always
/// carried, in field order.
fn fingerprint(palette: &Palette) -> u64 {
    let roles: [Color; 34] = [
        palette.surface_base,
        palette.surface_raised,
        palette.surface_control,
        palette.surface_pressed,
        palette.raised_top,
        palette.raised_bottom,
        palette.glass_lip,
        palette.meter_track,
        palette.meter_fill,
        palette.stroke_subtle,
        palette.stroke_strong,
        palette.text_primary,
        palette.text_secondary,
        palette.text_tertiary,
        palette.text_disabled,
        palette.accent,
        palette.accent_hover,
        palette.accent_pressed,
        palette.on_accent,
        palette.accent_wash,
        palette.accent_wash_strong,
        palette.accent_open,
        palette.status_critical,
        palette.status_paused,
        palette.recording_paused,
        palette.active_line,
        palette.shadow_key,
        palette.shadow_ambient,
        palette.texture_dot,
        palette.plate_rest,
        palette.plate_hover,
        palette.plate_pressed,
        palette.text_selection,
        palette.hover_veil,
    ];
    let mut hash: u64 = 0xCBF2_9CE4_8422_2325;
    for role in roles {
        for channel in [role.red, role.green, role.blue, role.alpha] {
            for byte in channel.to_bits().to_le_bytes() {
                hash ^= u64::from(byte);
                hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
            }
        }
    }
    hash
}

fn choices() -> Vec<ThemeChoice> {
    let mut choices = Vec::new();
    for family in [SurfaceFamily::Warm, SurfaceFamily::Graphite, SurfaceFamily::Void] {
        for preset in AccentPreset::ALL {
            choices.push(ThemeChoice {
                accent: AccentChoice::Preset(preset),
                ground: Ground::Dark,
                surfaces: SurfaceChoice::Family(family),
                text: None,
            });
        }
    }
    let corridor = AccentChoice::Preset(AccentPreset::Corridor);
    let seed = |red, green, blue| SurfaceChoice::Seed(Rgb8::new(red, green, blue));
    choices.push(ThemeChoice { accent: corridor, ground: Ground::Dark, surfaces: seed(0x24, 0x1E, 0x17), text: None });
    choices.push(ThemeChoice { accent: corridor, ground: Ground::Dark, surfaces: seed(0x0A, 0x10, 0x20), text: None });
    choices.push(ThemeChoice { accent: corridor, ground: Ground::Dark, surfaces: seed(0xFF, 0x80, 0x00), text: None });
    choices.push(ThemeChoice {
        accent: AccentChoice::Custom(Rgb8::new(0x7A, 0x4B, 0xC9)),
        ground: Ground::Dark,
        surfaces: SurfaceChoice::default(),
        text: Some(Rgb8::new(0xE0, 0xE4, 0xE8)),
    });
    choices.push(ThemeChoice {
        accent: AccentChoice::Custom(Rgb8::new(0x20, 0x20, 0x20)),
        ground: Ground::Dark,
        surfaces: SurfaceChoice::Family(SurfaceFamily::Graphite),
        text: Some(Rgb8::new(0x40, 0x40, 0x40)),
    });
    choices
}

const SNAPSHOT: [u64; 23] = [
    0xE5C2_0AC1_6171_928B,
    0xDFF1_4D15_481F_41EE,
    0x1755_1407_73D9_9002,
    0x3C5F_8782_835E_CD50,
    0xE111_CA37_A600_D345,
    0xEA74_D388_87F7_D9F0,
    0xB720_21BE_E938_1E60,
    0x6A85_13C5_5328_74ED,
    0x8177_87C2_37B4_E068,
    0x0365_9387_51BD_550B,
    0xFEAB_4540_8DE6_56CA,
    0xEC8A_436B_E684_703F,
    0xF07F_8B79_5BA3_A088,
    0x6B87_A0B9_28EC_A83D,
    0x157D_05AF_B439_6631,
    0x907F_5662_3577_56E3,
    0x038F_D312_0FD5_F4E6,
    0xE09F_A51D_3CEB_112B,
    0x680D_6DD0_1DC0_F84A,
    0x5894_CDB6_38DC_F254,
    0x7D2A_983C_65D3_7268,
    0x7B11_0778_9544_538A,
    0xB509_383F_2492_8265,
];

#[test]
fn every_dark_palette_is_unchanged_to_the_bit() {
    let measured: Vec<u64> = choices().iter().map(|choice| fingerprint(&Palette::resolve(choice).0)).collect();
    let table: Vec<String> = measured.iter().map(|hash| format!("0x{hash:016X}")).collect();
    assert_eq!(measured, SNAPSHOT, "measured: [{}]", table.join(", "));
}
