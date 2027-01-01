//! The app's Rust UI: its root component, which `nsh run`, `nsh package`
//! and `cargo run` mount.
//!
//! It is written once and adapts to how the two families of device are used:
//!
//! * a **phone** (`Idiom::Phone`) gets the touch conventions — a bottom tab
//!   bar within thumb reach, edge-to-edge content that respects the safe
//!   area (the notch and the home indicator), large titles and rows sized
//!   for a finger;
//! * a **desktop** (`Idiom::Desktop`, and a wide browser) gets the pointer
//!   conventions — a persistent left sidebar to navigate, a header bar over
//!   a centred column of content, and hover feedback on the things a mouse
//!   can point at.
//!
//! Both layouts drive the *same* pages and the *same* signals, so the app
//! reads as one native app on every platform. The controls take the look of
//! NSH's gallery ([`theme`]): flat cards holding a sunk well, clear and green
//! pill buttons, a springing switch and a segmented control.
//!
//! Its text is in English, Simplified Chinese and Japanese (`locales/`, a file
//! per language):
//! every label is a key that [`t!`] reads in the language the app shows, the
//! user's own unless Settings picks one ([`set_locale`]). A text reads its key
//! in a closure ([`tr`]), so a new language changes it in place.

mod theme;
mod update_net;

use std::time::Duration;

use nsh_base::{
    AlertDialogInput, AlertDialogOptions, alert_dialog, dialog, nav_page, nav_stack, progress,
};
use nsh_core::{
    Bounds, GlassEffect, Points,
    platform::{Locale, Os},
    prelude::*,
    runtime::{UpdatePrompt, UpdatePromptOptions, prompt_for_update, set_update_presenter},
    t,
};
use theme::{Finish, Finished, colors, glass, motion, radius, tints};

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from
/// `demo-nsh/native` (`README.md`, "Adding a TSX entry").
#[native_module("demo-nsh/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// A destination in the navigation: an icon, a title and the page it opens.
struct Destination {
    icon: &'static str,
    /// The key of its title (`locales/<language>.yml`).
    title: &'static str,
}

/// The four destinations, shared by the bottom bar and the sidebar.
const DESTINATIONS: [Destination; 4] = [
    Destination {
        icon: "🏠",
        title: "nav.home",
    },
    Destination {
        icon: "🧭",
        title: "nav.discover",
    },
    Destination {
        icon: "💬",
        title: "nav.dialog",
    },
    Destination {
        icon: "⚙️",
        title: "nav.settings",
    },
];

/// A subsection linked from Home: a page of its own, opened inside the Home
/// tab with a Back button. Its icon, title, summary and body are keys.
struct Section {
    icon: &'static str,
    title: &'static str,
    subtitle: &'static str,
    body: &'static str,
}

/// The Home subsections, in the order the card lists them.
const SECTIONS: [Section; 3] = [
    Section {
        icon: "🧱",
        title: "home.section_layout",
        subtitle: "home.section_layout_sub",
        body: "home.section_layout_body",
    },
    Section {
        icon: "🧠",
        title: "home.section_state",
        subtitle: "home.section_state_sub",
        body: "home.section_state_body",
    },
    Section {
        icon: "🧭",
        title: "home.section_nav",
        subtitle: "home.section_nav_sub",
        body: "home.section_nav_body",
    },
];

/// The keys of the rows on the Discover page; selecting one highlights it.
const DISCOVER: [&str; 6] = [
    "discover.reactive",
    "discover.native",
    "discover.safe_area",
    "discover.idioms",
    "discover.tokens",
    "discover.tests",
];

/// The choices of the appearance control, by the key of their label.
const APPEARANCES: [(&str, Appearance); 3] = [
    ("settings.system", Appearance::System),
    ("settings.light", Appearance::Light),
    ("settings.dark", Appearance::Dark),
];

/// The choices of the language list: the system's (`None`), then each
/// language in `locales/`, named in itself, as a language list
/// names them, so one can find it whatever the language shown.
const LANGUAGES: [(Option<&str>, &str); 4] = [
    (None, ""),
    (Some("en"), "English"),
    (Some("zh"), "简体中文"),
    (Some("ja"), "日本語"),
];

