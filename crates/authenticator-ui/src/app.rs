// SPDX-License-Identifier: GPL-3.0-only

use crate::state::{AppStatus, AuthenticatorAppState, AuthenticatorItemViewModel, unix_now};
use crate::theme::Theme;
use authenticator_app::LocalAuthenticatorService;
use authenticator_domain::{AuthenticatorItem, EntryType, NewItem, OtpAlgorithm};
use authenticator_security::KeyringSecretStore;
use authenticator_storage::LibsqlItemRepository;
use directories::ProjectDirs;
use gpui::{
    AnyElement, App, Application, Bounds, ClipboardItem, Context, IntoElement, SharedString, Timer,
    Window, WindowBounds, WindowOptions, div, prelude::*, px, rgb, size,
};
use std::fs;
use std::path::PathBuf;
use std::time::Duration;
use tokio::runtime::Runtime;

pub fn run() {
    let runtime = Runtime::new().expect("failed to create Tokio runtime");
    let service = runtime.block_on(open_service(false));
    Application::new().run(move |cx: &mut App| {
        let bounds = Bounds::centered(None, size(px(980.0), px(700.0)), cx);
        let mut runtime = Some(runtime);
        let mut service = Some(service);
        let window = cx
            .open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    ..Default::default()
                },
                move |_, cx| {
                    cx.new(|_| {
                        RootView::new(
                            runtime.take().expect("runtime consumed once"),
                            service.take().expect("service consumed once"),
                        )
                    })
                },
            )
            .expect("failed to open GPUI window");
        window
            .update(cx, |view, window, cx| {
                view.start_ticker(window, cx);
            })
            .expect("failed to start TOTP ticker");
        cx.activate(true);
    });
}

async fn open_service(
    allow_fallback_creation: bool,
) -> Result<LocalAuthenticatorService<KeyringSecretStore>, String> {
    let db_path = database_path()?;
    let repo = LibsqlItemRepository::open(&db_path)
        .await
        .map_err(|e| e.to_string())?;
    let service_name = if cfg!(debug_assertions) {
        KeyringSecretStore::DEV_SERVICE_NAME
    } else {
        KeyringSecretStore::SERVICE_NAME
    };
    let keyring = KeyringSecretStore::new(service_name);
    LocalAuthenticatorService::open(repo, keyring, allow_fallback_creation)
        .await
        .map_err(|e| e.to_string())
}

fn database_path() -> Result<PathBuf, String> {
    let dirs = ProjectDirs::from("com", "Proton", "Authenticator GPUI")
        .ok_or_else(|| "could not determine application data directory".to_string())?;
    let data_dir = dirs.data_local_dir();
    fs::create_dir_all(data_dir).map_err(|e| format!("could not create data directory: {e}"))?;
    Ok(data_dir.join("authenticator.libsql"))
}

type UiService = Result<LocalAuthenticatorService<KeyringSecretStore>, String>;

struct RootView {
    runtime: Runtime,
    service: UiService,
    loaded_items: Vec<AuthenticatorItem>,
    state: AuthenticatorAppState,
    theme: Theme,
}

impl RootView {
    fn new(runtime: Runtime, service: UiService) -> Self {
        let mut this = Self {
            runtime,
            service,
            loaded_items: Vec::new(),
            state: AuthenticatorAppState::new(AppStatus::Launching),
            theme: Theme::dark(),
        };
        this.reload_items("Native GPUI app is using local libSQL storage".to_string());
        this
    }

