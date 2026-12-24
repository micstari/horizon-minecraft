//! Signing in with a TLauncher account (docs/tlauncher-accounts.md): its username and password,
//! in Settings' Account section (both looks) and on the owner screen. The password is masked,
//! can't be copied out, and leaves the field for the sign-in thread when it is sent
//! (`SignIn::start_tlauncher`): never logged, never kept.
use super::*;

pub(crate) struct TlauncherForm {
    /// Shown: the player asked for it.
    pub(crate) open: bool,
    /// The sign-in under way (`Launcher::sign_in`) is this form's, not Microsoft's.
    pub(crate) active: bool,
    pub(crate) name: line_edit::LineEdit,
    pub(crate) password: line_edit::LineEdit,
    name_focus: FocusHandle,
    password_focus: FocusHandle,
    name_focused: bool,
    password_focused: bool,
}

impl TlauncherForm {
    pub(crate) fn new(cx: &mut App) -> Self {
        Self {
            open: false,
            active: false,
            name: line_edit::LineEdit::new(String::new(), 256, 28),
            password: line_edit::LineEdit::new(String::new(), 256, 28),
            name_focus: cx.focus_handle(),
            password_focus: cx.focus_handle(),
            name_focused: false,
            password_focused: false,
        }
    }

    pub(crate) fn note_focus(&mut self, window: &Window) {
        self.name_focused = self.name_focus.is_focused(window);
        self.password_focused = self.password_focus.is_focused(window);
    }
}

/// Which of the form's two fields.
#[derive(Clone, Copy, PartialEq)]
enum Field {
    Name,
    Password,
}

impl Launcher {
    /// Opens the form, with `name` filled in when an account signs in again.
    pub(crate) fn open_tlauncher_form(&mut self, name: Option<&str>) {
        self.tlauncher.open = true;
        if let Some(name) = name {
            self.tlauncher.name.set(name.to_owned());
        }
        self.tlauncher.password.set(String::new());
    }

    fn close_tlauncher_form(&mut self) {
        self.tlauncher.open = false;
        self.tlauncher.password.set(String::new());
        if self.tlauncher.active {
            self.cancel_sign_in();
        }
    }

    /// Sends the form: the sign-in runs on its own thread, and shows where every sign-in shows.
    pub(crate) fn begin_tlauncher_sign_in(&mut self) {
        let name = self.tlauncher.name.text().trim().to_owned();
        if name.is_empty() || self.tlauncher.password.text().is_empty() {
            self.cancel_sign_in();
            self.tlauncher.active = true;
            self.sign_in_state = Some(SignInState::Done(Err(
                account::tlauncher::CREDENTIALS.into()
            )));
            return;
        }
        self.cancel_sign_in();
        let password = self.tlauncher.password.take();
        self.sign_in = Some(SignIn::start_tlauncher(name, password));
        self.sign_in_state = Some(SignInState::Working(account::session::Phase::Tlauncher));
        self.tlauncher.active = true;
    }

    /// The Microsoft sign-in's state, for what shows it: none while the sign-in is TLauncher's,
    /// which its own form shows.
    pub(crate) fn microsoft_sign_in(&self) -> Option<&SignInState> {
        self.sign_in_state
            .as_ref()
            .filter(|_| !self.tlauncher.active)
    }

    /// The account already signed in, while one is: the launcher keeps one account, so nothing
    /// offers to add another until it signs out (`accept_sign_in` refuses one anyway).
    pub(crate) fn the_one_account(&self) -> Option<&account::Account> {
        self.accounts.accounts.first()
    }

    /// What is said where adding an account would be, while one is signed in.
    pub(crate) fn one_account_note(&self) -> Option<String> {
        self.the_one_account().map(|a| {
            trf(
                "The launcher keeps one account: sign out of {name} first.",
                &[("name", &a.name)],
            )
        })
    }

    /// Whether the TLauncher form shows: no account yet, or it is open (signing a TLauncher
    /// account in again) or at work.
    pub(crate) fn tlauncher_form_shown(&self) -> bool {
        self.the_one_account().is_none() || self.tlauncher.open || self.tlauncher.active
    }

    /// Whether the TLauncher sign-in is the one under way.
    fn tlauncher_busy(&self) -> bool {
        self.tlauncher.active && matches!(self.sign_in_state, Some(SignInState::Working(_)))
    }