/// The text of `key` in the language the app shows, read in a closure so
/// that a text showing it changes in place when [`set_locale`] picks
/// another.
fn tr(key: &'static str) -> impl Fn() -> String + Copy + 'static {
    move || t!(key)
}

/// The application's root component.
#[component]
pub fn App() -> impl IntoElement {
    let tab = signal(0_usize);
    let count = signal(0_u32);
    // The Home subsection open over the page, if any (`SECTIONS` index).
    let section = signal(None::<usize>);
    let selected = signal(0_usize);
    let appearance = signal(Appearance::System);
    let notifications = signal(true);
    let haptics = signal(false);
    // Empty until a dialog closes ("None yet" shows, in the app's language).
    let answer = signal(SharedString::default());
    let dialog_open = signal(false);
    // The language Settings picked: `None` follows the user's.
    let language = signal(None::<&'static str>);

    // The floating tab bar's slide: 0 shows it at the foot of the screen, and
    // the bar's own laid-out height (the capsule plus the safe-area gap under
    // it) pushes it just below the edge. Opening a Home subsection pushes it
    // down out of sight; coming back brings it up again.
    let tab_bar_slide = animated_value(0.0);
    // The bar's height as laid out (0 before the first layout): how far the
    // slide has to travel to clear the capsule.
    let tab_bar_height = signal(0.0_f32);
    effect({
        let tab_bar_slide = tab_bar_slide.clone();
        move || {
            let hide = tab.get() == 0 && section.get().is_some();
            let distance = tab_bar_height.get();
            tab_bar_slide.timing(
                if hide { distance } else { 0.0 },
                TAB_BAR_SLIDE_MS,
                Easing::EaseInOut,
            );
        }
    });

    // The idiom does not change while the app runs, so the layout is chosen
    // once here; the page a signal selects is rebuilt reactively below.
    let desktop = is_desktop();

    // Closing the window quits the app on every desktop. With the default
    // (`QuitMode::Platform`) macOS keeps the app running in the Dock, and a
    // Dock reopen with no visible window shows the hidden, borderless app
    // host: an empty window. Off the desktops this has no effect.
    nsh_core::element::desktop::set_quit_mode(nsh_core::desktop::QuitMode::LastWindowClosed);

    // App updates (`nsh.json` `"updater"`: the latest GitHub Release's
    // `latest.json`): check once, quietly, at startup. Nothing shows when the
    // app is up to date, the check fails or the user skipped the version;
    // otherwise the app's own update dialog asks ([`update_dialog`]).
    // `nsh run`, `cargo run` and the web never find one. On the phones NSH
    // would ask in the system's alert, so the app checks there itself
    // ([`check_quietly`]).
    let updates = Updates::install();
    if asks_itself() {
        spawn(check_quietly(updates));
    } else {
        spawn(prompt_for_update(
            UpdatePromptOptions::default()
                .quiet(true)
                .locale(locale().to_string()),
        ));
    }

    // Window model v2 (nsh 0.11): the app host never shows, so a desktop app
    // declares its own window — with a title bar, resizable and movable.
    // Off the desktops `window()` shows its content in the app's one surface.
    nsh_core::element::desktop::window()
        .id("main")
        .title("demo-nsh")
        .default_size(size(px(900.0), px(640.0)))
        .content(move || {
            let body = dynamic(move || match tab.get() {
                0 => home_stack(count, section, desktop).into_element(),
                1 => discover_page(selected, desktop).into_element(),
                2 => dialog_page(answer, dialog_open, desktop).into_element(),
                3 => settings_page(appearance, language, notifications, haptics, updates, desktop)
                    .into_element(),
                _ => home_stack(count, section, desktop).into_element(),
            });

            let shell = if desktop {
                desktop_shell(tab, section, body).into_element()
            } else {
                phone_shell(tab, section, tab_bar_slide, tab_bar_height, body).into_element()
            };
            // The update dialog sits over whichever page shows on the
            // desktops (NSH's prompt). On the phones the check and its
            // progress show inline in Settings instead of a pop-up.
            view()
                .flex_1()
                .child(shell)
                .when(!asks_itself(), |v| v.child(update_dialog(updates)))
        })
}

// --- The two shells -------------------------------------------------------

/// The room the floating tab bar takes at the foot of a phone page: the
/// capsule, the gap under it and the home indicator. A scrollable page leaves
/// this much at the end of its content, so the last row can scroll clear of
/// the bar.
const PHONE_BAR_CLEARANCE: f32 = 84.0;

/// The gap under the floating tab bar (the safe area plus this): the slide
/// that hides the bar has to clear the capsule by this much so none of it
/// stays on screen.
const TAB_BAR_SAFE_GAP: f32 = 8.0;

/// How long the tab bar takes to slide down out of sight when a Home
/// subsection opens, and to slide back up when it closes.
const TAB_BAR_SLIDE_MS: f32 = 260.0;

/// A page's column of content: the phone's 16pt gutters, and on a desktop a
/// centred column at most 720pt wide with 32pt gutters. The navigation stack
/// itself runs full width, so its slide transition has no edge for the page
/// below to show through; this is where the inset goes instead.
fn page_column(desktop: bool) -> View {
    view()
        .w_full()
        .flex_col()
        .when(!desktop, |v| v.px_4())
        .when(desktop, |v| v.self_center().max_w(px(720.0)).px_8())
}

/// The phone layout: content above a floating glass tab bar, inside the safe
/// area. The content runs behind the bar to the screen's bottom edge and the
/// bar's own area is clear, so the glass floats over the page and blurs what
/// scrolls past it. A gap keeps the bar above the home indicator.
///
/// The bar slides down out of sight while a Home subsection is open (the
/// slide comes from [`tab_bar_slide`] in [`App`]) and comes back up when the
/// subsection closes. [`tab_bar_height`] records the bar's laid-out height so
/// the slide covers the capsule and the gap under it.
fn phone_shell(
    tab: Signal<usize>,
    section: Signal<Option<usize>>,
    tab_bar_slide: AnimatedValue,
    tab_bar_height: Signal<f32>,
    body: AnyElement,
) -> impl IntoElement {
    view()
        .relative()
        .flex_1()
        .flex_col()
        .bg(colors::BACKGROUND)
        .text_color(colors::TEXT)
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .pt_safe_area()
                .child(body),
        )
        .child(
            view()
                .absolute()
                .left_0()
                .right_0()
                .bottom_0()
                .pointer_events(move || {
                    if tab.get() == 0 && section.get().is_some() {
                        PointerEvents::None
                    } else {
                        PointerEvents::BoxNone
                    }
                })
                .pb_safe_area_plus(px(TAB_BAR_SAFE_GAP))
                .px_4()
                .on_layout(move |frame: &Bounds<Points>| {
                    tab_bar_height.set(frame.size.height.0);
                })
                .bind_translate_y(&tab_bar_slide)
                .child(bottom_tab_bar(tab, section)),
        )
}

/// The desktop layout: a sidebar beside a header bar over the content.
fn desktop_shell(
    tab: Signal<usize>,
    section: Signal<Option<usize>>,
    body: AnyElement,
) -> impl IntoElement {
    view()
        .flex_1()
        .flex_row()
        .bg(colors::BACKGROUND)
        .text_color(colors::TEXT)
        .child(sidebar(tab))
        .child(
            view()
                .flex_1()
                .flex_col()
                .child(
                    // A breadcrumb over a hairline, as the gallery's pane.
                    view()
                        .h(px(52.0))
                        .px_6()
                        .flex_row()
                        .items_center()
                        .gap_2()
                        .border_b_1()
                        .border_b_color(colors::SIDEBAR_BORDER)
                        .child(
                            text(tr("nav.pages"))
                                .text_size(px(14.0))
                                .text_color(colors::MUTED),
                        )
                        .child(text("›").text_size(px(14.0)).text_color(colors::FAINT))
                        .child(
                            text(move || t!(DESTINATIONS[tab.get()].title))
                                .text_size(px(14.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors::TEXT),
                        )
                        // On a Home subsection the trail goes one level deeper.
                        .child(
                            text(move || match (tab.get(), section.get()) {
                                (0, Some(index)) if index < SECTIONS.len() => {
                                    format!("› {}", t!(SECTIONS[index].title))
                                }
                                _ => String::new(),
                            })
                            .text_size(px(14.0))
                            .text_color(colors::MUTED),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .child(body),
                ),
        )
}

// --- Navigation -----------------------------------------------------------

/// A phone floating tab bar: one pressable tab per destination on a pill
/// liquid-glass capsule (both ends full circles), with a green tint sliding
/// behind the selected tab's icon and label like the gallery's segmented
/// thumb, floating above the home indicator. The highlight fills its whole
/// tab slot, so the gap around it (the bar's 4pt padding plus its 1pt border,
/// 5pt in all) is even on every side and its 27.5pt pill ends sit concentric
/// with the bar's 32.5pt ends. The glass material draws the body, edge
/// refraction and inner highlight (`glassEffect`); a white hairline adds the
/// specular rim, and a near-clear tint backs the backdrop blur where the
/// platform has no glass material. No outer shadow, so nothing draws outside
/// the capsule's shape.
fn bottom_tab_bar(tab: Signal<usize>, section: Signal<Option<usize>>) -> impl IntoElement {
    // The capsule's padding and border, and the gap between tab slots.
    const PAD: f32 = 4.0;
    const GAP: f32 = 4.0;
    const BORDER: f32 = 1.0;
    let count = DESTINATIONS.len() as f32;
    // Its width as laid out (0 before the first layout).
    let width = signal(0.0_f32);
    let slot = computed(move || {
        ((width.get() - 2.0 * BORDER - 2.0 * PAD - (count - 1.0) * GAP) / count).max(0.0)
    });
    // The highlight's offset: the first tab jumps, later taps bounce to the
    // new one and rock back and forth as they land.
    let x = animated_value(0.0);
    // A ramp (`max(v, 0)`) wide enough for every offset a bounce can reach:
    // straight through the origin between its two breakpoints, flat past
    // them. Two of them clamp x to the bar's padding: the bounce may rock
    // into its neighbours, but never past the first or last slot, so the
    // 4pt padding and 1pt border stay clear.
    const RAMP: f32 = 1_000.0;
    let span = animated_value(RAMP);
    let over = x.sub(&span).interpolate(&[-RAMP, 0.0, RAMP], &[0.0, 0.0, RAMP]);
    let under = x.mul(-1.0).interpolate(&[-RAMP, 0.0, RAMP], &[0.0, 0.0, RAMP]);
    let shown = x.sub(&over).add(&under);
    let placed = stored(false);
    effect(move || {
        let index = tab.get();
        let to = index as f32 * (slot.get() + GAP);
        if width.get() <= 0.0 {
            return;
        }
        if placed.replace(true) {
            // The two end slots show the rebound back inside: give it the
            // livelier spring.
            let spring = if index == 0 || index + 1 == DESTINATIONS.len() {
                motion::BOUNCE_EDGE
            } else {
                motion::BOUNCE
            };
            x.spring(to, spring);
        } else {
            x.set(to);
        }
    });
    view()
        .flex_row()
        .items_center()
        .gap_1()
        .p_1()
        .rounded_full()
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(glass::BORDER)
        .bg(glass::BAR)
        .backdrop_blur(px(24.0))
        .glass_effect(GlassEffect::Regular)
        .on_layout(move |frame: &Bounds<Points>| {
            let w = frame.size.width.0;
            width.set(w);
            let inner = (w - 2.0 * BORDER - 2.0 * PAD - (count - 1.0) * GAP).max(0.0);
            span.set(((count - 1.0) * (inner / count + GAP)).max(0.0));
        })
        .child(
            view()
                .absolute()
                .top(px(PAD))
                .left(px(PAD))
                .bottom(px(PAD))
                .w(move || px(slot.get()))
                .rounded_full()
                .bg(glass::SELECTED)
                .pointer_events(PointerEvents::None)
                .bind_translate_x(&shown),
        )
        .children(DESTINATIONS.iter().enumerate().map(|(index, item)| {
            let active = move || tab.get() == index;
            // The bar is slid out of sight while a Home subsection is open:
            // its tabs take no presses either, so a touch there reaches the
            // page instead of a bar that is not on screen.
            let hidden = move || tab.get() == 0 && section.get().is_some();
            view()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .role(AccessibilityRole::Tab)
                .accessibility_state(move || AccessibilityState {
                    selected: active(),
                    ..AccessibilityState::default()
                })
                .disabled(hidden)
                .on_press(move || {
                    if !hidden() {
                        tab.set(index);
                    }
                })
                .child(
                    view()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .py_2()
                        .px_4()
                        .child(
                            text(item.icon)
                                .text_size(px(18.0))
                                .text_color(move || {
                                    if active() {
                                        colors::ON_ACCENT
                                    } else {
                                        colors::MUTED
                                    }
                                }),
                        )
                        .child(
                            text(tr(item.title))
                                .text_size(px(11.0))
                                .font_weight(FontWeight::MEDIUM)
                                .style_when(active, |s| s.font_weight(FontWeight::SEMIBOLD))
                                .text_color(move || {
                                    if active() {
                                        colors::ON_ACCENT
                                    } else {
                                        colors::MUTED
                                    }
                                }),
                        ),
                )
        }))
}

/// A desktop sidebar (the gallery's): the app over its destinations, on the
/// sidebar's own fill with a hairline at its edge.
fn sidebar(tab: Signal<usize>) -> impl IntoElement {
    view()
        .w(px(240.0))
        .bg(colors::SIDEBAR)
        .border_r_1()
        .border_r_color(colors::SIDEBAR_BORDER)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .px_5()
                .pt_5()
                .pb_3()
                .child(
                    view()
                        .size(px(32.0))
                        .rounded(px(8.0))
                        .border_curve(BorderCurve::Continuous)
                        .items_center()
                        .justify_center()
                        .bg(colors::ACCENT_FILL)
                        .finish(Finish::Accent)
                        .child(
                            text("N")
                                .text_size(px(16.0))
                                .font_weight(FontWeight::BOLD)
                                .text_color(colors::ON_ACCENT),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .gap(px(1.0))
                        .child(
                            text("NSH Demo")
                                .text_size(px(16.0))
                                .font_weight(FontWeight::SEMIBOLD)
                                .text_color(colors::TEXT),
                        )
                        .child(
                            text(format!("NSH · {}", os().name()))
                                .text_size(px(12.0))
                                .text_color(colors::MUTED),
                        ),
                ),
        )
        .child(
            view()
                .flex_1()
                .px_3()
                .gap(px(2.0))
                .child(
                    text(move || t!("nav.pages").to_uppercase())
                        .text_size(px(11.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors::FAINT)
                        .letter_spacing(px(0.6))
                        .px(px(10.0))
                        .pt_4()
                        .pb(px(6.0)),
                )
                .children(
                    DESTINATIONS
                        .iter()
                        .enumerate()
                        .map(|(index, item)| sidebar_row(tab, index, item)),
                ),
        )
}

/// A destination in the sidebar: an accent bar and the sidebar's selected
/// fill when selected, a whisper of the text color under the pointer
/// otherwise.
fn sidebar_row(tab: Signal<usize>, index: usize, item: &'static Destination) -> impl IntoElement {
    let active = move || tab.get() == index;
    let fill = colors::SIDEBAR_SELECTED;
    let hover = colors::HOVER;
    view()
        .h(px(36.0))
        .flex_row()
        .items_center()
        .gap(px(10.0))
        .px(px(10.0))
        .rounded(px(radius::CONTROL))
        .role(AccessibilityRole::Button)
        .accessibility_state(move || AccessibilityState {
            selected: active(),
            ..AccessibilityState::default()
        })
        .style_when(active, |s| s.bg(fill))
        .hover(|s| s.bg(move || if active() { fill } else { hover }))
        .active(|s| s.bg(fill))
        .on_press(move || tab.set(index))
        .child(
            view()
                .absolute()
                .left_0()
                .top(px(9.0))
                .w(px(3.0))
                .h(px(18.0))
                .rounded(px(1.5))
                .bg(colors::ACCENT)
                .opacity(move || if active() { 1.0_f32 } else { 0.0 }),
        )
        .child(text(item.icon).text_size(px(16.0)))
        .child(
            text(tr(item.title))
                .number_of_lines(1)
                .flex_1()
                .text_size(px(14.0))
                .style_when(active, |s| s.font_weight(FontWeight::SEMIBOLD))
                .text_color(move || {
                    if active() {
                        colors::TEXT
                    } else {
                        colors::MUTED
                    }
                }),
        )
}

// --- Shared building blocks ----------------------------------------------

/// A page's title bar fades out as a whole while scrolling up — text and
/// translucent sheet together — and fades back in only once the scroll
/// reaches the top of the page. The whole bar shares one opacity, so once
/// hidden it disappears completely and stops covering the content below.
/// The `[AnimatedValue]` is driven by the page's scroll view; the bar floats
/// over the top of the scroll content, so fading it never moves the cards.
fn title_block(
    title: &'static str,
    subtitle: &'static str,
    desktop: bool,
    opacity: AnimatedValue,
) -> impl IntoElement {
    title_bar(title, subtitle, desktop, opacity, None)
}

/// A [`title_block`] with an optional button in front of the title (a
/// subsection's Back button). The button shares the title's line, so the bar
/// keeps the Home page's height, and it fades with the bar. Once the bar is
/// hidden the button stops taking touches too (Android skips views at
/// alpha 0 in its hit test), so Back is reached by scrolling back to the top
/// or with the system back button.
fn title_bar(
    title: &'static str,
    subtitle: &'static str,
    desktop: bool,
    opacity: AnimatedValue,
    leading: Option<AnyElement>,
) -> impl IntoElement {
    let gap = if desktop { 32.0 } else { 16.0 };
    view()
        .h(px(104.0))
        .bg(glass::HEADER)
        .backdrop_blur(px(20.0))
        .pointer_events(PointerEvents::BoxNone)
        .bind_opacity(&opacity)
        .child(
            view()
                .flex_row()
                .items_center()
                .gap_2()
                .pt_6()
                .pb_4()
                .px(px(gap))
                .when_some(leading, |v, leading| v.child(leading))
                .child(
                    view()
                        .flex_col()
                        .flex_1()
                        .min_w(px(0.0))
                        .gap_1()
                        .child(
                            text(tr(title))
                                .text_size(px(if desktop { 26.0 } else { 32.0 }))
                                .font_weight(FontWeight::BOLD)
                                .text_color(colors::TEXT),
                        )
                        .child(
                            text(tr(subtitle))
                                .text_size(px(14.0))
                                .text_color(colors::MUTED),
                        ),
                ),
        )
}

/// Title opacity, 1 when shown; shared by the scroll handler and the header.
fn title_opacity() -> AnimatedValue {
    animated_value(1.0)
}

/// How much the scroll offset has to move before the title fades out. Any
/// upward movement counts, so the bar starts leaving before the content
/// slides under it.
const TITLE_SCROLL_SLOP: f32 = 0.0;

/// The scroll offset at or below which the title fades back in: the top of
/// the page's content.
const TITLE_REVEAL_OFFSET: f32 = 0.0;

/// How long the title takes to fade out, and to fade back in. The fade-out
/// is quick so a half-transparent bar does not sit over the content that
/// scrolls up beneath it.
const TITLE_FADE_OUT_MS: f32 = 120.0;
const TITLE_FADE_IN_MS: f32 = 220.0;

/// Update the title's opacity from a scroll offset: fade out on upward
/// scrolling (content moving up, offset growing); fade back in only when the
/// scroll returns to the top of the page. The state holds the lowest offset
/// seen since the title was last shown and whether it is shown, so a slow
/// upward drag still accumulates past the slop instead of being ignored.
fn title_on_scroll(opacity: &AnimatedValue, state: Stored<(f32, f32)>, offset: f32) {
    let (anchor, shown) = state.with(|s| {
        let previous = *s;
        if offset < s.0 {
            s.0 = offset;
        }
        previous
    });
    let target = if offset <= TITLE_REVEAL_OFFSET {
        1.0
    } else if offset > anchor + TITLE_SCROLL_SLOP {
        0.0
    } else {
        shown
    };
    if target != shown {
        state.with(|s| {
            s.1 = target;
            if target == 1.0 {
                s.0 = offset;
            }
        });
        let ms = if target == 1.0 {
            TITLE_FADE_IN_MS
        } else {
            TITLE_FADE_OUT_MS
        };
        opacity.timing(target, ms, Easing::EaseInOut);
    }
}

/// A card (the gallery's `Card`): a lit surface with a title and a subtitle
/// (both keys), then its content on the inset sunk into it.
fn card(
    title: &'static str,
    subtitle: &'static str,
    content: impl IntoElement,
) -> impl IntoElement {
    view()
        .bg(colors::SURFACE)
        .rounded(px(radius::CARD))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(colors::BORDER)
        .p(px(5.0))
        .finish(Finish::Card)
        .child(
            view()
                .gap(px(2.0))
                .px(px(11.0))
                .pt(px(11.0))
                .pb(px(12.0))
                .child(
                    text(tr(title))
                        .text_size(px(17.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(colors::TEXT),
                )
                .child(
                    text(tr(subtitle))
                        .number_of_lines(2)
                        .text_size(px(13.0))
                        .text_color(colors::MUTED),
                ),
        )
        .child(content)
}

/// The darker surface inside a card (the gallery's `Inset`).
fn inset() -> View {
    view()
        .bg(colors::INSET)
        .rounded(px(radius::INSET))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .border_color(colors::LINE)
        .finish(Finish::Inset)
}

/// An inset holding rows (their hairlines run edge to edge of the text).
fn rows() -> View {
    inset().px(px(14.0)).py(px(2.0))
}

/// A row inside an inset (the gallery's `Row`), with a hairline above all
/// but the first.
fn row(first: bool) -> View {
    view()
        .min_h(px(48.0))
        .flex_row()
        .items_center()
        .gap_3()
        .when(!first, |v| v.border_t_1().border_t_color(colors::LINE))
}

/// A [`button`]'s look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ButtonVariant {
    /// The main action: green glass.
    Accent,
    /// Any other action: clear glass with a rim.
    Secondary,
}

/// The smallest target a finger gets (the gallery's `TOUCH_TARGET`).
const TOUCH_TARGET: f32 = 44.0;

/// A small pill button (the gallery's `buttonLook({ size: "small" })`): 24 pt
/// with a pointer, 36 pt on a touch screen; the difference to [`TOUCH_TARGET`]
/// is added back as hit slop so a finger still gets the full target.
fn button_metrics() -> (f32, f32, f32) {
    if is_desktop() {
        (24.0, 8.0, 12.0)
    } else {
        (36.0, 12.0, 14.0)
    }
}

/// A small pill button whose label is a key, with a touch of transparency
/// under the pointer and dimmed while pressed.
fn button(
    label: &'static str,
    variant: ButtonVariant,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    button_with(tr(label), variant, || false, on_press)
}

/// A [`button`] whose label is any text, read in a closure, and that is
/// greyed out and ignores presses while `busy` says so (a task it started
/// still runs).
fn button_with(
    label: impl Fn() -> String + 'static,
    variant: ButtonVariant,
    busy: impl Fn() -> bool + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let desktop = is_desktop();
    let (height, pad, font) = button_metrics();
    let slop = ((TOUCH_TARGET - height) / 2.0).max(0.0);
    let (finish, content) = match variant {
        ButtonVariant::Accent => (Finish::Accent, colors::ON_ACCENT),
        ButtonVariant::Secondary => (Finish::Clear, colors::TEXT),
    };
    view()
        .h(px(height))
        .px(px(pad))
        .rounded(px(height / 2.0))
        .border_curve(BorderCurve::Continuous)
        .border_1()
        .flex_row()
        .items_center()
        .justify_center()
        .finish(finish)
        .role(AccessibilityRole::Button)
        .when(!desktop && slop > 0.0, |v| {
            v.hit_slop(EdgeInsets::all(Points(slop)))
        })
        // Pointer over it: a little lighter; pressed: clearly dimmed and a
        // touch smaller, so a click is seen even when what it starts takes
        // a moment; busy: greyed out and inert.
        .hover(|s| s.opacity(0.85))
        .active(|s| s.opacity(0.6).scale(0.96))
        .disabled(busy)
        .disabled_style(|s| s.opacity(0.5))
        .on_press(on_press)
        .child(text(label).text_size(px(font)).text_color(content))
}

// --- The pages ------------------------------------------------------------

/// Home's native navigation stack: the Home page at the bottom, and, while a
/// subsection is open, its page pushed on top. NSH's `NavStack`/`NavPage`
/// run the platform's own push and pop transitions — a slide on every
/// platform — and a swipe or the system back button pops the page and
/// reports [`NavPage::on_dismiss`], which clears the signal; Back's button
/// clears it too, and the page leaves the stack as it is popped.
fn home_stack(
    count: Signal<u32>,
    section: Signal<Option<usize>>,
    desktop: bool,
) -> impl IntoElement {
    nav_stack().flex_1().min_h(px(0.0)).child(
        nav_page()
            .key("home")
            .header_visible(false)
            .content_background(false)
            .child(home_page(count, section, desktop)),
    )
    .child(when(
        move || section.get().is_some(),
        move || {
            let index = section.get_untracked().unwrap_or(0);
            let index = index.min(SECTIONS.len() - 1);
            nav_page()
                .key("home-section")
                .header_visible(false)
                .content_background(false)
                .animation(ScreenAnimation::Slide)
                .on_dismiss(move || section.set(None))
                .child(section_page(index, section, desktop))
        },
    ))
}

/// Home: a counter you tap, the subsections one can open over the page, and
/// two facts about how this screen is running.
fn home_page(
    count: Signal<u32>,
    section: Signal<Option<usize>>,
    desktop: bool,
) -> impl IntoElement {
    let opacity = title_opacity();
    let last = stored((0.0_f32, 1.0_f32));
    let on_scroll = {
        let opacity = opacity.clone();
        move |e: &ScrollEvent| title_on_scroll(&opacity, last, e.offset.y.0)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .bg(colors::BACKGROUND)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(1)
                .child(title_block("nav.home", "home.subtitle", desktop, opacity)),
        )
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .on_scroll(on_scroll)
                .child(
                page_column(desktop)
                    .pt(px(104.0))
                    .pb_4()
                    .gap_4()
                    .when(desktop, |v| v.pb_8())
                    .when(!desktop, |v| v.pb_safe_area_plus(px(PHONE_BAR_CLEARANCE)))
                    .child(card(
                        "home.counter_title",
                        "home.counter_subtitle",
                        inset()
                            .p(px(14.0))
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .child(
                                view()
                                    .flex_col()
                                    .gap(px(2.0))
                                    .child(
                                        text(tr("home.taps"))
                                            .text_size(px(14.0))
                                            .text_color(colors::MUTED),
                                    )
                                    .child(
                                        text(move || format!("{}", count.get()))
                                            .text_size(px(34.0))
                                            .font_weight(FontWeight::BOLD)
                                            .tabular_nums()
                                            .text_color(colors::TEXT),
                                    ),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .gap_2()
                                    .child(button(
                                        "home.reset",
                                        ButtonVariant::Secondary,
                                        move || count.set(0),
                                    ))
                                    .child(button("home.tap", ButtonVariant::Accent, move || {
                                        count.update(|value| *value += 1)
                                    })),
                            ),
                    ))
                    .child(card(
                        "home.sections_title",
                        "home.sections_subtitle",
                        rows().children(SECTIONS.iter().enumerate().map(
                            |(index, item)| {
                                subsection_row(index == 0, item, move || {
                                    section.set(Some(index))
                                })
                            },
                        )),
                    ))
                    .child(card(
                        "home.screen_title",
                        "home.screen_subtitle",
                        rows()
                            .child(info_row(true, "home.running_on", platform_name()))
                            .child(info_row(
                                false,
                                "home.layout",
                                tr(if desktop {
                                    "home.layout_desktop"
                                } else {
                                    "home.layout_phone"
                                }),
                            )),
                    ))
                    .child(card(
                        "home.start_title",
                        "home.start_subtitle",
                        rows().children(
                            GETTING_STARTED
                                .iter()
                                .enumerate()
                                .map(|(index, &key)| step_row(index == 0, index + 1, key)),
                        ),
                    ))
                    .child(card(
                        "home.targets_title",
                        "home.targets_subtitle",
                        rows().children(TARGETS.iter().enumerate().map(
                            |(index, &(platform, format))| {
                                pair_row(index == 0, platform, tr(format))
                            },
                        )),
                    ))
                    .child(card(
                        "home.changes_title",
                        "home.changes_subtitle",
                        rows().children(CHANGES.iter().enumerate().map(
                            |(index, &(version, change))| {
                                pair_row(index == 0, tr(change), version)
                            },
                        )),
                    ))
                    .child(card(
                        "home.data_title",
                        "home.data_subtitle",
                        rows()
                            .child(column_header(true))
                            .children(RECORDS.iter().enumerate().map(
                                |(index, &(name, status, value))| {
                                    record_row(index == 0, name, status, value)
                                },
                            )),
                    )),
            ),
        )
}

/// A Home subsection's row: its icon on a green tint, its title over a
/// quieter summary, and a chevron that says it opens another page.
fn subsection_row(
    first: bool,
    item: &'static Section,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    row(first)
        .role(AccessibilityRole::Button)
        .label(tr(item.title))
        .active(|s| s.opacity(0.6))
        .hover(|s| s.opacity(0.8))
        .on_press(on_press)
        .py(px(6.0))
        .child(
            view()
                .size(px(30.0))
                .rounded(px(15.0))
                .items_center()
                .justify_center()
                .bg(tints::ACCENT)
                .child(text(item.icon).text_size(px(16.0))),
        )
        .child(
            view()
                .flex_col()
                .flex_1()
                .gap(px(1.0))
                .child(
                    text(tr(item.title))
                        .number_of_lines(1)
                        .text_size(px(15.0))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(colors::TEXT),
                )
                .child(
                    text(tr(item.subtitle))
                        .number_of_lines(1)
                        .text_size(px(13.0))
                        .text_color(colors::MUTED),
                ),
        )
        .child(
            text("›")
                .text_size(px(20.0))
                .text_color(colors::FAINT),
        )
}

/// A subsection page: a Back button beside the subsection's title and
/// summary in a title bar that hides while scrolling, then a card holding
/// its note. Back returns to the Home page, keeping the Home page's state.
/// The bar is the same floating, scroll-fading one the Home page has.
fn section_page(
    index: usize,
    open: Signal<Option<usize>>,
    desktop: bool,
) -> impl IntoElement {
    let item = &SECTIONS[index];
    let opacity = title_opacity();
    let last = stored((0.0_f32, 1.0_f32));
    let on_scroll = {
        let opacity = opacity.clone();
        move |e: &ScrollEvent| title_on_scroll(&opacity, last, e.offset.y.0)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .bg(colors::BACKGROUND)
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(1)
                .child(title_bar(
                    item.title,
                    item.subtitle,
                    desktop,
                    opacity,
                    Some(
                        button("home.back", ButtonVariant::Secondary, move || {
                            open.set(None)
                        })
                        .into_element(),
                    ),
                )),
        )
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .on_scroll(on_scroll)
                .test_id("section-scroll")
                .child(
                page_column(desktop)
                    .pt(px(104.0))
                    .gap_4()
                    .when(desktop, |v| v.pb_8())
                    .when(!desktop, |v| {
                        v.pb_safe_area_plus(px(PHONE_BAR_CLEARANCE))
                    })
                    .child(card(
                        "home.section_detail_title",
                        "home.section_detail_subtitle",
                        inset().p(px(14.0)).child(
                            text(tr(item.body))
                                .text_size(px(15.0))
                                .text_color(colors::TEXT),
                        ),
                    ))
                    .child(card(
                        "home.section_list_title",
                        "home.section_list_subtitle",
                        rows()
                            .child(column_header(true))
                            .children((0..SECTION_ENTRIES).map(|index| {
                                let (name, status, value) =
                                    RECORDS[index % RECORDS.len()];
                                let name =
                                    format!("{} · {}", name, index + 1);
                                section_row(index == 0, name, status, value)
                            })),
                    )),
            ),
        )
}

/// One row of a Home subsection's test list: its name, its status (a key)
/// and its value.
fn section_row(
    first: bool,
    name: String,
    status: &'static str,
    value: &'static str,
) -> impl IntoElement {
    row(first)
        .child(
            text(name)
                .flex_1()
                .text_size(px(15.0))
                .tabular_nums()
                .text_color(colors::TEXT),
        )
        .child(
            text(tr(status))
                .w(px(STATUS_COLUMN))
                .text_size(px(14.0))
                .text_color(colors::MUTED),
        )
        .child(
            text(value.to_owned())
                .w(px(VALUE_COLUMN))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(colors::TEXT)
                .text_end(),
        )
}

/// Home's "getting started" steps, by key, in order.
const GETTING_STARTED: [&str; 4] = [
    "home.step_install",
    "home.step_run",
    "home.step_test",
    "home.step_package",
];

/// What `nsh package` writes for each target: the platform's name (the same
/// in every language) and the key of what it gets.
const TARGETS: [(&str, &str); 6] = [
    ("Android", "home.format_android"),
    ("iOS", "home.format_ios"),
    ("macOS", "home.format_macos"),
    ("Windows", "home.format_windows"),
    ("Linux", "home.format_linux"),
    ("Web", "home.format_web"),
];

/// The latest releases, newest first: the version, and the key of what
/// changed.
const CHANGES: [(&str, &str); 23] = [
    ("1.0.25", "home.change_1025"),
    ("1.0.24", "home.change_1024"),
    ("1.0.23", "home.change_1023"),
    ("1.0.22", "home.change_1022"),
    ("1.0.21", "home.change_1021"),
    ("1.0.20", "home.change_1020"),
    ("1.0.19", "home.change_1019"),
    ("1.0.18", "home.change_1018"),
    ("1.0.17", "home.change_1017"),
    ("1.0.16", "home.change_1016"),
    ("1.0.15", "home.change_1015"),
    ("1.0.14", "home.change_1014"),
    ("1.0.13", "home.change_1013"),
    ("1.0.12", "home.change_1012"),
    ("1.0.11", "home.change_1011"),
    ("1.0.10", "home.change_1010"),
    ("1.0.9", "home.change_109"),
    ("1.0.8", "home.change_108"),
    ("1.0.7", "home.change_107"),
    ("1.0.6", "home.change_106"),
    ("1.0.5", "home.change_105"),
    ("1.0.4", "home.change_104"),
    ("1.0.3", "home.change_103"),
];

/// A numbered step: its number on a green tint, then its text (a key).
fn step_row(first: bool, number: usize, key: &'static str) -> impl IntoElement {
    row(first)
        .child(
            view()
                .size(px(24.0))
                .rounded(px(12.0))
                .items_center()
                .justify_center()
                .bg(tints::ACCENT)
                .child(
                    text(move || number.to_string())
                        .text_size(px(13.0))
                        .font_weight(FontWeight::SEMIBOLD)
                        .tabular_nums()
                        .text_color(colors::ACCENT),
                ),
        )
        .child(
            text(tr(key))
                .flex_1()
                .text_size(px(15.0))
                .text_color(colors::TEXT),
        )
}

/// A row with a label on the left and a quieter value on the right, both
/// any text (not keys).
fn pair_row(
    first: bool,
    label: impl IntoReactive<SharedString>,
    value: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    row(first)
        .justify_between()
        .gap_4()
        .child(
            text(label)
                .flex_1()
                .text_size(px(15.0))
                .text_color(colors::TEXT),
        )
        .child(
            text(value)
                .text_size(px(15.0))
                .tabular_nums()
                .text_color(colors::MUTED),
        )
}

/// Discover: a selectable list; the chosen row is highlighted.
fn discover_page(selected: Signal<usize>, desktop: bool) -> impl IntoElement {
    let opacity = title_opacity();
    let last = stored((0.0_f32, 1.0_f32));
    let on_scroll = {
        let opacity = opacity.clone();
        move |e: &ScrollEvent| title_on_scroll(&opacity, last, e.offset.y.0)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(1)
                .child(title_block("nav.discover", "discover.subtitle", desktop, opacity)),
        )
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .on_scroll(on_scroll)
                .child(
                    page_column(desktop)
                        .pt(px(104.0))
                        .pb_4()
                        .when(desktop, |v| v.pb_8())
                        .when(!desktop, |v| v.pb_safe_area_plus(px(PHONE_BAR_CLEARANCE)))
                        .child(card(
                            "discover.topics_title",
                            "discover.topics_subtitle",
                            rows().children(DISCOVER.iter().enumerate().map(|(index, &item)| {
                                choice_row(
                                    index == 0,
                                    tr(item),
                                    move || selected.get() == index,
                                    move || selected.set(index),
                                )
                            })),
                        )),
                ),
        )
}

/// The test data on a Home subsection's page: one row per entry, more than a
/// phone screen holds, so the page can be scrolled up and down. Each card
/// repeats the same rows, numbered from one, so every entry stays visible as
/// the list scrolls.
const SECTION_ENTRIES: usize = 50;

/// The test data on Home's data list: a name, the key of its status and a
/// value (already formatted).
const RECORDS: [(&str, &str, &str); 8] = [
    ("A-1024", "home.status_done", "1,280.00"),
    ("A-1025", "home.status_pending", "356.50"),
    ("A-1026", "home.status_unpaid", "89.90"),
    ("A-1027", "home.status_canceled", "0.00"),
    ("A-1028", "home.status_done", "4,520.00"),
    ("A-1029", "home.status_pending", "1,099.00"),
    ("A-1030", "home.status_done", "268.00"),
    ("A-1031", "home.status_refund", "640.00"),
];

/// The widths of the data list's status and value columns, so the rows line
/// up under their headings.
const STATUS_COLUMN: f32 = 72.0;
const VALUE_COLUMN: f32 = 88.0;

/// The headings of Home's data list: name, status and value.
fn column_header(first: bool) -> impl IntoElement {
    row(first)
        .child(
            text(tr("home.data_name"))
                .flex_1()
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors::FAINT),
        )
        .child(
            text(tr("home.data_status"))
                .w(px(STATUS_COLUMN))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors::FAINT),
        )
        .child(
            text(tr("home.data_value"))
                .w(px(VALUE_COLUMN))
                .text_size(px(13.0))
                .font_weight(FontWeight::SEMIBOLD)
                .text_color(colors::FAINT)
                .text_end(),
        )
}

