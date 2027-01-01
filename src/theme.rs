//! The look of NSH's gallery (<https://nsh.dev/zh-CN/gallery>, its TSX
//! source's `nsh-gallery-ui/theme.json` and `finishes.json`): a pale green-grey
//! page (a near-black one in dark appearance), flat cards in one hairline,
//! wells sunk into them, and one green accent.
//!
//! Colors are [`AdaptiveColor`]s, so the platform switches them with the
//! appearance natively, without a render. Finishes ([`Finish`]) carry their
//! fills, gradients, shadows and rims for both appearances (`.dark(..)`
//! variants: native too).

use nsh_core::{
    element::{
        AdaptiveColor, BoxShadow, Rgba, Spring, StyleRefinement, Styled, percentage, rgb, rgba,
    },
    geometry::px,
};

/// `#rrggbb` at opacity `alpha` (CSS's `rgba(r, g, b, alpha)`).
pub(crate) const fn rgb_a(hex: u32, alpha: f32) -> Rgba {
    rgba(hex << 8 | (alpha * 255.0 + 0.5) as u32)
}

/// A color for each appearance: `light`, `dark`.
const fn tone(light: Rgba, dark: Rgba) -> AdaptiveColor {
    AdaptiveColor {
        light: light.to_hsla(),
        dark: dark.to_hsla(),
    }
}

/// The roles of the palette (`theme.json`'s tokens, named as `theme.ts`'s
/// `colors`).
pub(crate) mod colors {
    use super::{AdaptiveColor, rgb, rgb_a, tone};

    /// The page behind the cards (`background`).
    pub(crate) const BACKGROUND: AdaptiveColor = tone(rgb(0xf7f9f8), rgb(0x0a0c0c));
    /// A card (`card`).
    pub(crate) const SURFACE: AdaptiveColor = tone(rgb(0xffffff), rgb(0x121615));
    /// The well sunk into a card (`inset`).
    pub(crate) const INSET: AdaptiveColor = tone(rgb(0xf4f6f5), rgb(0x0e1111));
    /// A card's rim (`border`).
    pub(crate) const BORDER: AdaptiveColor = tone(rgb(0xdde3e0), rgb(0x272d2b));
    /// A hairline between rows, and an inset's rim (`line`).
    pub(crate) const LINE: AdaptiveColor = tone(rgb(0xe7ebe9), rgb(0x1f2523));
    /// Text (`foreground`).
    pub(crate) const TEXT: AdaptiveColor = tone(rgb(0x0e1412), rgb(0xf2f5f3));
    /// Quieter text (`muted-foreground`).
    pub(crate) const MUTED: AdaptiveColor = tone(rgb(0x5a6560), rgb(0x98a39d));
    /// The quietest text: headings of groups, notes (`faint`).
    pub(crate) const FAINT: AdaptiveColor = tone(rgb(0x727c77), rgb(0x7a857f));
    /// The accent as a mark: text, a bar, a check (`brand`).
    pub(crate) const ACCENT: AdaptiveColor = tone(rgb(0x3aab0e), rgb(0x62dc2e));
    /// The accent as a fill (`brand-fill`).
    pub(crate) const ACCENT_FILL: AdaptiveColor = tone(rgb(0x62dc2e), rgb(0x62dc2e));
    /// What sits on the accent fill (`on-brand`).
    pub(crate) const ON_ACCENT: AdaptiveColor = tone(rgb(0x0b2203), rgb(0x0b2203));
    /// The selected tab's label in the bottom bar: the text colour in light,
    /// the bright brand green in dark, where muted text on the dark sheet
    /// would leave no selected state to see.
    pub(crate) const TAB_ACTIVE: AdaptiveColor = tone(rgb(0x0e1412), rgb(0x62dc2e));
    /// A whisper of the text color under the pointer (`hover`).
    pub(crate) const HOVER: AdaptiveColor = tone(rgb_a(0x0e1412, 0.05), rgb_a(0xf2f5f3, 0.05));
    /// The dimmed page behind a dialog, the same in both appearances
    /// (`scrim`).
    pub(crate) const SCRIM: AdaptiveColor = tone(rgb_a(0x0e1814, 0.32), rgb_a(0x0e1814, 0.32));
    /// The recess a segmented control lies in, below every surface (`well`).
    pub(crate) const WELL: AdaptiveColor = tone(rgb(0xe9edeb), rgb(0x060808));
    /// The desktop sidebar, beside the page (`sidebar`).
    pub(crate) const SIDEBAR: AdaptiveColor = tone(rgb(0xf1f4f2), rgb(0x0d1010));
    /// The sidebar's selected row (`sidebar-accent`).
    pub(crate) const SIDEBAR_SELECTED: AdaptiveColor = tone(rgb(0xffffff), rgb(0x1c2220));
    /// The sidebar's edge and the header's hairline (`sidebar-border`).
    pub(crate) const SIDEBAR_BORDER: AdaptiveColor = tone(rgb(0xe3e8e5), rgb(0x1c2120));
    /// A switch's track, off: a flat grey (`track`).
    pub(crate) const TRACK: AdaptiveColor = tone(rgb(0xe1e6e3), rgb(0x2a312f));
    /// A switch's track, on: the brand's green (`primary`).
    pub(crate) const TRACK_ON: AdaptiveColor = tone(rgb(0x62dc2e), rgb(0x5bd62a));
    /// A switch's knob, on and off: a plain white bead (`knob`).
    pub(crate) const KNOB: AdaptiveColor = tone(rgb(0xffffff), rgb(0xf7f9f8));
}

