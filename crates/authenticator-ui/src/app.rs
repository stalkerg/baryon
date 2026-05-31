// SPDX-License-Identifier: GPL-3.0-only

use crate::state::{AppStatus, AuthenticatorAppState, AuthenticatorItemViewModel};
use crate::theme::Theme;
use gpui::{
    App, Application, Bounds, Context, IntoElement, SharedString, Window, WindowBounds,
    WindowOptions, div, prelude::*, px, rgb, size,
};

pub fn run() {
    Application::new().run(|cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.0), px(700.0)), cx);
        cx.open_window(
            WindowOptions {
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                ..Default::default()
            },
            |_, cx| cx.new(|_| RootView::new(AuthenticatorAppState::sample_ready())),
        )
        .expect("failed to open GPUI window");
        cx.activate(true);
    });
}

struct RootView {
    state: AuthenticatorAppState,
    theme: Theme,
}

impl RootView {
    fn new(state: AuthenticatorAppState) -> Self {
        Self {
            state,
            theme: Theme::dark(),
        }
    }

    fn status_label(&self) -> SharedString {
        match &self.state.status {
            AppStatus::Launching => "Launching".into(),
            AppStatus::Locked => "Locked".into(),
            AppStatus::Ready => "Ready".into(),
            AppStatus::Syncing => "Syncing".into(),
            AppStatus::Error(_) => "Error".into(),
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        div()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .p(px(28.0))
            .gap_4()
            .child(
                div()
                    .flex()
                    .justify_between()
                    .items_center()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(div().text_xl().child("Proton Authenticator"))
                            .child(
                                div()
                                    .text_color(theme.muted_text)
                                    .child("Native Linux client powered by Rust + GPUI"),
                            ),
                    )
                    .child(
                        div()
                            .px_3()
                            .py_1()
                            .rounded_md()
                            .bg(theme.panel)
                            .border_1()
                            .border_color(theme.border)
                            .child(self.status_label()),
                    ),
            )
            .child(
                div()
                    .rounded_md()
                    .bg(theme.panel)
                    .border_1()
                    .border_color(theme.border)
                    .p(px(14.0))
                    .child(format!(
                        "Search: {}",
                        if self.state.search_query.is_empty() {
                            "all items"
                        } else {
                            &self.state.search_query
                        }
                    )),
            )
            .children(self.state.items.iter().map(|item| item_card(item, theme)))
            .children(self.state.notification.iter().map(|message| {
                div()
                    .rounded_md()
                    .bg(rgb(0x251f3d))
                    .border_1()
                    .border_color(theme.accent)
                    .p(px(12.0))
                    .text_color(theme.text)
                    .child(message.clone())
            }))
    }
}

fn item_card(item: &AuthenticatorItemViewModel, theme: Theme) -> impl IntoElement {
    div()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .hover(move |style| style.bg(theme.panel_hover))
        .child(
            div()
                .flex()
                .justify_between()
                .items_center()
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(div().text_xl().child(item.issuer.clone()))
                        .child(div().text_color(theme.muted_text).child(item.name.clone())),
                )
                .child(
                    div()
                        .rounded_md()
                        .border_1()
                        .border_color(theme.accent)
                        .px_3()
                        .py_1()
                        .child(format!("{}s", item.remaining_seconds)),
                ),
        )
        .child(
            div()
                .flex()
                .items_end()
                .gap_3()
                .child(div().text_size(px(42.0)).child(item.current_code.clone()))
                .child(
                    div()
                        .text_color(theme.muted_text)
                        .child(format!("next {}", item.next_code)),
                ),
        )
}