/// One record of Home's data list: its name, its status (a key) and its value.
fn record_row(
    first: bool,
    name: &'static str,
    status: &'static str,
    value: &'static str,
) -> impl IntoElement {
    row(first)
        .child(
            text(name.to_owned())
                .flex_1()
                .text_size(px(15.0))
                .tabular_nums()
                .text_color(colors::TEXT),
        )
        .child(
            text(tr(status))
                .w(px(STATUS_COLUMN))
                .text_size(px(14.0))
                .text_color(colors::MUTED),
        )
        .child(
            text(value.to_owned())
                .w(px(VALUE_COLUMN))
                .text_size(px(15.0))
                .font_weight(FontWeight::SEMIBOLD)
                .tabular_nums()
                .text_color(colors::TEXT)
                .text_end(),
        )
}

/// A row of a list one chooses from: its label, then a green check on a
/// tint while `active`.
fn choice_row(
    first: bool,
    label: impl IntoReactive<SharedString>,
    active: impl Fn() -> bool + Copy + 'static,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    row(first)
        .role(AccessibilityRole::Button)
        .accessibility_state(move || AccessibilityState {
            selected: active(),
            ..AccessibilityState::default()
        })
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(
            text(label)
                .flex_1()
                .text_size(px(15.0))
                .style_when(active, |s| s.font_weight(FontWeight::SEMIBOLD))
                .text_color(colors::TEXT),
        )
        .child(
            view()
                .size(px(24.0))
                .rounded(px(12.0))
                .items_center()
                .justify_center()
                .bg(move || {
                    if active() {
                        tints::ACCENT
                    } else {
                        AdaptiveColor::TRANSPARENT
                    }
                })
                .child(
                    text(move || if active() { "✓" } else { "" })
                        .text_size(px(14.0))
                        .font_weight(FontWeight::BOLD)
                        .text_color(colors::ACCENT),
                ),
        )
}

