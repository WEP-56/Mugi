use super::*;
use crate::i18n::tr;
use crate::{
    vault::{Account, Vault},
    vault_windows,
};
use std::rc::Rc;

struct Editor {
    old: Option<Account>,
    fields: [Entity<TextInput>; 3],
    confirm: bool,
}
#[derive(Default)]
struct Access {
    verified: bool,
    pending: Option<Rc<()>>,
}
impl Access {
    // None means the dialog belongs to a page that is no longer open.
    fn finish(&mut self, ticket: &Rc<()>, ok: bool) -> Option<bool> {
        if !self.pending.as_ref().is_some_and(|p| Rc::ptr_eq(p, ticket)) {
            return None;
        }
        self.pending = None;
        self.verified = ok;
        Some(ok)
    }
}
#[derive(Default, PartialEq, Eq)]
enum ClearWeb {
    #[default]
    Idle,
    Confirm,
    Pending,
    Done,
    Failed,
    NoPage,
}
pub(super) struct PasswordPage {
    clear_web: ClearWeb,
    space: String,
    tab: String,
    vault: Vault,
    accounts: Vec<Account>,
    access: Access,
    editor: Option<Editor>,
    search: Entity<TextInput>,
    error: &'static str,
    copied: Option<Account>,
}
impl PasswordPage {
    fn reload(&mut self) {
        self.editor = None;
        self.copied = None;
        self.error = "";
        match self.vault.accounts() {
            Ok(rows) => self.accounts = rows,
            Err(_) => {
                self.accounts.clear();
                self.error = tr("无法读取密码列表，请重新打开设置。");
            }
        }
    }
    fn save(&mut self, cx: &App) -> Result<()> {
        let Some(form) = &self.editor else {
            return Ok(());
        };
        if form.old.is_some() && !self.access.verified {
            anyhow::bail!("locked");
        }
        let [site, user, secret] = &form.fields;
        let Some(account) = Account::new(site.read(cx).value(), user.read(cx).value()) else {
            self.error = tr("请输入有效的网站地址和账号。");
            return Ok(());
        };
        if form.old.as_ref() != Some(&account) && self.accounts.contains(&account) {
            self.error = tr("该账号已保存，请从列表中编辑。");
            return Ok(());
        }
        let mut password = secret.read(cx).password_value().unwrap_or_default();
        let original;
        if password.is_empty() {
            let Some(old) = &form.old else {
                self.error = tr("请输入密码。");
                return Ok(());
            };
            original = self.vault.read(old)?;
            password = std::str::from_utf8(&original)?;
        }
        self.vault.save(form.old.as_ref(), &account, password)?;
        self.reload();
        Ok(())
    }
}
impl MugiApp {
    pub(crate) fn open_passwords(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        if self.workspace.is_private() {
            return;
        }
        if !matches!(self.panel, Some(Panel::Settings)) {
            self.settings(w, cx);
        }
        self.setup.tab = 4;
        self.setup.passwords = None;
        let space = self.workspace.current.clone();
        let Ok(vault) = Vault::open(&space) else {
            cx.notify();
            return;
        };
        let theme = Theme::for_mode(self.workspace.theme);
        let search = cx.new(|cx| TextInput::new("搜索网站或账号", InputStyle::dialog(&theme), cx));
        cx.subscribe_in(&search, w, |a, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Escape) {
                a.close_panel(cx);
            }
            cx.notify();
        })
        .detach();
        let mut page = PasswordPage {
            clear_web: ClearWeb::Idle,
            vault,
            space,
            tab: self.workspace.layout().active.clone(),
            accounts: vec![],
            access: Access::default(),
            editor: None,
            search,
            error: "",
            copied: None,
        };
        page.reload();
        self.setup.passwords = Some(page);
        cx.notify();
    }
    pub(crate) fn leave_passwords(&mut self) {
        self.setup.passwords = None;
    }
    pub(crate) fn check_password_scope(&mut self) {
        if let Some(p) = &self.setup.passwords
            && (!matches!(self.panel, Some(Panel::Settings))
                || self.setup.tab != 4
                || p.space != self.workspace.current
                || p.tab != self.workspace.layout().active)
        {
            self.leave_passwords();
        }
    }
    pub(crate) fn lock_passwords(&mut self, cx: &mut Context<Self>) {
        if let Some(p) = &mut self.setup.passwords
            && p.access.verified
        {
            p.access = Access::default();
            p.editor = None;
            p.copied = None;
            p.error = "";
            cx.notify();
        }
    }
    fn edit_account(&mut self, old: Option<Account>, w: &mut Window, cx: &mut Context<Self>) {
        let Some(p) = &mut self.setup.passwords else {
            return;
        };
        if p.access.pending.is_some() || (old.is_some() && !p.access.verified) {
            return;
        }
        let t = Theme::for_mode(self.workspace.theme);
        let placeholder = if old.is_some() {
            "新密码，留空以保留原密码"
        } else {
            "密码"
        };
        let fields = [
            cx.new(|cx| TextInput::new("网站，例如 example.com", InputStyle::dialog(&t), cx)),
            cx.new(|cx| TextInput::new("用户名或邮箱", InputStyle::dialog(&t), cx)),
            cx.new(|cx| TextInput::password(placeholder, InputStyle::dialog(&t), cx)),
        ];
        let site = old
            .as_ref()
            .map(|a| a.origin.clone())
            .or_else(|| {
                self.workspace
                    .active_tab()
                    .and_then(|t| Account::origin(t.url()))
            })
            .unwrap_or_default();
        fields[0].update(cx, |i, cx| i.set_value(site.clone(), w, cx));
        if let Some(a) = &old {
            fields[1].update(cx, |i, cx| i.set_value(a.user.clone(), w, cx));
        }
        for (index, input) in fields.iter().enumerate() {
            cx.subscribe_in(input, w, move |a, _, ev: &InputEvent, w, cx| {
                let Some(p) = &mut a.setup.passwords else {
                    return;
                };
                match ev {
                    InputEvent::Escape => {
                        p.reload();
                        w.focus(&a.focus_handle, cx);
                    }
                    InputEvent::Submit(_) if index == 2 => a.save_account(w, cx),
                    InputEvent::Submit(_) => {
                        if let Some(form) = &p.editor {
                            form.fields[index + 1].update(cx, |i, cx| i.focus(w, cx));
                        }
                    }
                    InputEvent::Changed(_) => {
                        p.error = "";
                        if let Some(form) = &mut p.editor {
                            form.confirm = false;
                        }
                    }
                    _ => return,
                }
                cx.notify();
            })
            .detach();
        }
        let focus = if old.is_some() {
            2
        } else {
            usize::from(!site.is_empty())
        };
        fields[focus].update(cx, |i, cx| i.focus(w, cx));
        p.editor = Some(Editor {
            old,
            fields,
            confirm: false,
        });
        if p.clear_web != ClearWeb::Pending {
            p.clear_web = ClearWeb::Idle;
        }
        p.error = "";
        p.copied = None;
    }
    fn save_account(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.check_password_scope();
        if let Some(p) = &mut self.setup.passwords {
            if p.save(cx).is_err() {
                p.error = tr("保存失败。请检查账号是否重复或当前用户能否访问密码库。");
            }
            if p.editor.is_none() {
                p.search.update(cx, |i, cx| i.clear(w, cx));
                w.focus(&self.focus_handle, cx);
            }
        }
    }
    fn delete_account(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.check_password_scope();
        let Some(p) = &mut self.setup.passwords else {
            return;
        };
        if p.access.verified
            && let Some(editor) = &mut p.editor
            && let Some(old) = &editor.old
        {
            if !editor.confirm {
                editor.confirm = true;
                return;
            }
            if p.vault.remove(old).is_ok() {
                p.reload();
                w.focus(&self.focus_handle, cx);
            } else {
                p.error = tr("删除失败，请重试。");
            }
        }
    }
    fn request_account(
        &mut self,
        account: Account,
        edit: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.check_password_scope();
        let Some(p) = &mut self.setup.passwords else {
            return;
        };
        if p.access.pending.is_some() || p.editor.is_some() {
            return;
        }
        p.error = "";
        if p.access.verified {
            self.use_account(account, edit, w, cx);
            return;
        }
        let Ok(handle) = hwnd(w) else {
            p.error = tr("无法打开 Windows 身份验证。");
            return;
        };
        let owner = handle.0 as usize;
        let ticket = Rc::new(());
        p.access.pending = Some(ticket.clone());
        cx.spawn_in(w, async move |weak, cx| {
            let verified = cx
                .background_executor()
                .spawn(async move { vault_windows::verify(owner) })
                .await;
            if verified {
                // Let Windows return activation from the system dialog before checking focus.
                cx.background_executor()
                    .timer(Duration::from_millis(120))
                    .await;
            }
            let _ = weak.update_in(cx, |a, w, cx| {
                a.check_password_scope();
                let Some(p) = &mut a.setup.passwords else {
                    return;
                };
                match p.access.finish(&ticket, verified && w.is_window_active()) {
                    Some(true) => a.use_account(account, edit, w, cx),
                    Some(false) => p.error = tr("未通过 Windows 身份验证，密码仍已锁定。"),
                    None => return,
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn use_account(
        &mut self,
        account: Account,
        edit: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(p) = &mut self.setup.passwords else {
            return;
        };
        if !p.access.verified {
            return;
        }
        if edit {
            self.edit_account(Some(account), w, cx);
            return;
        }
        match p
            .vault
            .read(&account)
            .and_then(|s| vault_windows::copy(hwnd(w)?, std::str::from_utf8(&s)?))
        {
            Ok(seq) => {
                self.password_clipboard = Some(seq);
                p.copied = Some(account.clone());
                cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(1500))
                        .await;
                    let _ = weak.update(cx, |a, cx| {
                        if let Some(p) = &mut a.setup.passwords
                            && p.copied.as_ref() == Some(&account)
                        {
                            p.copied = None;
                            cx.notify();
                        }
                    });
                })
                .detach();
                cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_secs(30))
                        .await;
                    let _ = weak.update(cx, |a, _| {
                        if a.password_clipboard == Some(seq) {
                            a.clear_password_clipboard();
                        }
                    });
                })
                .detach();
            }
            Err(_) => p.error = tr("无法解密或剪贴板正忙，请重试。"),
        }
    }
    pub(crate) fn clear_password_clipboard(&mut self) {
        if let Some(seq) = self.password_clipboard.take() {
            vault_windows::expire(seq);
        }
    }
    pub(crate) fn sync_password_theme(&self, theme: &Theme, cx: &mut Context<Self>) {
        if let Some(p) = &self.setup.passwords {
            p.search.update(cx, |i, cx| i.update_theme(theme, cx));
            if let Some(form) = &p.editor {
                for input in &form.fields {
                    input.update(cx, |i, cx| i.update_theme(theme, cx));
                }
            }
        }
    }
    fn clear_web_logins(&mut self, _: &mut Window, cx: &mut Context<Self>) {
        self.check_password_scope();
        let Some(p) = &mut self.setup.passwords else {
            return;
        };
        if p.clear_web != ClearWeb::Confirm || p.editor.is_some() {
            return;
        }
        let Some(page) = self
            .live
            .values()
            .find(|page| page.space == p.space && !page.failed && page.host.webview().is_some())
        else {
            p.clear_web = ClearWeb::NoPage;
            return;
        };
        let Ok(done) = page.host.clear_web_passwords() else {
            p.clear_web = ClearWeb::Failed;
            return;
        };
        p.clear_web = ClearWeb::Pending;
        let page_id = p.search.entity_id();
        cx.spawn(async move |weak, cx| {
            let success = done.recv().await.unwrap_or(false);
            let _ = weak.update(cx, |a, cx| {
                if let Some(p) = &mut a.setup.passwords
                    && p.search.entity_id() == page_id
                {
                    p.clear_web = if success {
                        ClearWeb::Done
                    } else {
                        ClearWeb::Failed
                    };
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn web_password_settings(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let state = self.setup.passwords.as_ref().map(|p| &p.clear_web);
        if state == Some(&ClearWeb::Confirm) {
            return column()
                .gap(px(5.))
                .child(
                    row()
                        .child(div().flex_1().child(tr("清除本空间全部网页登录密码？")))
                        .child(button(tr("确认清除"), false, t, cx, Self::clear_web_logins))
                        .child(button(tr("取消"), true, t, cx, |a, _, _| {
                            if let Some(p) = &mut a.setup.passwords {
                                p.clear_web = ClearWeb::Idle;
                            }
                        })),
                )
                .child(
                    note(tr("此操作无法撤销。手动密码库和网站登录状态会保留。"), t)
                        .text_color(t.danger),
                );
        }
        let detail = match state {
            Some(ClearWeb::Pending) => tr("正在清除本空间的网页登录密码…"),
            Some(ClearWeb::Done) => tr("已清除本空间的网页登录密码。"),
            Some(ClearWeb::Failed) => tr("清除失败，请检查 WebView2 运行时后重试。"),
            Some(ClearWeb::NoPage) => tr("请先在此空间打开一个网页，再清除网页登录密码。"),
            _ if self.workspace.disable_web_passwords => {
                tr("已关闭保存提示。WebView2 仍会填充本空间已保存的登录信息。")
            }
            _ => tr("WebView2 在此空间保存并自动填充，独立于下方的手动密码库。"),
        };
        let failed = self.live.values().any(|p| {
            p.space == self.workspace.current && !p.failed && p.host.web_passwords_failed()
        });
        column()
            .gap(px(5.))
            .child(
                row()
                    .id("web-passwords")
                    .cursor_pointer()
                    .h(px(33.))
                    .child(ui_icon("icons/ui/globe-2.svg", 18., t.ink))
                    .child(div().flex_1().child(tr("网页登录时询问保存密码")))
                    .child(crate::components::menu_switch(
                        !self.workspace.disable_web_passwords,
                        t,
                    ))
                    .on_click(cx.listener(|a, _, _, cx| {
                        a.workspace.disable_web_passwords ^= true;
                        for page in a
                            .live
                            .values()
                            .filter(|p| p.space == a.workspace.current && !p.failed)
                        {
                            page.host
                                .set_web_passwords(!a.workspace.disable_web_passwords);
                        }
                        cx.notify();
                    })),
            )
            .child(row().child(note(detail, t).flex_1()).when(
                state.is_some() && state != Some(&ClearWeb::Pending),
                |d| {
                    d.child(
                        div()
                            .id("clear-web-logins")
                            .text_size(px(13.))
                            .cursor_pointer()
                            .hover(|d| d.text_color(t.danger))
                            .child(tr("清除…"))
                            .on_click(cx.listener(|a, _, _, cx| {
                                if let Some(p) = &mut a.setup.passwords {
                                    p.clear_web = ClearWeb::Confirm;
                                }
                                cx.notify();
                            })),
                    )
                },
            ))
            .when(failed, |d| {
                d.child(
                    note(
                        tr("WebView2 未能应用此设置，请检查运行时版本或设备策略。"),
                        t,
                    )
                    .text_color(t.danger),
                )
            })
    }
    pub(super) fn passwords_view(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let Some(p) = &self.setup.passwords else {
            return column()
                .child(self.web_password_settings(t, cx))
                .child(note(
                    tr("无法打开当前空间的密码库。请检查本地目录权限。"),
                    t,
                ));
        };
        let mut body = column()
            .when(p.editor.is_none(), |d| {
                d.child(self.web_password_settings(t, cx))
            })
            .child(
                row()
                    .child(ui_icon("icons/ui/key.svg", 18., t.ink))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .font_weight(FontWeight::MEDIUM)
                            .child(trf!(
                                "{}  ·  手动保存 {} 个账号",
                                self.workspace.current_space().name,
                                p.accounts.len()
                            )),
                    )
                    .when(p.access.verified, |d| {
                        d.child(button(tr("锁定"), false, t, cx, |a, _, cx| {
                            a.lock_passwords(cx)
                        }))
                    }),
            );
        if !p.error.is_empty() {
            body = body.child(note(p.error, t).text_color(t.danger));
        }
        if let Some(form) = &p.editor {
            let fields = form.fields.clone();
            body = body.on_key_down(move |event, w, cx| {
                let key = &event.keystroke;
                let mods = &key.modifiers;
                if key.key != "tab" || mods.control || mods.alt || mods.platform {
                    return;
                }
                if let Some(i) = fields
                    .iter()
                    .position(|input| input.focus_handle(cx).is_focused(w))
                {
                    let step = if mods.shift { fields.len() - 1 } else { 1 };
                    w.focus(&fields[(i + step) % fields.len()].focus_handle(cx), cx);
                    cx.stop_propagation();
                }
            });
            let mut actions = row().justify_end();
            if form.old.is_some() {
                actions = actions
                    .child(button(
                        if form.confirm {
                            tr("确认删除")
                        } else {
                            tr("删除")
                        },
                        false,
                        t,
                        cx,
                        Self::delete_account,
                    ))
                    .child(div().flex_1());
            }
            actions = actions
                .child(button(tr("取消"), false, t, cx, |a, w, cx| {
                    if let Some(p) = &mut a.setup.passwords {
                        p.reload();
                    }
                    w.focus(&a.focus_handle, cx);
                }))
                .child(button(tr("保存"), true, t, cx, Self::save_account));
            for (label, input) in [tr("网站"), tr("账号"), tr("密码")]
                .into_iter()
                .zip(&form.fields)
            {
                body = body.child(
                    row()
                        .child(div().w(px(55.)).child(label))
                        .child(input.clone()),
                );
            }
            return body
                .child(note(
                    if form.confirm {
                        tr("将从当前空间永久删除这条密码。")
                    } else {
                        tr("密码仅保存在本机，使用当前 Windows 用户的密钥加密。")
                    },
                    t,
                ))
                .child(actions);
        }
        let message = if p.access.pending.is_some() {
            tr("正在等待 Windows 身份验证…")
        } else if p.access.verified {
            tr("离开此页或切换窗口后自动锁定。复制的密码将在 30 秒后清除。")
        } else {
            tr("复制或编辑前需通过 Windows Hello 或 Windows 密码验证。")
        };
        body = body
            .child(note(message, t))
            .child(row().child(p.search.clone()).child(button(
                tr("添加密码"),
                true,
                t,
                cx,
                |a, w, cx| a.edit_account(None, w, cx),
            )));
        let query = p.search.read(cx).value().trim().to_lowercase();
        let mut list = column()
            .gap_0()
            .bg(t.frame)
            .rounded(px(10.))
            .id("password-list")
            .h(px(154.))
            .flex_none()
            .overflow_y_scroll();
        let mut count = 0;
        for (i, account) in p.accounts.iter().enumerate() {
            if !query.is_empty()
                && !account.origin.to_lowercase().contains(&query)
                && !account.user.to_lowercase().contains(&query)
            {
                continue;
            }
            let (copy, edit) = (account.clone(), account.clone());
            let copied = p.copied.as_ref() == Some(account);
            list = list.child(
                row()
                    .id(("account", i))
                    .h(px(58.))
                    .flex_none()
                    .px(px(12.))
                    .border_b_1()
                    .border_color(t.hover)
                    .child(ui_icon("icons/ui/globe-2.svg", 18., t.muted))
                    .child(
                        column()
                            .gap(px(1.))
                            .flex_1()
                            .min_w_0()
                            .child(div().truncate().child(account.origin.clone()))
                            .child(note(account.user.clone(), t).truncate()),
                    )
                    .child(
                        row()
                            .id("copy-password")
                            .rounded(px(8.))
                            .h(px(35.))
                            .w(px(40.))
                            .justify_center()
                            .bg(t.hover)
                            .cursor_pointer()
                            .active(|d| d.opacity(0.65))
                            .child(ui_icon(
                                if copied {
                                    "icons/ui/check.svg"
                                } else {
                                    "icons/ui/copy.svg"
                                },
                                16.,
                                t.ink,
                            ))
                            .on_click(cx.listener(move |a, _, w, cx| {
                                a.request_account(copy.clone(), false, w, cx);
                                cx.notify();
                            })),
                    )
                    .child(button(tr("编辑"), false, t, cx, move |a, w, cx| {
                        a.request_account(edit.clone(), true, w, cx)
                    })),
            );
            count += 1;
        }
        if count == 0 {
            list = list.child(
                column()
                    .h(px(154.))
                    .items_center()
                    .justify_center()
                    .child(ui_icon("icons/ui/key.svg", 26., t.muted))
                    .child(note(
                        if query.is_empty() {
                            tr("此空间还没有手动保存的密码")
                        } else {
                            tr("没有匹配的网站或账号")
                        },
                        t,
                    )),
            );
        }
        body.child(list)
    }
}
#[test]
fn verification_expires_when_page_changes() {
    let ticket = Rc::new(());
    let mut first = Access {
        pending: Some(ticket.clone()),
        verified: false,
    };
    assert_eq!(first.finish(&ticket, false), Some(false));
    assert_eq!(first.finish(&ticket, true), None);
    assert!(!first.verified);
    let second = Rc::new(());
    let mut page = Access {
        pending: Some(second.clone()),
        verified: false,
    };
    assert_eq!(page.finish(&ticket, true), None);
    assert_eq!(page.finish(&second, true), Some(true));
    assert!(page.verified);
    assert!(!Access::default().verified);
}
