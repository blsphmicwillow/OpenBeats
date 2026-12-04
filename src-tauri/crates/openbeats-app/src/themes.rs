//! Built-in themes (the web app's themes.ts) and the user's editable one.

use serde::{Deserialize, Serialize};

/// The colour tokens every view reads through `style::tok`.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Palette {
    #[serde(with = "hex")]
    pub bg: u32,
    #[serde(with = "hex")]
    pub panel: u32,
    #[serde(with = "hex")]
    pub panel2: u32,
    #[serde(with = "hex")]
    pub panel3: u32,
    #[serde(with = "hex")]
    pub border: u32,
    #[serde(with = "hex")]
    pub text: u32,
    #[serde(with = "hex")]
    pub dim: u32,
    #[serde(with = "hex")]
    pub accent: u32,
    #[serde(with = "hex")]
    pub accent_text: u32,
    #[serde(with = "hex")]
    pub playhead: u32,
}

pub struct Theme {
    pub id: &'static str,
    pub name: &'static str,
    pub dark: bool,
    pub palette: Palette,
}

/// The editable fields, in colour-editor order (label, getter, setter).
/// Label, getter and setter of one editable colour.
pub type Editable = (&'static str, fn(&Palette) -> u32, fn(&mut Palette, u32));

pub const EDITABLE: [Editable; 10] = [
    ("Window", |p| p.bg, |p, v| p.bg = v),
    ("Panels", |p| p.panel, |p, v| p.panel = v),
    ("Bars & tools", |p| p.panel2, |p, v| p.panel2 = v),
    ("Buttons", |p| p.panel3, |p, v| p.panel3 = v),
    ("Borders", |p| p.border, |p, v| p.border = v),
    ("Text", |p| p.text, |p, v| p.text = v),
    ("Dim text", |p| p.dim, |p, v| p.dim = v),
    ("Accent", |p| p.accent, |p, v| p.accent = v),
    ("Accent text", |p| p.accent_text, |p, v| p.accent_text = v),
    ("Playhead", |p| p.playhead, |p, v| p.playhead = v),
];

mod hex {
    use serde::{Deserialize, Deserializer, Serializer};
    pub fn serialize<S: Serializer>(v: &u32, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(&format!("#{v:06x}"))
    }
    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<u32, D::Error> {
        let s = String::deserialize(d)?;
        super::parse_hex(&s).ok_or_else(|| serde::de::Error::custom("expected #rrggbb"))
    }
}

/// `#rrggbb`, `rrggbb` or `#rgb`.
pub fn parse_hex(s: &str) -> Option<u32> {
    let h = s.trim().trim_start_matches('#');
    match h.len() {
        6 => u32::from_str_radix(h, 16).ok(),
        3 => {
            let v = u32::from_str_radix(h, 16).ok()?;
            let (r, g, b) = ((v >> 8) & 0xf, (v >> 4) & 0xf, v & 0xf);
            Some(((r * 17) << 16) | ((g * 17) << 8) | (b * 17))
        }
        _ => None,
    }
}

pub fn find(id: &str) -> Option<&'static Theme> {
    THEMES.iter().find(|t| t.id == id)
}
impl Palette {
    pub const CHARCOAL: Palette = Palette {
        bg: 0x151516,
        panel: 0x242426,
        panel2: 0x2d2d30,
        panel3: 0x3a3a3e,
        border: 0x0d0d0e,
        text: 0xdcdcdf,
        dim: 0x8b8b92,
        accent: 0xffa31a,
        accent_text: 0x1a1206,
        playhead: 0xffd166,
    };
}
pub static THEMES: &[Theme] = &[
    Theme {
        id: "charcoal",
        name: "Charcoal (classic)",
        dark: true,
        palette: Palette {
            bg: 0x151516,
            panel: 0x242426,
            panel2: 0x2d2d30,
            panel3: 0x3a3a3e,
            border: 0x0d0d0e,
            text: 0xdcdcdf,
            dim: 0x8b8b92,
            accent: 0xffa31a,
            accent_text: 0x1a1206,
            playhead: 0xffd166,
        },
    },
    Theme {
        id: "midnight",
        name: "Midnight Blue",
        dark: true,
        palette: Palette {
            bg: 0x0b1220,
            panel: 0x131c2e,
            panel2: 0x1a2539,
            panel3: 0x233049,
            border: 0x060a12,
            text: 0xdbe6f5,
            dim: 0x7f90ab,
            accent: 0x4cc9f0,
            accent_text: 0x06141c,
            playhead: 0x90e0ef,
        },
    },
    Theme {
        id: "solar",
        name: "Solar Flare",
        dark: true,
        palette: Palette {
            bg: 0x16110c,
            panel: 0x241a12,
            panel2: 0x2e2117,
            panel3: 0x3d2c1d,
            border: 0x0b0805,
            text: 0xf6e7d5,
            dim: 0xa48a6d,
            accent: 0xff7b00,
            accent_text: 0x180d02,
            playhead: 0xffc971,
        },
    },
    Theme {
        id: "vapor",
        name: "Vaporwave",
        dark: true,
        palette: Palette {
            bg: 0x150e22,
            panel: 0x1f1433,
            panel2: 0x2a1b45,
            panel3: 0x38245c,
            border: 0x0b0714,
            text: 0xf0e6ff,
            dim: 0x9b86bb,
            accent: 0xff5cc8,
            accent_text: 0x1a0413,
            playhead: 0x7ef9ff,
        },
    },
    Theme {
        id: "mint",
        name: "Mint Studio",
        dark: false,
        palette: Palette {
            bg: 0xeef1ee,
            panel: 0xf7faf7,
            panel2: 0xe6ebe6,
            panel3: 0xd7ded7,
            border: 0xb9c1b9,
            text: 0x1d2620,
            dim: 0x5e6961,
            accent: 0x0f9d58,
            accent_text: 0xffffff,
            playhead: 0x0b7d45,
        },
    },
    Theme {
        id: "paper",
        name: "Blueprint Paper",
        dark: false,
        palette: Palette {
            bg: 0xf2efe6,
            panel: 0xfbf8f0,
            panel2: 0xebe5d6,
            panel3: 0xded6c3,
            border: 0xbcb29a,
            text: 0x232019,
            dim: 0x726a58,
            accent: 0x1d4ed8,
            accent_text: 0xffffff,
            playhead: 0xb45309,
        },
    },
    Theme {
        id: "studio2006",
        name: "Studio 2006",
        dark: true,
        palette: Palette {
            bg: 0x1d1d1b,
            panel: 0x2b2b28,
            panel2: 0x33332f,
            panel3: 0x41413c,
            border: 0x101010,
            text: 0xe8e2d4,
            dim: 0xa49d8b,
            accent: 0xff8a00,
            accent_text: 0x1a0f00,
            playhead: 0xffc247,
        },
    },
    Theme {
        id: "glass-dark",
        name: "Glass (dark)",
        dark: true,
        palette: Palette {
            bg: 0x070912,
            panel: 0x121629,
            panel2: 0x171d33,
            panel3: 0x232b47,
            border: 0x2d3757,
            text: 0xeef1ff,
            dim: 0x98a4c7,
            accent: 0x8b5cf6,
            accent_text: 0xffffff,
            playhead: 0x4ee1ff,
        },
    },
    Theme {
        id: "liquid-light",
        name: "Liquid Glass (light)",
        dark: false,
        palette: Palette {
            bg: 0xe9eefb,
            panel: 0xffffff,
            panel2: 0xf4f7ff,
            panel3: 0xe1e8f8,
            border: 0xc6d2ea,
            text: 0x101728,
            dim: 0x5a6884,
            accent: 0x2563eb,
            accent_text: 0xffffff,
            playhead: 0xff4fa3,
        },
    },
    Theme {
        id: "glass-light",
        name: "Glass (light)",
        dark: false,
        palette: Palette {
            bg: 0xeef1ff,
            panel: 0xffffff,
            panel2: 0xf4f6ff,
            panel3: 0xe2e8fb,
            border: 0xc8d3ef,
            text: 0x12172a,
            dim: 0x5b6784,
            accent: 0x7c3aed,
            accent_text: 0xffffff,
            playhead: 0x0891b2,
        },
    },
    Theme {
        id: "liquid-dark",
        name: "Liquid Glass (dark)",
        dark: true,
        palette: Palette {
            bg: 0x0a0d18,
            panel: 0x131a2e,
            panel2: 0x182039,
            panel3: 0x25304f,
            border: 0x33405f,
            text: 0xf1f4ff,
            dim: 0x9aa6c9,
            accent: 0x38bdf8,
            accent_text: 0x04121f,
            playhead: 0xff5ea8,
        },
    },
];