/// Dialog: the system's alert, action sheet and text prompt, and a dialog
/// drawn in the app's own look; the answer each closed with shows below.
fn dialog_page(
    answer: Signal<SharedString>,
    open: Signal<bool>,
    desktop: bool,
) -> impl IntoElement {
    let opacity = title_opacity();
    let last = stored((0.0_f32, 1.0_f32));
    let on_scroll = {
        let opacity = opacity.clone();
        move |e: &ScrollEvent| title_on_scroll(&opacity, last, e.offset.y.0)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(1)
                .child(title_block("nav.dialog", "dialog.subtitle", desktop, opacity)),
        )
        .child(
            scroll().flex_1().min_h(px(0.0)).on_scroll(on_scroll)
                .child(
                page_column(desktop)
                    .pt(px(104.0))
                    .pb_4()
                    .gap_4()
                    .when(desktop, |v| v.pb_8())
                    .when(!desktop, |v| v.pb_safe_area_plus(px(PHONE_BAR_CLEARANCE)))
                    .child(card(
                        "dialog.system_title",
                        "dialog.system_subtitle",
                        // A system dialog's text is read when it opens, in
                        // the language shown then.
                        inset()
                            .p(px(14.0))
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .child(button(
                                "dialog.alert",
                                ButtonVariant::Secondary,
                                move || {
                                    ask(
                                        answer,
                                        alert_dialog()
                                            .title(t!("dialog.discard_title"))
                                            .description(t!("dialog.discard_message"))
                                            .cancel("cancel", t!("dialog.keep_editing"))
                                            .destructive("discard", t!("dialog.discard")),
                                    )
                                },
                            ))
                            .child(button(
                                "dialog.action_sheet",
                                ButtonVariant::Secondary,
                                move || {
                                    ask(
                                        answer,
                                        alert_dialog()
                                            .title(t!("dialog.share"))
                                            .action_sheet()
                                            .action("copy", t!("dialog.copy_link"))
                                            .action("mail", t!("dialog.mail"))
                                            .cancel("cancel", t!("dialog.cancel")),
                                    )
                                },
                            ))
                            .child(button(
                                "dialog.rename",
                                ButtonVariant::Secondary,
                                move || {
                                    ask(
                                        answer,
                                        alert_dialog()
                                            .title(t!("dialog.rename"))
                                            .input(
                                                AlertDialogInput::new()
                                                    .default_value(t!("dialog.rename_default"))
                                                    .placeholder(t!("dialog.rename_placeholder"))
                                                    .select_text_on_focus(true)
                                                    .required(true),
                                            )
                                            .cancel("cancel", t!("dialog.cancel"))
                                            .action("rename", t!("dialog.rename")),
                                    )
                                },
                            )),
                    ))
                    .child(card(
                        "dialog.custom_title",
                        "dialog.custom_subtitle",
                        inset().p(px(14.0)).flex_row().child(button(
                            "dialog.open",
                            ButtonVariant::Accent,
                            move || open.set(true),
                        )),
                    ))
                    .child(card(
                        "dialog.answer_title",
                        "dialog.answer_subtitle",
                        rows().child(
                            row(true)
                                .justify_between()
                                .gap_4()
                                .child(
                                    text(tr("dialog.last_answer"))
                                        .text_size(px(15.0))
                                        .text_color(colors::TEXT),
                                )
                                .child(
                                    // The id of what was chosen, as the app
                                    // gets it: it is not translated.
                                    text(move || {
                                        let said = answer.get();
                                        if said.is_empty() {
                                            t!("dialog.none_yet")
                                        } else {
                                            said.to_string()
                                        }
                                    })
                                    .text_size(px(15.0))
                                    .text_color(colors::MUTED),
                                ),
                        ),
                    ))
                    .child(custom_dialog(open, answer)),
            ),
        )
}