/// Tinted backgrounds under a mark of the same tone.
pub(crate) mod tints {
    use super::{AdaptiveColor, rgb_a, tone};

    /// Under the accent (`brand-tint`: the brand at 11 %, 14 % in dark).
    pub(crate) const ACCENT: AdaptiveColor = tone(rgb_a(0x3aab0e, 0.11), rgb_a(0x62dc2e, 0.14));
}

/// Translucent fills for floating glass surfaces.
pub(crate) mod glass {
    use super::{AdaptiveColor, rgb_a, tone};

    /// The fallback tint under a floating toolbar's glass material: nearly
    /// clear in light, so the `glassEffect` material (Liquid Glass on iOS 26+,
    /// NSH's own glass shader on Android 13+) shows through; an elevated,
    /// mostly opaque sheet in dark, where glass over a near-black page would
    /// not read as a bar at all.
    pub(crate) const BAR: AdaptiveColor = tone(rgb_a(0xffffff, 0.14), rgb_a(0x1c2321, 0.72));
    /// The sheet behind a page's floating title bar: the page colour, mostly
    /// opaque, so scrolling cards stay readable while the bar fades its title
    /// in and out.
    pub(crate) const HEADER: AdaptiveColor = tone(rgb_a(0xf7f9f8, 0.88), rgb_a(0x0a0c0c, 0.86));
    /// The specular rim of a floating glass toolbar: a bright white hairline
    /// in light appearance, a faint one in dark — but strong enough there to
    /// trace the capsule against the bar's own dark sheet.
    pub(crate) const BORDER: AdaptiveColor = tone(rgb_a(0xffffff, 0.62), rgb_a(0xffffff, 0.28));
    /// The selected tab's pill in the bottom bar: the brand tint in light;
    /// in dark, a brighter, denser green wash that reads against the bar's
    /// own dark sheet, where the ordinary 14 % brand tint would vanish.
    pub(crate) const SELECTED: AdaptiveColor = tone(rgb_a(0x3aab0e, 0.11), rgb_a(0x62dc2e, 0.26));
}

/// Corner radii (`theme.json`'s `radius-card`, `radius`, `radius-control`).
pub(crate) mod radius {
    /// A card.
    pub(crate) const CARD: f32 = 16.0;
    /// A well inside a card.
    pub(crate) const INSET: f32 = 12.0;
    /// A control (rows of the sidebar).
    pub(crate) const CONTROL: f32 = 8.0;
}

/// The motion the controls share (`theme.ts`'s `motion`).
pub(crate) mod motion {
    use super::Spring;

    /// A knob or a segmented control's thumb travelling (gpui-kit's
    /// `spring_move`: 280 ms, a damping ratio of 0.85).
    pub(crate) const MOVE: Spring = Spring {
        stiffness: 504.0,
        damping: 38.0,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };

    /// A tab bar's highlight travelling: the shared move's stiffness,
    /// under-damped (ratio 0.36), so it overshoots the slot it lands on and
    /// rocks back and forth once or twice before settling.
    pub(crate) const BOUNCE: Spring = Spring {
        stiffness: 504.0,
        damping: 16.0,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };

    /// The highlight arriving at either end of the bar: the same stiffness,
    /// more under-damped (ratio 0.29) than [`BOUNCE`]. At the ends the clamp
    /// cuts the outward swing off, so the rebound back inside is the one
    /// seen; a lighter damping gives it more room to swing and to rock back
    /// again without ever leaving the bar.
    pub(crate) const BOUNCE_EDGE: Spring = Spring {
        stiffness: 504.0,
        damping: 13.0,
        mass: 1.0,
        velocity: None,
        frame_rate: None,
    };
}

/// A hairline ring around the box: `width` out, no blur.
const fn ring(width: f32, color: Rgba) -> BoxShadow {
    BoxShadow {
        offset_x: px(0.0),
        offset_y: px(0.0),
        blur: px(0.0),
        spread: px(width),
        color: color.to_packed(),
        inset: false,
    }
}

/// A box shadow outside the box.
const fn drop(y: f32, blur: f32, color: Rgba) -> BoxShadow {
    BoxShadow {
        offset_x: px(0.0),
        offset_y: px(y),
        blur: px(blur),
        spread: px(0.0),
        color: color.to_packed(),
        inset: false,
    }
}

/// A box shadow inside the box.
const fn inner(y: f32, blur: f32, color: Rgba) -> BoxShadow {
    BoxShadow {
        offset_x: px(0.0),
        offset_y: px(y),
        blur: px(blur),
        spread: px(0.0),
        color: color.to_packed(),
        inset: true,
    }
}

const WHITE: u32 = 0xffffff;
const BLACK: u32 = 0x000000;
/// The light theme's shadows: a green-tinged black (`rgba(14,24,20,..)`).
const INK: u32 = 0x0e1814;

/// A surface's finish (`finishes.json`): a fill and a gradient over it, its
/// shadows, a rim. Cards are one flat fill in a hairline; what is lit is
/// green glass (`Accent`), other buttons the same glass without color
/// (`Clear`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Finish {
    /// A card.
    Card,
    /// A well sunk into a card.
    Inset,
    /// Any button but the main action: clear glass.
    Clear,
    /// The main action: green glass.
    Accent,
    /// A knob over a track.
    Knob,
    /// A segmented control's selected segment.
    Thumb,
}

/// What a [`Finish`] sets.
struct Look {
    /// The background color under the gradient.
    fill: Option<AdaptiveColor>,
    /// The gradient's stops, top to bottom, at fractions of the height.
    stops: &'static [(AdaptiveColor, f32)],
    /// The shadows in light appearance.
    light: &'static [BoxShadow],
    /// The shadows in dark appearance.
    dark: &'static [BoxShadow],
    /// The rim's color (the caller sets its width).
    border: Option<AdaptiveColor>,
}

const fn stop(light: Rgba, dark: Rgba, at: f32) -> (AdaptiveColor, f32) {
    (tone(light, dark), at)
}

const CARD: Look = Look {
    fill: None,
    stops: &[
        stop(rgb(0xffffff), rgb(0x131716), 0.0),
        stop(rgb(0xffffff), rgb(0x111414), 1.0),
    ],
    light: &[drop(1.0, 2.0, rgb_a(INK, 0.03))],
    dark: &[],
    border: None,
};

const INSET: Look = Look {
    fill: None,
    stops: &[],
    light: &[],
    dark: &[],
    border: None,
};

const CLEAR: Look = Look {
    fill: Some(tone(rgb(0xfcfdfc), rgb(0x202624))),
    stops: &[
        stop(rgb(0xffffff), rgb(0x262d2a), 0.0),
        stop(rgb(0xf8faf9), rgb(0x1c2220), 1.0),
    ],
    light: &[drop(1.0, 2.0, rgb_a(0x0e2818, 0.06))],
    dark: &[inner(1.0, 0.0, rgb_a(WHITE, 0.09))],
    border: Some(tone(rgb_a(0x465c53, 0.2), rgb_a(0xd6e8e0, 0.15))),
};

