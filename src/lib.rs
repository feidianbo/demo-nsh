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
//! reads as one native app on every platform.

use nsh_base::theme;
use nsh_core::prelude::*;

/// The app's UI set (`nsh.json` `"rust"`): what a TSX entry may import from
/// `demo-nsh/native` (`README.md`, "Adding a TSX entry").
#[native_module("demo-nsh/native")]
fn native(registry: &mut Registry) {
    registry.register::<App>();
}

/// A destination in the navigation: an icon, a title and the page it opens.
struct Destination {
    icon: &'static str,
    title: &'static str,
}

/// The three destinations, shared by the bottom bar and the sidebar.
const DESTINATIONS: [Destination; 3] = [
    Destination {
        icon: "🏠",
        title: "Home",
    },
    Destination {
        icon: "🧭",
        title: "Discover",
    },
    Destination {
        icon: "⚙️",
        title: "Settings",
    },
];

/// Rows on the Discover page; selecting one highlights it.
const DISCOVER: [&str; 6] = [
    "Reactive components",
    "Native backends",
    "Safe-area layouts",
    "Platform idioms",
    "Design tokens",
    "Headless tests",
];

/// The application's root component.
#[component]
pub fn App() -> impl IntoElement {
    let tab = signal(0_usize);
    let count = signal(0_u32);
    let selected = signal(0_usize);
    let appearance = signal(Appearance::System);
    let notifications = signal(true);
    let haptics = signal(false);

    // The idiom does not change while the app runs, so the layout is chosen
    // once here; the page a signal selects is rebuilt reactively below.
    let desktop = is_desktop();

    let body = dynamic(move || match tab.get() {
        1 => discover_page(selected, desktop).into_element(),
        2 => settings_page(appearance, notifications, haptics, desktop).into_element(),
        _ => home_page(count, desktop).into_element(),
    });

    if desktop {
        desktop_shell(tab, body).into_element()
    } else {
        phone_shell(tab, body).into_element()
    }
}

// --- The two shells -------------------------------------------------------

/// The phone layout: content above a bottom tab bar, inside the safe area.
fn phone_shell(tab: Signal<usize>, body: AnyElement) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(
            view()
                .flex_1()
                .min_h(px(0.0))
                .px_4()
                .pt_safe_area()
                .child(body),
        )
        .child(bottom_tab_bar(tab))
}

/// The desktop layout: a sidebar beside a header bar over the content.
fn desktop_shell(tab: Signal<usize>, body: AnyElement) -> impl IntoElement {
    view()
        .flex_1()
        .flex_row()
        .bg(move || theme().background)
        .text_color(move || theme().foreground)
        .child(sidebar(tab))
        .child(
            view()
                .flex_1()
                .flex_col()
                .border_l_1()
                .border_color(move || theme().border)
                .child(
                    view()
                        .h(px(52.0))
                        .px_6()
                        .flex_row()
                        .items_center()
                        .border_b_1()
                        .border_color(move || theme().border)
                        .child(
                            text(move || DESTINATIONS[tab.get()].title)
                                .text_size(px(17.0))
                                .font_weight(FontWeight::SEMIBOLD),
                        ),
                )
                .child(
                    view()
                        .flex_1()
                        .min_h(px(0.0))
                        .items_center()
                        .child(
                            view()
                                .flex_1()
                                .min_h(px(0.0))
                                .w_full()
                                .max_w(px(720.0))
                                .px_8()
                                .child(body),
                        ),
                ),
        )
}

// --- Navigation -----------------------------------------------------------