/// Shows a system dialog and, once it closes, writes to `answer` the id of
/// the action chosen ("dismissed" without one), then the text of its field.
fn ask(answer: Signal<SharedString>, options: AlertDialogOptions) {
    let reply = options.show();
    spawn(async move {
        let said = match reply.await {
            Ok(result) => match (result.action, result.value) {
                (Some(action), Some(value)) => format!("{action}: {value}"),
                (Some(action), None) => action.to_string(),
                (None, _) => "dismissed".to_owned(),
            },
            Err(error) => format!("error: {error}"),
        };
        answer.set(said.into());
    });
}

/// A dialog drawn by the app (a gallery card on the `scrim`): a title, a
/// message and two small buttons. A press on the scrim, Escape or the back
/// button cancels it.
fn custom_dialog(open: Signal<bool>, answer: Signal<SharedString>) -> impl IntoElement {
    let close = move |said: &'static str| {
        move || {
            answer.set(said.into());
            open.set(false);
        }
    };
    when(open, move || {
        dialog()
            .animation(ModalAnimation::Fade)
            .on_cancel(close("cancel"))
            .child(
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .p_6()
                    .child(
                        // The scrim, apart from the card so a press on the
                        // card does not reach it.
                        view()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .bg(colors::SCRIM)
                            .on_press(close("cancel")),
                    )
                    .child(
                        view()
                            .w_full()
                            .max_w(px(360.0))
                            .gap_3()
                            .p(px(20.0))
                            .bg(colors::SURFACE)
                            .rounded(px(radius::CARD))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(colors::BORDER)
                            .finish(Finish::Card)
                            .child(
                                text(tr("dialog.publish_title"))
                                    .text_size(px(17.0))
                                    .font_weight(FontWeight::SEMIBOLD)
                                    .text_color(colors::TEXT),
                            )
                            .child(
                                text(tr("dialog.publish_message"))
                                    .text_size(px(14.0))
                                    .line_height(px(20.0))
                                    .text_color(colors::MUTED),
                            )
                            .child(
                                view()
                                    .flex_row()
                                    .justify_end()
                                    .gap_2()
                                    .pt_2()
                                    .child(button(
                                        "dialog.not_now",
                                        ButtonVariant::Secondary,
                                        close("not now"),
                                    ))
                                    .child(button(
                                        "dialog.publish",
                                        ButtonVariant::Accent,
                                        close("publish"),
                                    )),
                            ),
                    ),
            )
    })
}

/// Settings: an appearance choice that recolours the whole app, a language
/// choice that retranslates it, two switches, and a few about rows.
fn settings_page(
    appearance: Signal<Appearance>,
    language: Signal<Option<&'static str>>,
    notifications: Signal<bool>,
    haptics: Signal<bool>,
    updates: Updates,
    desktop: bool,
) -> impl IntoElement {
    let opacity = title_opacity();
    let last = stored((0.0_f32, 1.0_f32));
    let on_scroll = {
        let opacity = opacity.clone();
        move |e: &ScrollEvent| title_on_scroll(&opacity, last, e.offset.y.0)
    };
    view()
        .relative()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(
            view()
                .absolute()
                .top_0()
                .left_0()
                .right_0()
                .z_index(1)
                .child(title_block("nav.settings", "settings.subtitle", desktop, opacity)),
        )
        .child(
            scroll().flex_1().min_h(px(0.0)).on_scroll(on_scroll)
                .child(
                page_column(desktop)
                    .pt(px(104.0))
                    .pb_4()
                    .gap_4()
                    .when(desktop, |v| v.pb_8())
                    .when(!desktop, |v| v.pb_safe_area_plus(px(PHONE_BAR_CLEARANCE)))
                    .child(card(
                        "settings.appearance_title",
                        "settings.appearance_subtitle",
                        inset().p(px(14.0)).child(segmented(appearance)),
                    ))
                    .child(card(
                        "settings.language_title",
                        "settings.language_subtitle",
                        rows().children(LANGUAGES.iter().enumerate().map(
                            move |(index, &(code, name))| {
                                choice_row(
                                    index == 0,
                                    move || match code {
                                        None => t!("settings.follow_system"),
                                        Some(_) => name.to_owned(),
                                    },
                                    move || language.get() == code,
                                    move || {
                                        language.set(code);
                                        set_locale(code.and_then(Locale::parse));
                                    },
                                )
                            },
                        )),
                    ))
                    .child(card(
                        "settings.feedback_title",
                        "settings.feedback_subtitle",
                        rows()
                            .child(switch_row(true, "settings.notifications", notifications))
                            .child(switch_row(false, "settings.haptics", haptics)),
                    ))
                    .child(card(
                        "settings.about_title",
                        "settings.about_subtitle",
                        rows()
                            .child(info_row(true, "settings.platform", platform_name()))
                            .child(info_row(false, "settings.os", os().name()))
                            .child(info_row(false, "settings.idiom", format!("{:?}", idiom())))
                            .child(info_row(false, "settings.version", app_version()))
                            // The web updates as it is deployed: nothing to check.
                            // Asked of the OS at run time, not `cfg!(wasm32)`:
                            // `nsh run` builds the crate for wasm32 on every
                            // desktop too, which would hide the row there.
                            .when(os() != Os::Web, |v| v.child(update_row(updates))),
                    )),
            ),
        )
}

// --- Controls with motion of their own -----------------------------------