const ACCENT: Look = Look {
    fill: Some(tone(rgb(0x84e755), rgb(0x64e437))),
    stops: &[
        stop(rgb(0x9bf06d), rgb(0x7eef4f), 0.0),
        stop(rgb(0x78e14a), rgb(0x57d92b), 1.0),
    ],
    light: &[
        inner(1.0, 0.0, rgb_a(WHITE, 0.65)),
        drop(1.0, 2.0, rgb_a(0x2e7812, 0.16)),
    ],
    dark: &[inner(1.0, 0.0, rgb_a(0xf4ffe8, 0.5))],
    border: Some(tone(rgb_a(0x4eb626, 0.75), rgb_a(0x40ba1c, 0.9))),
};

const KNOB: Look = Look {
    fill: None,
    stops: &[],
    // A hairline and a soft drop in light appearance, a darker drop alone in
    // dark; no highlight, no gradient.
    light: &[ring(0.5, rgb_a(INK, 0.1)), drop(0.5, 2.0, rgb_a(INK, 0.2))],
    dark: &[drop(0.5, 2.0, rgb_a(BLACK, 0.35))],
    border: None,
};

const THUMB: Look = Look {
    fill: Some(tone(rgb(0xffffff), rgb(0x2b3230))),
    stops: &[],
    light: &[drop(1.0, 2.0, rgb_a(INK, 0.08))],
    dark: &[],
    border: Some(tone(rgb_a(INK, 0.06), rgb_a(WHITE, 0.0))),
};

impl Finish {
    fn look(self) -> &'static Look {
        match self {
            Finish::Card => &CARD,
            Finish::Inset => &INSET,
            Finish::Clear => &CLEAR,
            Finish::Accent => &ACCENT,
            Finish::Knob => &KNOB,
            Finish::Thumb => &THUMB,
        }
    }

    /// Its shadows in light and in dark appearance.
    pub(crate) fn shadows(self) -> (&'static [BoxShadow], &'static [BoxShadow]) {
        let look = self.look();
        (look.light, look.dark)
    }
}

/// Styling with the gallery's [`Finish`]es; every [`Styled`] element has it.
pub(crate) trait Finished: Styled + Sized {
    /// The whole finish: its color and gradient, its shadows, its rim color.
    fn finish(self, finish: Finish) -> Self {
        let look = finish.look();
        let mut this = self.finish_fill(finish).finish_shadow(finish);
        if let Some(border) = look.border {
            this = this.border_color(border);
        }
        this
    }

    /// Its background color and gradient only.
    fn finish_fill(self, finish: Finish) -> Self {
        let look = finish.look();
        let mut this = self;
        if let Some(fill) = look.fill {
            this = this.bg(fill);
        }
        match look.stops {
            [(from, from_at), rest @ ..] if !rest.is_empty() => {
                this = this
                    .bg_linear_to_b()
                    .gradient_from(*from)
                    .gradient_from_position(percentage(*from_at));
                if let [(via, via_at), _] = rest {
                    this = this
                        .gradient_via(*via)
                        .gradient_via_position(percentage(*via_at));
                }
                let (to, to_at) = rest[rest.len() - 1];
                this.gradient_to(to).gradient_to_position(percentage(to_at))
            }
            _ => this,
        }
    }

    /// Its shadows only.
    fn finish_shadow(self, finish: Finish) -> Self {
        let (light, dark) = finish.shadows();
        self.adaptive_shadow(light.iter().copied(), dark.iter().copied())
    }

    /// Box shadows for each appearance.
    fn adaptive_shadow(
        self,
        light: impl IntoIterator<Item = BoxShadow>,
        dark: impl IntoIterator<Item = BoxShadow>,
    ) -> Self {
        let dark: Vec<BoxShadow> = dark.into_iter().collect();
        self.shadow(light)
            .dark(move |s: StyleRefinement| s.shadow(dark))
    }
}

impl<T: Styled + Sized> Finished for T {}