/// A phone bottom tab bar: one pressable tab per destination, the selected
/// one drawn in the accent colour, resting above the home indicator.
fn bottom_tab_bar(tab: Signal<usize>) -> impl IntoElement {
    view()
        .flex_row()
        .border_t_1()
        .border_color(move || theme().border)
        .bg(move || theme().background)
        .pb_safe_area()
        .children(DESTINATIONS.iter().enumerate().map(|(index, item)| {
            let tab = tab;
            let on = tab.get() == index;
            view()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .py_2()
                .on_press(move || tab.set(index))
                .child(
                    text(item.icon)
                        .text_size(px(22.0))
                        .text_color(move || {
                            if tab.get() == index {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                )
                .child(
                    text(item.title)
                        .text_size(px(11.0))
                        .font_weight(if on { FontWeight::SEMIBOLD } else { FontWeight::MEDIUM })
                        .text_color(move || {
                            if tab.get() == index {
                                theme().primary
                            } else {
                                theme().muted_foreground
                            }
                        }),
                )
        }))
}

/// A desktop sidebar: the app name over a vertical list of destinations.
fn sidebar(tab: Signal<usize>) -> impl IntoElement {
    view()
        .w(px(240.0))
        .flex_col()
        .gap_1()
        .p_4()
        .bg(move || theme().sidebar)
        .text_color(move || theme().sidebar_foreground)
        .child(
            text("NSH Demo")
                .text_size(px(20.0))
                .font_weight(FontWeight::BOLD)
                .px_2()
                .pb_4(),
        )
        .children(DESTINATIONS.iter().enumerate().map(|(index, item)| {
            let tab = tab;
            view()
                .flex_row()
                .items_center()
                .gap_3()
                .px_3()
                .py_2()
                .rounded(px(8.0))
                .bg(move || {
                    if tab.get() == index {
                        theme().sidebar_accent
                    } else {
                        theme().sidebar.opacity(0.0)
                    }
                })
                .hover(|s| s.bg(theme().sidebar_accent))
                .on_press(move || tab.set(index))
                .child(text(item.icon).text_size(px(18.0)))
                .child(
                    text(item.title)
                        .flex_1()
                        .text_size(px(15.0))
                        .text_color(move || {
                            if tab.get() == index {
                                theme().primary
                            } else {
                                theme().sidebar_foreground
                            }
                        }),
                )
        }))
}

// --- Shared building blocks ----------------------------------------------

/// A page's title and a one-line description, as both layouts open with it.
fn title_block(title: &'static str, subtitle: &'static str, desktop: bool) -> impl IntoElement {
    view()
        .flex_col()
        .gap_1()
        .pt_6()
        .pb_4()
        .child(
            text(title)
                .text_size(px(if desktop { 26.0 } else { 32.0 }))
                .font_weight(FontWeight::BOLD),
        )
        .child(
            text(subtitle)
                .text_size(px(14.0))
                .text_color(move || theme().muted_foreground),
        )
}

/// A card: a rounded, bordered surface that groups content.
fn card(content: impl IntoElement) -> impl IntoElement {
    view()
        .flex_col()
        .gap_3()
        .p_6()
        .rounded_lg()
        .bg(move || theme().card)
        .border_1()
        .border_color(move || theme().border)
        .child(content)
}

/// A button filled with the primary colour, dimmed while pressed.
fn button(label: &'static str, on_press: impl Fn() + 'static) -> impl IntoElement {
    view()
        .px_5()
        .py_3()
        .rounded(px(12.0))
        .bg(move || theme().primary)
        .active(|s| s.opacity(0.7))
        .on_press(on_press)
        .child(
            text(label)
                .text_size(px(15.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || theme().primary_foreground),
        )
}

// --- The pages ------------------------------------------------------------

/// Home: a counter you tap, and two facts about how this screen is running.
fn home_page(count: Signal<u32>, desktop: bool) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block(
            "Home",
            "One Rust UI that fits a phone and a desktop.",
            desktop,
        ))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    view()
                        .flex_col()
                        .gap_4()
                        .pb_8()
                        .child(card(
                            view()
                                .flex_row()
                                .items_center()
                                .justify_between()
                                .child(
                                    view()
                                        .flex_col()
                                        .gap_1()
                                        .child(
                                            text("Taps")
                                                .text_size(px(13.0))
                                                .text_color(move || theme().muted_foreground),
                                        )
                                        .child(
                                            text(move || format!("{}", count.get()))
                                                .text_size(px(28.0))
                                                .font_weight(FontWeight::BOLD),
                                        ),
                                )
                                .child(
                                    view()
                                        .flex_row()
                                        .gap_2()
                                        .child(button("Tap", {
                                            let count = count;
                                            move || count.update(|value| *value += 1)
                                        }))
                                        .child(button("Reset", {
                                            let count = count;
                                            move || count.set(0)
                                        })),
                                ),
                        ))
                        .child(card(
                            view()
                                .flex_col()
                                .gap_3()
                                .child(info_row("Running on", platform_name()))
                                .child(info_row(
                                    "Layout",
                                    if desktop { "Desktop sidebar" } else { "Phone tabs" },
                                )),
                        )),
                ),
        )
}