/// The appearance control (the gallery's `Segmented`): equal segments in a
/// sunk well without an edge, the selected one's flat thumb in a hairline
/// springing to it. 30 pt high with a pointer, 36 on a touch screen.
fn segmented(appearance: Signal<Appearance>) -> impl IntoElement {
    // The well's padding and the gap between segments: the thumb sits inside.
    const INSET: f32 = 2.0;
    let desktop = is_desktop();
    let height = if desktop { 30.0 } else { 36.0 };
    let font = if desktop { 12.0 } else { 14.0 };
    let corner = (height - 2.0 * INSET) / 2.0;
    let count = APPEARANCES.len() as f32;
    // Its width as laid out (0 before the first layout).
    let width = signal(0.0_f32);
    let index = computed(move || {
        APPEARANCES
            .iter()
            .position(|&(_, value)| value == appearance.get())
            .unwrap_or(0)
    });
    let segment = computed(move || (width.get() - 2.0 * INSET - (count - 1.0) * INSET) / count);
    // The thumb's offset: the first place jumps, later moves spring.
    let x = animated_value(0.0);
    let placed = stored(false);
    effect(move || {
        let to = index.get() as f32 * (segment.get() + INSET);
        if width.get() <= 0.0 {
            return;
        }
        if placed.replace(true) {
            x.spring(to, motion::MOVE);
        } else {
            x.set(to);
        }
    });
    view()
        .h(px(height))
        .flex_row()
        .p(px(INSET))
        .gap(px(INSET))
        .rounded(px(corner + INSET))
        .border_curve(BorderCurve::Continuous)
        .bg(colors::WELL)
        .role(AccessibilityRole::Tablist)
        .on_layout(move |frame: &Bounds<Points>| width.set(frame.size.width.0))
        .child(
            view()
                .absolute()
                .top(px(INSET))
                .left(px(INSET))
                .bottom(px(INSET))
                .w(move || px(segment.get().max(0.0)))
                .rounded(px(corner))
                .border_curve(BorderCurve::Continuous)
                .border_1()
                .finish(Finish::Thumb)
                .pointer_events(PointerEvents::None)
                .bind_translate_x(&x),
        )
        .children(APPEARANCES.iter().map(move |&(label, value)| {
            let active = move || appearance.get() == value;
            view()
                .flex_1()
                .px(px(7.0))
                .flex_row()
                .items_center()
                .justify_center()
                .role(AccessibilityRole::Tab)
                .accessibility_state(move || AccessibilityState {
                    selected: active(),
                    ..AccessibilityState::default()
                })
                .on_press(move || {
                    appearance.set(value);
                    set_color_scheme(value);
                })
                .child(
                    text(tr(label))
                        .number_of_lines(1)
                        .text_size(px(font))
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(move || {
                            if active() {
                                colors::TEXT
                            } else {
                                colors::MUTED
                            }
                        }),
                )
        }))
}

/// A settings row that flips a switch; the whole row is the switch, named by
/// its label (a key).
fn switch_row(first: bool, label: &'static str, on: Signal<bool>) -> impl IntoElement {
    row(first)
        .role(AccessibilityRole::Switch)
        .label(tr(label))
        .accessibility_state(move || AccessibilityState {
            checked: Some(if on.get() {
                nsh_core::Checked::True
            } else {
                nsh_core::Checked::False
            }),
            ..AccessibilityState::default()
        })
        .active(|s| s.opacity(0.7))
        .on_press(move || on.update(|value| *value = !*value))
        .child(
            text(tr(label))
                .flex_1()
                .text_size(px(15.0))
                .text_color(colors::TEXT),
        )
        .child(toggle(on))
}

/// Where the knob is for `on`: 0 off, 1 on.
fn knob(on: bool) -> f32 {
    if on { 1.0 } else { 0.0 }
}

/// A switch's track and knob, in points (the gallery's `switch-geometry.ts`).
#[derive(Clone, Copy)]
struct SwitchGeometry {
    /// The track's width.
    width: f32,
    /// The track's height.
    height: f32,
    /// Between the track's edge and the knob, on every side.
    inset: f32,
    /// The knob's diameter.
    knob: f32,
}

impl SwitchGeometry {
    /// With a pointer: 28 × 16.
    const POINTER: Self = Self {
        width: 28.0,
        height: 16.0,
        inset: 2.0,
        knob: 12.0,
    };
    /// On a touch screen: 42 × 24.
    const TOUCH: Self = Self {
        width: 42.0,
        height: 24.0,
        inset: 2.0,
        knob: 20.0,
    };

    /// How far the knob travels, so it is as far from the end on as from
    /// the start off.
    const fn travel(self) -> f32 {
        self.width - 2.0 * self.inset - self.knob
    }
}

/// The switch itself (the gallery's `switchLook`): a flat grey track, no
/// border, that turns the brand's green, and a plain white knob that springs
/// across; both follow the appearance natively. 28 × 16 with a pointer,
/// 42 × 24 on a touch screen.
fn toggle(on: Signal<bool>) -> impl IntoElement {
    let g = if is_desktop() {
        SwitchGeometry::POINTER
    } else {
        SwitchGeometry::TOUCH
    };
    let at = animated_value(knob(on.get_untracked()));
    // A new value springs the knob there.
    let shown = stored(on.get_untracked());
    effect(move || {
        let value = on.get();
        if shown.replace(value) != value {
            at.spring(knob(value), motion::MOVE);
        }
    });
    view()
        .w(px(g.width))
        .h(px(g.height))
        .rounded(px(g.height / 2.0))
        .p(px(g.inset))
        .bind_background(&at.interpolate_colors(&[0.0, 1.0], &[colors::TRACK, colors::TRACK_ON]))
        .child(
            view()
                .size(px(g.knob))
                .rounded(px(g.knob / 2.0))
                .bg(colors::KNOB)
                .finish_shadow(Finish::Knob)
                .bind_translate_x(&at.interpolate(&[0.0, 1.0], &[0.0, g.travel()])),
        )
}

/// The version this build was packaged as (`nsh.json` `"version"`, or the
/// tag CI packaged it for); a development run has none.
fn app_version() -> String {
    app_info()
        .and_then(|info| info.version)
        .unwrap_or_else(|| t!("settings.version_dev"))
}

/// "Check for Updates": the app's own check, whose every outcome shows
/// inline underneath instead of a pop-up.
fn update_row(updates: Updates) -> impl IntoElement {
    view()
        .flex_col()
        .gap_2()
        .py_3()
        .child(
            view()
                .flex_row()
                .items_center()
                .justify_between()
                .gap_4()
                .child(
                    text(tr("settings.updates"))
                        .text_size(px(15.0))
                        .text_color(colors::TEXT),
                )
                .child(dynamic(move || update_row_action(updates))),
        )
        .child(dynamic(move || update_row_status(updates)))
}

/// The button at the right of the update row: "Check for Updates" when idle,
/// the update's main action when one is offered, or a cancel while busy.
fn update_row_action(updates: Updates) -> AnyElement {
    match updates.stage.get() {
        UpdateStage::Available => button_with(
            move || t!("update.install"),
            ButtonVariant::Accent,
            || false,
            move || install_update(updates),
        )
        .into_element(),
        UpdateStage::Checking | UpdateStage::Downloading(..) => button_with(
            tr("update.cancel"),
            ButtonVariant::Secondary,
            || false,
            move || updates.close(),
        )
        .into_element(),
        // Installing cannot be cancelled (Updates::closable() is false):
        // keep the row's button slot without an actionable button.
        UpdateStage::Installing => view()
            .h(px(button_metrics().0))
            .into_element(),
        _ => button_with(
            tr("settings.check_updates"),
            ButtonVariant::Secondary,
            || false,
            move || check_for_updates(updates),
        )
        .into_element(),
    }
}

/// The inline status under the update row: what the check found, the
/// download's progress, or why it failed.
fn update_row_status(updates: Updates) -> AnyElement {
    let line = |said: String, muted: bool| -> AnyElement {
        text(said)
            .text_size(px(14.0))
            .tabular_nums()
            .text_color(if muted { colors::MUTED } else { colors::TEXT })
            .into_element()
    };
    match updates.stage.get() {
        UpdateStage::Idle => view().into_element(),
        UpdateStage::Checking => view()
            .flex_col()
            .gap_2()
            .child(line(t!("update.checking"), true))
            .child(update_progress_bar(None))
            .into_element(),
        UpdateStage::UpToDate(_) => line(t!("update.inline_up_to_date"), true),
        UpdateStage::Development(latest) => line(
            match latest {
                Some(version) => t!("update.development_latest", version = version),
                None => t!("update.development_message"),
            },
            true,
        ),
        UpdateStage::CheckFailed(_) => line(t!("update.inline_check_failed"), false),
        UpdateStage::InstallFailed(_) => line(t!("update.inline_install_failed"), false),
        UpdateStage::Available => {
            let version = updates
                .prompt
                .get()
                .map(|offer| offer.version())
                .unwrap_or_default();
            line(t!("update.inline_available", version = version), false)
        }
        UpdateStage::Downloading(received, total) => view()
            .flex_col()
            .gap_2()
            .child(update_progress_bar(percent(received, total)))
            .child(line(
                match percent(received, total) {
                    Some(percent) => {
                        t!("update.inline_downloading", percent = format!("{percent:.0}"))
                    }
                    None => t!("update.downloading"),
                },
                true,
            ))
            .into_element(),
        UpdateStage::BrowserDownload(version) => {
            line(t!("update.browser_downloading_title", version = version), true)
        }
        UpdateStage::Installing => line(t!("update.installing"), true),
    }
}

/// A slim progress bar for the inline download progress.
fn update_progress_bar(value: Option<f32>) -> AnyElement {
    progress()
        .value(value.unwrap_or(0.0))
        .indeterminate(value.is_none())
        .track_style(|s| s.h(px(4.0)).rounded_full().overflow_hidden().bg(colors::TRACK))
        .indicator_style(move |s| match value {
            Some(_) => s.h_full().rounded_full().bg(colors::ACCENT_FILL),
            None => s.h_full().rounded_full().w(px(0.0)),
        })
        .into_element()
}

// --- App updates -----------------------------------------------------------

/// The file in the app's data directory that keeps the version the user
/// skipped on the phones ([`check_quietly`]); NSH keeps its own elsewhere.
const SKIPPED_FILE: &str = "skipped-update";

/// Whether the app checks for updates and asks about them itself: on the
/// phones (Android, iOS), where NSH's prompt would ask in the system's
/// alert, not in the app's dialog (its presenter runs on the desktops
/// only). The desktops, and the web (which never updates), leave it to NSH.
fn asks_itself() -> bool {
    !is_desktop() && os() != Os::Web
}

/// An update the check found, and how to get it.
#[derive(Clone)]
enum Offer {
    /// NSH's prompt (the desktops): it downloads and installs the update.
    Nsh(UpdatePrompt),
    /// A release the app read itself (the phones): on Android it downloads
    /// the APK in-app with live progress and hands it to the system installer;
    /// elsewhere its package or releases page opens in the browser.
    Release {
        version: String,
        current: String,
        url: Option<String>,
        sha256: Option<String>,
        size: Option<u64>,
    },
}

impl Offer {
    fn version(&self) -> String {
        match self {
            Offer::Nsh(prompt) => prompt.version.clone(),
            Offer::Release { version, .. } => version.clone(),
        }
    }

    fn current(&self) -> String {
        match self {
            Offer::Nsh(prompt) => prompt.current_version.clone(),
            Offer::Release { current, .. } => current.clone(),
        }
    }

    fn name(&self) -> String {
        match self {
            Offer::Nsh(prompt) => prompt.app_name.clone(),
            Offer::Release { .. } => app_name(),
        }
    }