    fn start_ticker(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.entity();
        window
            .spawn(cx, async move |cx| {
                loop {
                    Timer::after(Duration::from_millis(500)).await;
                    if cx
                        .update(|_, cx| {
                            let _ = view.update(cx, |view, cx| {
                                view.refresh_codes(None);
                                cx.notify();
                            });
                        })
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
    }

    fn reload_items(&mut self, notification: String) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.list_items()) {
                    Ok(items) => {
                        self.loaded_items = items;
                        self.refresh_codes(Some(notification));
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()));
                    }
                }
            }
            Ok(service) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(service.startup_status()));
            }
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone()));
            }
        }
    }

    fn refresh_codes(&mut self, notification: Option<String>) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match service.generate_codes_for_items(&self.loaded_items, unix_now()) {
                    Ok(codes) => {
                        self.state = AuthenticatorAppState::from_items(
                            AppStatus::Ready,
                            &self.loaded_items,
                            &codes,
                            notification.or_else(|| self.state.notification.clone()),
                        );
                    }
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()));
                    }
                }
            }
            Ok(service) => {
                self.state = AuthenticatorAppState::new(AppStatus::from(service.startup_status()));
            }
            Err(err) => {
                self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone()));
            }
        }
    }

    fn accept_fallback(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match self.service.as_mut() {
            Ok(service) => match self.runtime.block_on(service.accept_fallback_storage()) {
                Ok(()) => self.reload_items("Fallback storage key accepted explicitly".to_string()),
                Err(err) => {
                    self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                }
            },
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn add_sample_totp(
        &mut self,
        _event: &gpui::ClickEvent,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let item = NewItem {
            entry_type: EntryType::Totp,
            issuer: "Example".to_string(),
            name: format!("local-{}@example.test", self.loaded_items.len() + 1),
            note: "Created from the native GPUI local flow".to_string(),
            period: 30,
            digits: 6,
            algorithm: OtpAlgorithm::Sha1,
            secret: "JBSWY3DPEHPK3PXP".to_string(),
        };
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.add_item(item)) {
                    Ok(_) => self.reload_items("Added local TOTP entry".to_string()),
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => {
                self.state.notification =
                    Some("Unlock or initialize storage before adding items".to_string())
            }
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn delete_item(&mut self, id: String, cx: &mut Context<Self>) {
        match self.service.as_ref() {
            Ok(service) if service.is_ready() => {
                match self.runtime.block_on(service.delete_item(&id)) {
                    Ok(()) => self.reload_items("Deleted local entry".to_string()),
                    Err(err) => {
                        self.state = AuthenticatorAppState::new(AppStatus::Error(err.to_string()))
                    }
                }
            }
            Ok(_) => self.state.notification = Some("Storage is not ready".to_string()),
            Err(err) => self.state = AuthenticatorAppState::new(AppStatus::Error(err.clone())),
        }
        cx.notify();
    }

    fn copied_code(&mut self, cx: &mut Context<Self>) {
        self.state.notification = Some("Code copied to clipboard".to_string());
        cx.notify();
    }

    fn status_label(&self) -> SharedString {
        match &self.state.status {
            AppStatus::Launching => "Launching".into(),
            AppStatus::Locked => "Locked".into(),
            AppStatus::Ready => "Ready".into(),
            AppStatus::NeedsFallbackConsent { .. } => "Action required".into(),
            AppStatus::Syncing => "Syncing".into(),
            AppStatus::Error(_) => "Error".into(),
        }
    }
}

impl Render for RootView {
    fn render(&mut self, _window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = self.theme;
        let content: AnyElement = match &self.state.status {
            AppStatus::NeedsFallbackConsent { reason } => {
                fallback_consent(theme, reason.clone(), cx).into_any_element()
            }
            AppStatus::Error(message) => {
                status_panel(theme, "Error", message.clone()).into_any_element()
            }
            AppStatus::Locked => status_panel(
                theme,
                "Locked",
                "Password unlock UI is next in Phase 2".to_string(),
            )
            .into_any_element(),
            _ => main_content(theme, &self.state.items, cx).into_any_element(),
        };

        div()
            .size_full()
            .bg(theme.background)
            .text_color(theme.text)
            .flex()
            .flex_col()
            .p(px(28.0))
            .gap_4()
            .child(header(theme, self.status_label()))
            .child(content)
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

fn header(theme: Theme, status: SharedString) -> impl IntoElement {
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
                .child(status),
        )
}

fn main_content(
    theme: Theme,
    items: &[AuthenticatorItemViewModel],
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let cards = items
        .iter()
        .map(|item| item_card(item, theme, cx).into_any_element())
        .collect::<Vec<_>>();

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(
            div()
                .rounded_md()
                .bg(theme.panel)
                .border_1()
                .border_color(theme.border)
                .p(px(14.0))
                .flex()
                .justify_between()
                .items_center()
                .child("Local encrypted libSQL storage")
                .child(primary_button(
                    "Add sample TOTP",
                    cx.listener(RootView::add_sample_totp),
                )),
        )
        .when(items.is_empty(), |this| {
            this.child(status_panel(
                theme,
                "No entries yet",
                "Add a local TOTP entry to verify the native encrypted storage flow.".to_string(),
            ))
        })
        .children(cards)
}

fn fallback_consent(theme: Theme, reason: String, cx: &mut Context<RootView>) -> impl IntoElement {
    div()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.danger)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_3()
        .child(div().text_xl().child("Secret Service keyring is unavailable"))
        .child(div().text_color(theme.muted_text).child(reason))
        .child("Fallback mode still encrypts local data, but the storage key is kept locally. Use it only if you accept that weaker key storage model.")
        .child(primary_button(
            "I accept fallback key storage",
            cx.listener(RootView::accept_fallback),
        ))
}

fn status_panel(theme: Theme, title: &str, message: String) -> impl IntoElement {
    div()
        .rounded_md()
        .bg(theme.panel)
        .border_1()
        .border_color(theme.border)
        .p(px(18.0))
        .flex()
        .flex_col()
        .gap_2()
        .child(div().text_xl().child(title.to_string()))
        .child(div().text_color(theme.muted_text).child(message))
}

fn item_card(
    item: &AuthenticatorItemViewModel,
    theme: Theme,
    cx: &mut Context<RootView>,
) -> impl IntoElement {
    let code_to_copy = item.current_code.clone();
    let delete_id = item.id.clone();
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
                .justify_between()
                .gap_3()
                .child(
                    div()
                        .id(SharedString::from(format!("copy-{}", item.id)))
                        .text_size(px(42.0))
                        .cursor_pointer()
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.write_to_clipboard(ClipboardItem::new_string(code_to_copy.clone()));
                            this.copied_code(cx);
                        }))
                        .child(item.current_code.clone()),
                )
                .child(
                    div()
                        .text_color(theme.muted_text)
                        .child(format!("next {}", item.next_code)),
                )
                .child(danger_button(
                    "Delete",
                    cx.listener(move |this, _, _, cx| this.delete_item(delete_id.clone(), cx)),
                )),
        )
}

fn primary_button(
    label: &'static str,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(label))
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x6d4aff))
        .text_color(rgb(0xffffff))
        .cursor_pointer()
        .active(|style| style.opacity(0.85))
        .child(label)
        .on_click(listener)
}

fn danger_button(
    label: &'static str,
    listener: impl Fn(&gpui::ClickEvent, &mut Window, &mut App) + 'static,
) -> impl IntoElement {
    div()
        .id(SharedString::from(label))
        .px_3()
        .py_1()
        .rounded_md()
        .bg(rgb(0x40202a))
        .text_color(rgb(0xffb6c5))
        .cursor_pointer()
        .active(|style| style.opacity(0.85))
        .child(label)
        .on_click(listener)
}