/// Discover: a selectable list; the chosen row is highlighted.
fn discover_page(selected: Signal<usize>, desktop: bool) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block(
            "Discover",
            "Tap a row — the list is a native scroller.",
            desktop,
        ))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    view()
                        .flex_col()
                        .gap_2()
                        .pb_8()
                        .children(DISCOVER.iter().enumerate().map(|(index, item)| {
                            let selected = selected;
                            view()
                                .flex_row()
                                .items_center()
                                .gap_3()
                                .px_4()
                                .py_3()
                                .rounded(px(10.0))
                                .bg(move || {
                                    if selected.get() == index {
                                        theme().accent
                                    } else {
                                        theme().card
                                    }
                                })
                                .border_1()
                                .border_color(move || theme().border)
                                .active(|s| s.opacity(0.8))
                                .on_press(move || selected.set(index))
                                .child(
                                    text(*item)
                                        .flex_1()
                                        .text_size(px(15.0))
                                        .text_color(move || {
                                            if selected.get() == index {
                                                theme().accent_foreground
                                            } else {
                                                theme().foreground
                                            }
                                        }),
                                )
                                .child(
                                    text(move || if selected.get() == index { "✓" } else { "" })
                                        .text_size(px(16.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().primary),
                                )
                        })),
                ),
        )
}

/// Settings: an appearance choice that recolours the whole app, a switch,
/// and a few about rows.
fn settings_page(
    appearance: Signal<Appearance>,
    notifications: Signal<bool>,
    haptics: Signal<bool>,
    desktop: bool,
) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block(
            "Settings",
            "Changes apply live, in the system's own colours.",
            desktop,
        ))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(
                    view()
                        .flex_col()
                        .gap_4()
                        .pb_8()
                        .child(card(
                            view()
                                .flex_col()
                                .gap_3()
                                .child(
                                    text("Appearance")
                                        .text_size(px(13.0))
                                        .font_weight(FontWeight::SEMIBOLD)
                                        .text_color(move || theme().muted_foreground),
                                )
                                .child(view().flex_row().gap_2().p_1().rounded(px(12.0)).bg(move || theme().muted).children([
                                    segment("System", Appearance::System, appearance),
                                    segment("Light", Appearance::Light, appearance),
                                    segment("Dark", Appearance::Dark, appearance),
                                ])),
                        ))
                        .child(card(
                            view()
                                .flex_col()
                                .child(switch_row("Notifications", notifications))
                                .child(divider())
                                .child(switch_row("Haptics", haptics)),
                        ))
                        .child(card(
                            view()
                                .flex_col()
                                .gap_3()
                                .child(info_row("Platform", platform_name()))
                                .child(info_row("OS", os().name()))
                                .child(info_row("Idiom", format!("{:?}", idiom()))),
                        )),
                ),
        )
}

// --- Small native controls -----------------------------------------------

/// One segment of the appearance control: filled while it is the choice.
fn segment(label: &'static str, value: Appearance, appearance: Signal<Appearance>) -> impl IntoElement {
    view()
        .flex_1()
        .justify_center()
        .py_2()
        .rounded(px(9.0))
        .bg(move || {
            if appearance.get() == value {
                theme().background
            } else {
                theme().muted.opacity(0.0)
            }
        })
        .on_press(move || {
            appearance.set(value);
            set_color_scheme(value);
        })
        .child(
            text(label)
                .text_size(px(14.0))
                .font_weight(FontWeight::MEDIUM)
                .text_color(move || {
                    if appearance.get() == value {
                        theme().foreground
                    } else {
                        theme().muted_foreground
                    }
                }),
        )
}

/// A settings row with a switch at its trailing edge.
fn switch_row(label: &'static str, on: Signal<bool>) -> impl IntoElement {
    switch_row_bound(label, on)
}

fn switch_row_bound(label: &'static str, on: Signal<bool>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .py_2()
        .on_press(move || on.update(|value| *value = !*value))
        .child(text(label).text_size(px(15.0)))
        .child(dynamic(move || toggle(on.get())))
}

/// The switch itself: a pill whose knob slides with its state.
fn toggle(on: bool) -> impl IntoElement {
    let pill = view()
        .w(px(51.0))
        .h(px(31.0))
        .rounded_full()
        .flex_row()
        .p_1()
        .bg(if on {
            theme().primary
        } else {
            theme().input
        });
    let pill = if on { pill.justify_end() } else { pill.justify_start() };
    pill.child(
        view()
            .w(px(27.0))
            .h(px(27.0))
            .rounded_full()
            .bg(theme().background),
    )
}

/// A hairline divider between rows.
fn divider() -> impl IntoElement {
    view().h_1().w_full().bg(move || theme().border)
}

/// A label on the left, a value on the right.
fn info_row(label: &'static str, value: impl Into<SharedString>) -> impl IntoElement {
    view()
        .flex_row()
        .items_center()
        .justify_between()
        .gap_4()
        .child(text(label).text_size(px(15.0)))
        .child(
            text(value.into())
                .text_size(px(15.0))
                .text_color(move || theme().muted_foreground),
        )
}