    /// What changed, when the update says.
    fn notes(&self) -> Option<String> {
        match self {
            Offer::Nsh(prompt) => prompt
                .notes
                .as_deref()
                .map(str::trim)
                .filter(|notes| !notes.is_empty())
                .map(str::to_owned),
            Offer::Release { .. } => None,
        }
    }

    /// Whether the app installs it itself (else its package or page opens).
    fn can_install(&self) -> bool {
        match self {
            Offer::Nsh(prompt) => prompt.can_install,
            Offer::Release {
                url, sha256, ..
            } => os() == Os::Android && url.is_some() && sha256.is_some(),
        }
    }

    /// Skip This Version: the next quiet check does not offer it.
    fn skip(&self) {
        match self {
            Offer::Nsh(prompt) => prompt.skip(),
            Offer::Release { version, .. } => {
                if let Some(dir) = data_dir() {
                    let _ = std::fs::create_dir_all(&dir);
                    let _ = std::fs::write(dir.join(SKIPPED_FILE), version);
                }
            }
        }
    }
}

/// The version the user skipped on the phones ([`Offer::skip`]).
fn skipped_version() -> Option<String> {
    let dir = data_dir()?;
    let version = std::fs::read_to_string(dir.join(SKIPPED_FILE)).ok()?;
    Some(version.trim().to_owned())
}

/// Where an update check is: what [`update_dialog`] shows.
#[derive(Debug, Clone, PartialEq)]
enum UpdateStage {
    /// Nothing to show.
    Idle,
    /// The user asked; the check runs.
    Checking,
    /// The running version (given) is the newest.
    UpToDate(String),
    /// A development run (`nsh run`, `cargo run`), which never updates: the
    /// newest release's version, when the check got it.
    Development(Option<String>),
    /// The check failed: why.
    CheckFailed(String),
    /// A newer version, to ask about ([`Updates::prompt`]).
    Available,
    /// Downloading it: the bytes received and the total, when known.
    Downloading(u64, Option<u64>),
    /// The browser downloads its package (the phones): the version given.
    /// The app cannot follow that download; the dialog says where to.
    BrowserDownload(String),
    /// Installing it; the app restarts into it.
    Installing,
    /// Downloading or installing failed: why.
    InstallFailed(String),
}

/// The app's update state, shared by Settings and the dialog.
#[derive(Clone, Copy)]
struct Updates {
    stage: Signal<UpdateStage>,
    /// The update the check found, and what can be done with it.
    prompt: Stored<Option<Offer>>,
    /// The check and download in flight, cancelled when the dialog closes.
    check: Stored<Option<update_net::CheckJob>>,
    download: Stored<Option<update_net::DownloadJob>>,
    /// Increased on every close, so a cancelled task cannot write back.
    generation: Stored<u64>,
}

impl Updates {
    /// The state, with NSH's update prompt shown in the app's own dialog:
    /// NSH calls this presenter on the desktops, in place of its separate
    /// window. The phones never reach it ([`asks_itself`]).
    fn install() -> Updates {
        let updates = Updates {
            stage: signal(UpdateStage::Idle),
            prompt: stored(None),
            check: stored(None),
            download: stored(None),
            generation: stored(0),
        };
        // Installed from an effect, not the component body: the presenter
        // lives in a signal of the engine, and a body must not write one.
        // It runs once (it reads nothing), after `nsh-base`'s own, which it
        // replaces.
        effect(move || {
            untracked(|| {
                set_update_presenter(move |prompt: &UpdatePrompt| {
                    updates.offer(Offer::Nsh(prompt.clone()));
                    true
                })
            })
        });
        updates
    }

    /// Shows `offer` in the dialog.
    fn offer(&self, offer: Offer) {
        self.prompt.replace(Some(offer));
        self.stage.set(UpdateStage::Available);
    }

    /// Whether a check, a download or an install runs.
    fn busy(&self) -> bool {
        matches!(
            self.stage.get(),
            UpdateStage::Checking | UpdateStage::Downloading(..) | UpdateStage::Installing
        )
    }

    /// Whether the dialog may close now: closing it cancels a running check
    /// or download, so the dialog is never stuck on a stalled connection.
    fn closable(&self) -> bool {
        self.stage.get() != UpdateStage::Installing
    }

    /// Closes the dialog and cancels whatever was in flight.
    fn close(&self) {
        self.generation.with(|g| *g += 1);
        if let Some(check) = self.check.with(|slot| slot.take()) {
            check.cancel();
        }
        if let Some(download) = self.download.with(|slot| slot.take()) {
            download.cancel();
        }
        self.stage.set(UpdateStage::Idle);
    }

    /// Shows the outcome of a check (`stage`), unless the user closed the
    /// dialog while it ran.
    fn settle(&self, generation: u64, stage: UpdateStage) {
        if generation == self.generation.get() && self.stage.get() == UpdateStage::Checking {
            self.stage.set(stage);
        }
    }
}

/// The check the user asked for: reads the newest release with bounded
/// timeouts, then says the app is up to date, why the check failed, or
/// offers the update in [`update_dialog`]: the release itself on the phones,
/// NSH's prompt on the desktops.
fn check_for_updates(updates: Updates) {
    if updates.busy() {
        return;
    }
    updates.stage.set(UpdateStage::Checking);
    let generation = updates.generation.get();
    let job = Owner::detached().run(update_net::CheckJob::start);
    updates.check.replace(Some(job.clone()));
    // Detached: the task outlives the button that started it. Closing the
    // dialog cancels it through `updates.check`.
    Owner::detached().run(|| {
        spawn(async move {
            let info = app_info();
            let latest = job.clone().finish().await;
            updates.check.with(|slot| {
                if slot.as_ref().is_some_and(|current| current.same(&job)) {
                    slot.take();
                }
            });
            let development = info.as_ref().is_none_or(|info| info.development);
            let current = info.and_then(|info| info.version).unwrap_or_default();
            let latest = match latest {
                _ if development => {
                    updates.settle(
                        generation,
                        UpdateStage::Development(latest.ok().map(|r| r.version)),
                    );
                    return;
                }
                Ok(latest) => latest,
                Err(error) => {
                    let detail = match error {
                        update_net::Failure::Timeout => t!("update.check_timeout_message"),
                        update_net::Failure::Message(message) => message,
                    };
                    updates.settle(generation, UpdateStage::CheckFailed(detail));
                    return;
                }
            };
            if generation != updates.generation.get() {
                return;
            }
            if !is_newer(&latest.version, &current) {
                updates.settle(generation, UpdateStage::UpToDate(current));
                return;
            }
            if asks_itself() {
                updates.offer(offer_release(latest, current));
                return;
            }
            prompt_for_update(UpdatePromptOptions::default().locale(locale().to_string())).await;
            // The presenter showed the update (`Available`); else NSH found
            // nothing to offer.
            if updates.stage.get() == UpdateStage::Checking {
                updates.close();
            }
        })
    });
}

/// The check at startup on the phones ([`asks_itself`]): offers a newer
/// release the user did not skip; says nothing otherwise (up to date, a
/// failed check, a development run), as NSH's quiet check does.
async fn check_quietly(updates: Updates) {
    let Some(info) = app_info() else {
        return;
    };
    if info.development {
        return;
    }
    let current = info.version.unwrap_or_default();
    let Some(latest) = blocking(update_net::fetch_latest)
        .await
        .ok()
        .and_then(|r| r.ok())
    else {
        return;
    };
    if !is_newer(&latest.version, &current)
        || skipped_version().as_deref() == Some(latest.version.as_str())
    {
        return;
    }
    if updates.stage.get() == UpdateStage::Idle {
        updates.offer(offer_release(latest, current));
    }
}

/// Whether `latest` is a later version than `current` (`1.0.10` after
/// `1.0.9`; a pre-release or build suffix is ignored).
fn is_newer(latest: &str, current: &str) -> bool {
    fn parts(version: &str) -> Vec<u64> {
        let core = version.trim().trim_start_matches('v');
        let core = core.split(['-', '+']).next().unwrap_or_default();
        core.split('.').map(|p| p.parse().unwrap_or(0)).collect()
    }
    let (latest, current) = (parts(latest), parts(current));
    for i in 0..latest.len().max(current.len()) {
        let (a, b) = (
            latest.get(i).copied().unwrap_or(0),
            current.get(i).copied().unwrap_or(0),
        );
        if a != b {
            return a > b;
        }
    }
    false
}

/// A release from `latest.json` as the dialog offers it to a run of
/// version `current`.
fn offer_release(latest: update_net::Release, current: String) -> Offer {
    Offer::Release {
        version: latest.version,
        current,
        url: latest.url,
        sha256: latest.sha256,
        size: latest.size,
    }
}

