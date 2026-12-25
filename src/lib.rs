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

use nsh_base::{AlertDialogInput, AlertDialogOptions, alert_dialog, dialog};
use nsh_core::{
    Bounds, Points,
    platform::{Locale, Os},
    prelude::*,
    runtime::{UpdatePromptOptions, prompt_for_update},
    t,
};
use theme::{Finish, Finished, colors, motion, radius, tints};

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
    let selected = signal(0_usize);
    let appearance = signal(Appearance::System);
    let notifications = signal(true);
    let haptics = signal(false);
    // Empty until a dialog closes ("None yet" shows, in the app's language).
    let answer = signal(SharedString::default());
    let dialog_open = signal(false);
    // The language Settings picked: `None` follows the user's.
    let language = signal(None::<&'static str>);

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
    // otherwise NSH's own prompt asks. `nsh run`, `cargo run` and the web
    // never find one.
    spawn(prompt_for_update(UpdatePromptOptions::default().quiet(true)));

    // Window model v2 (nsh 0.11): the app host never shows, so a desktop app
    // declares its own window — with a title bar, resizable and movable.
    // Off the desktops `window()` shows its content in the app's one surface.
    nsh_core::element::desktop::window()
        .id("main")
        .title("demo-nsh")
        .default_size(size(px(900.0), px(640.0)))
        .content(move || {
            let body = dynamic(move || match tab.get() {
                1 => discover_page(selected, desktop).into_element(),
                2 => dialog_page(answer, dialog_open, desktop).into_element(),
                3 => settings_page(appearance, language, notifications, haptics, desktop)
                    .into_element(),
                _ => home_page(count, desktop).into_element(),
            });

            if desktop {
                desktop_shell(tab, body).into_element()
            } else {
                phone_shell(tab, body).into_element()
            }
        })
}

// --- The two shells -------------------------------------------------------

/// The phone layout: content above a bottom tab bar, inside the safe area.
fn phone_shell(tab: Signal<usize>, body: AnyElement) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .bg(colors::BACKGROUND)
        .text_color(colors::TEXT)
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
                        ),
                )
                .child(
                    view().flex_1().min_h(px(0.0)).items_center().child(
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
/// one on a green tint, resting above the home indicator.
fn bottom_tab_bar(tab: Signal<usize>) -> impl IntoElement {
    view()
        .flex_row()
        .pt_1()
        .border_t_1()
        .border_t_color(colors::LINE)
        .bg(colors::SURFACE)
        .pb_safe_area()
        .children(DESTINATIONS.iter().enumerate().map(|(index, item)| {
            let active = move || tab.get() == index;
            view()
                .flex_1()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_1()
                .py_2()
                .role(AccessibilityRole::Tab)
                .accessibility_state(move || AccessibilityState {
                    selected: active(),
                    ..AccessibilityState::default()
                })
                .on_press(move || tab.set(index))
                .child(
                    view()
                        .h(px(28.0))
                        .px_4()
                        .rounded(px(14.0))
                        .items_center()
                        .justify_center()
                        .bg(move || {
                            if active() {
                                tints::ACCENT
                            } else {
                                AdaptiveColor::TRANSPARENT
                            }
                        })
                        .child(text(item.icon).text_size(px(18.0))),
                )
                .child(
                    text(tr(item.title))
                        .text_size(px(11.0))
                        .font_weight(FontWeight::MEDIUM)
                        .style_when(active, |s| s.font_weight(FontWeight::SEMIBOLD))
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

/// A page's title and a one-line description (both keys), as both layouts
/// open with it.
fn title_block(title: &'static str, subtitle: &'static str, desktop: bool) -> impl IntoElement {
    view()
        .flex_col()
        .gap_1()
        .pt_6()
        .pb_4()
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
        )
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
/// with a pointer, 36 on a touch screen, where presses also count past it up
/// to a 44 pt target; its label (a key) in regular weight, a touch of
/// transparency under the pointer, dimmed while pressed.
fn button(
    label: &'static str,
    variant: ButtonVariant,
    on_press: impl Fn() + 'static,
) -> impl IntoElement {
    let desktop = is_desktop();
    let (height, pad, font) = if desktop {
        (24.0, 8.0, 12.0)
    } else {
        (36.0, 12.0, 14.0)
    };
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
        .hover(|s| s.opacity(0.92))
        .active(|s| s.opacity(0.8))
        .on_press(on_press)
        .child(text(tr(label)).text_size(px(font)).text_color(content))
}

// --- The pages ------------------------------------------------------------

/// Home: a counter you tap, and two facts about how this screen is running.
fn home_page(count: Signal<u32>, desktop: bool) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block("nav.home", "home.subtitle", desktop))
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_4()
                    .pb_8()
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
        .child(title_block("nav.discover", "discover.subtitle", desktop))
        .child(
            scroll()
                .flex_1()
                .min_h(px(0.0))
                .child(view().pb_8().child(card(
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
                ))),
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
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block("nav.dialog", "dialog.subtitle", desktop))
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_4()
                    .pb_8()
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
    desktop: bool,
) -> impl IntoElement {
    view()
        .flex_1()
        .flex_col()
        .min_h(px(0.0))
        .child(title_block("nav.settings", "settings.subtitle", desktop))
        .child(
            scroll().flex_1().min_h(px(0.0)).child(
                view()
                    .flex_col()
                    .gap_4()
                    .pb_8()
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
                            .when(os() != Os::Web, |v| v.child(update_row())),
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

/// "Check for Updates": NSH's update prompt, which here also says when the
/// app is up to date or the check failed (the user asked).
fn update_row() -> impl IntoElement {
    row(false)
        .justify_between()
        .gap_4()
        .child(
            text(tr("settings.updates"))
                .text_size(px(15.0))
                .text_color(colors::TEXT),
        )
        .child(button(
            "settings.check_updates",
            ButtonVariant::Secondary,
            || {
                spawn(prompt_for_update(UpdatePromptOptions::default()));
            },
        ))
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