    /// The button that opens the form, and the form once open.
    pub(crate) fn tlauncher_form_view(&self, cx: &mut Context<Self>) -> Div {
        let t = self.theme;
        if !self.tlauncher.open {
            return div().flex().child(
                button(
                    "tlauncher-open",
                    "Sign in with TLauncher",
                    Kind::Secondary,
                    &t,
                )
                .on_click(cx.listener(|this, _: &ClickEvent, window, cx| {
                    this.open_tlauncher_form(None);
                    window.focus(&this.tlauncher.name_focus, cx);
                    cx.notify();
                })),
            );
        }
        let busy = self.tlauncher_busy();
        let status = match (&self.sign_in_state, self.tlauncher.active) {
            (Some(SignInState::Working(phase)), true) => {
                Some(div().text_color(t.muted).child(tr(phase.label())))
            }
            (Some(SignInState::Done(Err(e))), true) => {
                Some(div().text_color(t.danger).child(self.sign_in_error(e)))
            }
            (Some(SignInState::Done(Ok(a))), true) => Some(div().text_color(t.muted).child(trf(
                "Signed in as {name} with TLauncher.",
                &[("name", &a.name)],
            ))),
            _ => None,
        };
        let send = button(
            "tlauncher-send",
            if busy { "Signing in…" } else { "Sign in" },
            Kind::Primary,
            &t,
        );
        let send = if busy {
            disabled(send)
        } else {
            send.on_click(cx.listener(|this, _: &ClickEvent, _, cx| {
                this.begin_tlauncher_sign_in();
                cx.notify();
            }))
        };
        div()
            .flex()
            .flex_col()
            .gap(px(8.))
            .child(self.tlauncher_field(Field::Name, cx))
            .child(self.tlauncher_field(Field::Password, cx))
            .children(status)
            .child(div().flex().gap(px(4.)).child(send).child(
                button("tlauncher-cancel", "Cancel", Kind::Ghost, &t).on_click(cx.listener(
                    |this, _: &ClickEvent, _, cx| {
                        this.close_tlauncher_form();
                        cx.notify();
                    },
                )),
            ))
            .child(div().text_size(px(12.)).text_color(t.muted).child(tr(
                "Your password goes only to tlauncher.org, once, and is never saved. A \
                         TLauncher account plays singleplayer and LAN; it cannot join \
                         online-mode servers.",
            )))
    }

    fn tlauncher_field(&self, field: Field, cx: &mut Context<Self>) -> Stateful<Div> {
        let t = self.theme;
        let (id, focus, focused, placeholder) = match field {
            Field::Name => (
                "tlauncher-name",
                self.tlauncher.name_focus.clone(),
                self.tlauncher.name_focused,
                tr("TLauncher username or email"),
            ),
            Field::Password => (
                "tlauncher-password",
                self.tlauncher.password_focus.clone(),
                self.tlauncher.password_focused,
                tr("Password"),
            ),
        };
        let edit = match field {
            Field::Name => &self.tlauncher.name,
            Field::Password => &self.tlauncher.password,
        };
        let content = line_edit::content_with(
            edit,
            &t,
            focused,
            false,
            field == Field::Password,
            placeholder.into(),
        );
        let click_focus = focus.clone();
        let el = div()
            .id(id)
            .track_focus(&focus)
            .child(crate::pad_nav::field(&focus))
            .flex()
            .items_center()
            .w_full()
            .max_w(px(320.))
            .h(px(32.))
            .px(px(12.))
            .cut_straight()
            .bg(if focused {
                t.accent.opacity(0.12)
            } else {
                t.well
            })
            .text_size(px(13.))
            .cursor_text()
            .child(content)
            .on_click(cx.listener(move |_, _: &ClickEvent, window, cx| {
                window.focus(&click_focus, cx);
                cx.notify();
            }))
            .on_key_down(cx.listener(move |this, ev: &KeyDownEvent, window, cx| {
                let k = &ev.keystroke;
                let command = k.modifiers.control || k.modifiers.platform;
                // A password never leaves its field through the clipboard.
                if field == Field::Password && command && matches!(k.key.as_str(), "c" | "x") {
                    cx.stop_propagation();
                    return;
                }
                let edit = match field {
                    Field::Name => &mut this.tlauncher.name,
                    Field::Password => &mut this.tlauncher.password,
                };
                match line_edit::handle(edit, ev, cx) {
                    line_edit::Key::Pass => return,
                    line_edit::Key::Escape => window.blur(cx),
                    line_edit::Key::Enter if field == Field::Name => {
                        window.focus(&this.tlauncher.password_focus, cx)
                    }
                    line_edit::Key::Enter if !this.tlauncher_busy() => {
                        this.begin_tlauncher_sign_in()
                    }
                    _ => {}
                }
                cx.stop_propagation();
                cx.notify();
            }));
        match field {
            Field::Name => line_edit::mouse(el, cx, |this: &mut Launcher| &mut this.tlauncher.name),
            Field::Password => {
                line_edit::mouse(el, cx, |this: &mut Launcher| &mut this.tlauncher.password)
            }
        }
    }
}