/// Install Update: on Android, downloads the APK in-app with live progress
/// and hands the verified file to the system installer; on the desktops NSH
/// downloads and installs it; where neither is possible, opens the package
/// or the release page in the browser.
fn install_update(updates: Updates) {
    let Some(offer) = updates.prompt.get() else {
        updates.close();
        return;
    };
    let self_install = offer.can_install();
    let prompt = match offer {
        Offer::Release {
            url, sha256, size, ..
        } if self_install => {
            let (Some(url), Some(sha256)) = (url, sha256) else {
                updates
                    .stage
                    .set(UpdateStage::InstallFailed(t!("update.open_failed")));
                return;
            };
            // Inside `<cacheDir>/nsh/<app id>`: served by the runtime's
            // FilesProvider, and the file name follows the staged-APK rule.
            let Some(dir) = nsh_core::cache_dir() else {
                updates
                    .stage
                    .set(UpdateStage::InstallFailed(t!("update.open_failed")));
                return;
            };
            let dir = dir.join("nsh-updater-apks");
            let generation = updates.generation.get();
            updates.stage.set(UpdateStage::Downloading(0, size));
            let job = update_net::DownloadJob::start(url, sha256, size, dir);
            updates.download.replace(Some(job.clone()));
            // Detached: closing the dialog cancels the job through
            // `updates.download`, and `generation` stops stale writes.
            Owner::detached().run(|| {
                spawn(async move {
                    loop {
                        timer(Duration::from_millis(100)).await;
                        if generation != updates.generation.get() {
                            break;
                        }
                        if let Some((received, total)) = job.take_progress() {
                            updates.stage.set(UpdateStage::Downloading(received, total));
                        }
                        if job.is_finished() {
                            break;
                        }
                    }
                    let downloaded = if generation == updates.generation.get() {
                        job.clone().finish().await
                    } else {
                        Err(update_net::Failure::Message("download cancelled".to_owned()))
                    };
                    updates.download.with(|slot| {
                        if slot.as_ref().is_some_and(|current| current.same(&job)) {
                            slot.take();
                        }
                    });
                    if generation != updates.generation.get() {
                        return;
                    }
                    match downloaded {
                        Ok(apk) => {
                            updates.stage.set(UpdateStage::Installing);
                            #[cfg(target_os = "android")]
                            let installed = {
                                // `launch_apk_installer` builds the intent and
                                // starts the installer on this thread; the
                                // returned future answers when the installer
                                // finishes (or refuses to start). A user who
                                // backs out of the installer's screen lands
                                // back on the offer, not on "Update failed".
                                match blocking(move || update_net::launch_apk_installer(&apk))
                                    .await
                                    .map_err(|e| e.to_string())
                                    .and_then(|r| r)
                                {
                                    Ok(launch) => launch.await,
                                    Err(error) => update_net::InstallOutcome::Failed(error),
                                }
                            };
                            #[cfg(not(target_os = "android"))]
                            let installed = {
                                let _ = &apk;
                                update_net::InstallOutcome::Installed
                            };
                            if generation != updates.generation.get() {
                                return;
                            }
                            match installed {
                                update_net::InstallOutcome::Installed => updates.close(),
                                update_net::InstallOutcome::Cancelled => {
                                    updates.stage.set(UpdateStage::Available)
                                }
                                update_net::InstallOutcome::Failed(error) => {
                                    updates.stage.set(UpdateStage::InstallFailed(error))
                                }
                            }
                        }
                        Err(update_net::Failure::Timeout) => updates
                            .stage
                            .set(UpdateStage::InstallFailed(t!("update.download_timeout_message"))),
                        Err(error) => {
                            updates.stage.set(UpdateStage::InstallFailed(error.describe()))
                        }
                    }
                })
            });
            return;
        }
        Offer::Release { url, version, .. } => {
            // The browser takes the download over; the dialog says so, and
            // where to follow it.
            updates.stage.set(UpdateStage::BrowserDownload(version));
            spawn(async move {
                let url = url.unwrap_or_else(|| update_net::RELEASES_PAGE.to_owned());
                if !open_url(url).await {
                    updates
                        .stage
                        .set(UpdateStage::InstallFailed(t!("update.open_failed")));
                }
            });
            return;
        }
        Offer::Nsh(prompt) => prompt,
    };
    if !prompt.can_install {
        updates.close();
        spawn(async move {
            prompt.open_url().await;
        });
        return;
    }
    let stage = updates.stage;
    stage.set(UpdateStage::Downloading(0, None));
    spawn(async move {
        let downloaded = prompt
            .download(move |received, total| stage.set(UpdateStage::Downloading(received, total)))
            .await;
        if let Err(error) = downloaded {
            stage.set(UpdateStage::InstallFailed(error));
            return;
        }
        stage.set(UpdateStage::Installing);
        if let Err(error) = prompt.install_and_restart().await {
            stage.set(UpdateStage::InstallFailed(error));
        }
    });
}

/// `bytes` in megabytes, as the download's progress says it.
fn megabytes(bytes: u64) -> String {
    format!("{:.1} MB", bytes as f64 / 1_000_000.0)
}

/// How much of a download arrived, in percent, when its size is known.
fn percent(received: u64, total: Option<u64>) -> Option<f32> {
    total
        .filter(|total| *total > 0)
        .map(|total| (received as f32 / total as f32 * 100.0).min(100.0))
}

/// The app's update dialog, in the look of [`custom_dialog`]: a card on the
/// scrim with what the check found and what one can do about it. It opens
/// as the user's check starts, so checking and downloading each show. A
/// press on the scrim, Escape or the back button closes it, but not while
/// the update downloads or installs.
fn update_dialog(updates: Updates) -> impl IntoElement {
    let stage = updates.stage;
    let open = move || stage.get() != UpdateStage::Idle;
    let cancel = move || {
        if updates.closable() {
            updates.close();
        }
    };
    when(open, move || {
        dialog()
            .animation(ModalAnimation::Fade)
            .on_cancel(cancel)
            .child(
                view()
                    .flex_1()
                    .items_center()
                    .justify_center()
                    .p_6()
                    .child(
                        view()
                            .absolute()
                            .top_0()
                            .right_0()
                            .bottom_0()
                            .left_0()
                            .bg(colors::SCRIM)
                            .on_press(cancel),
                    )
                    .child(
                        view()
                            .w_full()
                            .max_w(px(400.0))
                            .gap_3()
                            .p(px(20.0))
                            .bg(colors::SURFACE)
                            .rounded(px(radius::CARD))
                            .border_curve(BorderCurve::Continuous)
                            .border_1()
                            .border_color(colors::BORDER)
                            .finish(Finish::Card)
                            .child(dynamic(move || update_dialog_body(updates))),
                    ),
            )
    })
}

/// What the update dialog says at its stage: a title, a message, and the
/// notes, the progress or the buttons.
fn update_dialog_body(updates: Updates) -> Vec<AnyElement> {
    let title = |said: String| {
        text(said)
            .text_size(px(17.0))
            .font_weight(FontWeight::SEMIBOLD)
            .text_color(colors::TEXT)
            .into_element()
    };
    let message = |said: String| {
        text(said)
            .text_size(px(14.0))
            .line_height(px(20.0))
            .text_color(colors::MUTED)
            .into_element()
    };
    let ok = || {
        view()
            .flex_row()
            .justify_end()
            .pt_2()
            .child(button("update.ok", ButtonVariant::Accent, move || {
                updates.close()
            }))
            .into_element()
    };
    let cancel = || {
        view()
            .flex_row()
            .justify_end()
            .pt_2()
            .child(button(
                "update.cancel",
                ButtonVariant::Secondary,
                move || updates.close(),
            ))
            .into_element()
    };
    // A bar filled to `value` percent; without one, it runs to and fro.
    let bar = |value: Option<f32>| {
        progress()
            .value(value.unwrap_or(0.0))
            .indeterminate(value.is_none())
            .track_style(|s| s.h(px(6.0)).rounded_full().overflow_hidden().bg(colors::TRACK))
            .indicator_style(move |s| match value {
                Some(_) => s.h_full().rounded_full().bg(colors::ACCENT_FILL),
                None => s.h_full().rounded_full().w(px(0.0)),
            })
            .into_element()
    };
    match updates.stage.get() {
        UpdateStage::Idle => Vec::new(),
        UpdateStage::Checking => vec![
            title(t!("update.checking_title")),
            message(t!("update.checking_message")),
            bar(None),
            cancel(),
        ],
        UpdateStage::UpToDate(version) => vec![
            title(t!("update.up_to_date_title")),
            message(t!("update.up_to_date_message", name = app_name(), version = version)),
            ok(),
        ],
        UpdateStage::Development(latest) => vec![
            title(t!("update.development_title")),
            message(match latest {
                Some(latest) => t!("update.development_latest", version = latest),
                None => t!("update.development_message"),
            }),
            ok(),
        ],
        UpdateStage::CheckFailed(error) => vec![
            title(t!("update.check_failed_title")),
            message(t!("update.check_failed_message")),
            message(error),
            ok(),
        ],
        UpdateStage::InstallFailed(error) => vec![
            title(t!("update.install_failed_title")),
            message(error),
            ok(),
        ],
        UpdateStage::Available => {
            let Some(offer) = updates.prompt.get() else {
                return Vec::new();
            };
            let notes = offer.notes();
            let install_label = if offer.can_install() {
                "update.install"
            } else {
                "update.download"
            };
            let version = offer.version();
            let mut body = vec![
                title(t!("update.available_title", version = version)),
                message(t!(
                    "update.available_message",
                    name = offer.name(),
                    version = version,
                    current = offer.current()
                )),
            ];
            if matches!(offer, Offer::Release { .. }) && !offer.can_install() {
                body.push(message(t!("update.browser_message")));
            }
            if let Some(notes) = notes {
                body.push(
                    inset()
                        .max_h(px(200.0))
                        .child(
                            scroll().child(
                                text(notes)
                                    .p(px(12.0))
                                    .text_size(px(13.0))
                                    .line_height(px(19.0))
                                    .text_color(colors::TEXT),
                            ),
                        )
                        .into_element(),
                );
            }
            let skip = offer.clone();
            let skip = button("update.skip", ButtonVariant::Secondary, move || {
                skip.skip();
                updates.close();
            });
            let later = button("update.later", ButtonVariant::Secondary, move || {
                updates.close()
            });
            let install = button(install_label, ButtonVariant::Accent, move || {
                install_update(updates)
            });
            // The small buttons fit on one line inside the card: keep the two
            // secondary actions together on the left and put the main action
            // on the right, with the space between them taking up the slack.
            body.push(
                view()
                    .flex_row()
                    .items_center()
                    .gap_2()
                    .pt_2()
                    .child(skip)
                    .child(later)
                    .child(view().flex_1())
                    .child(install)
                    .into_element(),
            );
            body
        }
        UpdateStage::Downloading(received, total) => {
            let label = match (percent(received, total), total) {
                (Some(percent), Some(total)) => t!(
                    "update.progress_percent",
                    percent = format!("{percent:.0}"),
                    received = megabytes(received),
                    total = megabytes(total)
                ),
                (_, Some(total)) => t!(
                    "update.progress",
                    received = megabytes(received),
                    total = megabytes(total)
                ),
                (_, None) => megabytes(received),
            };
            let (name, version) = updates
                .prompt
                .get()
                .map(|offer| (offer.name(), offer.version()))
                .unwrap_or_default();
            vec![
                title(t!("update.downloading_title")),
                message(t!("update.downloading_message", name = name, version = version)),
                bar(percent(received, total)),
                text(label)
                    .tabular_nums()
                    .text_size(px(12.0))
                    .text_color(colors::MUTED)
                    .into_element(),
                cancel(),
            ]
        }
        UpdateStage::BrowserDownload(version) => vec![
            title(t!("update.browser_downloading_title", version = version)),
            message(t!("update.browser_downloading_message")),
            ok(),
        ],
        UpdateStage::Installing => vec![
            title(t!("update.installing_title")),
            message(t!("update.installing_message")),
        ],
    }
}

/// The app's name, as its package gives it.
fn app_name() -> String {
    app_info()
        .and_then(|info| info.name)
        .unwrap_or_else(|| "demo-nsh".to_owned())
}

/// A row with a label (a key) on the left and a quieter value on the right.
fn info_row(
    first: bool,
    label: &'static str,
    value: impl IntoReactive<SharedString>,
) -> impl IntoElement {
    row(first)
        .justify_between()
        .gap_4()
        .child(text(tr(label)).text_size(px(15.0)).text_color(colors::TEXT))
        .child(
            text(value)
                .text_size(px(15.0))
                .tabular_nums()
                .text_color(colors::MUTED),
        )
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn versions_compare_by_number() {
        assert!(is_newer("1.0.3", "1.0.2"));
        assert!(is_newer("1.0.10", "1.0.9"));
        assert!(is_newer("v2.0", "1.9.9"));
        assert!(!is_newer("1.0.3", "1.0.3"));
        assert!(!is_newer("1.0.2", "1.0.3"));
        assert!(!is_newer("1.0.3-beta", "1.0.3"));
        // A run without a version (unknown) is behind any release.
        assert!(is_newer("1.0.3", ""));
    }
}
