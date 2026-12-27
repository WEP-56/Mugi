use super::*;
use crate::i18n::tr;
use crate::search::Custom;

pub(super) struct Editor {
    old: Option<Custom>,
    fields: [Entity<TextInput>; 3],
    error: &'static str,
    confirm: bool,
}

impl MugiApp {
    fn edit_search(&mut self, old: Option<Custom>, w: &mut Window, cx: &mut Context<Self>) {
        let t = Theme::for_mode(self.workspace.theme);
        let fields = [
            "网站名称",
            "快捷指令，例如 gh",
            "https://example.org/search?q=%s",
        ]
        .map(|label| cx.new(|cx| TextInput::new(label, InputStyle::dialog(&t), cx)));
        if let Some(s) = &old {
            for (field, value) in fields.iter().zip([&s.name, &s.key, &s.template]) {
                field.update(cx, |i, cx| i.set_value(value.clone(), w, cx));
            }
        }
        for (index, input) in fields.iter().enumerate() {
            cx.subscribe_in(input, w, move |app, _, ev: &InputEvent, w, cx| {
                let Some(editor) = &mut app.setup.search_editor else {
                    return;
                };
                match ev {
                    InputEvent::Submit(_) if index == 2 => app.save_search(w, cx),
                    InputEvent::Submit(_) => {
                        w.focus(&editor.fields[index + 1].focus_handle(cx), cx)
                    }
                    InputEvent::Changed(_) => {
                        editor.error = "";
                        editor.confirm = false;
                    }
                    InputEvent::Escape => {
                        app.setup.search_editor = None;
                        w.focus(&app.focus_handle, cx);
                    }
                    _ => return,
                }
                cx.notify();
            })
            .detach();
        }
        w.focus(&fields[0].focus_handle(cx), cx);
        self.setup.search_editor = Some(Editor {
            old,
            fields,
            error: "",
            confirm: false,
        });
        cx.notify();
    }

    fn save_search(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(form) = &mut self.setup.search_editor else {
            return;
        };
        let [name, key, template] = form
            .fields
            .each_ref()
            .map(|i| i.read(cx).value().trim().to_string());
        let site = Custom {
            name,
            key: key.trim_start_matches(['@', '＠']).to_ascii_lowercase(),
            template,
        };
        if let Err(error) = self
            .workspace
            .preferences
            .save_site(form.old.as_ref(), site)
        {
            form.error = error;
        } else {
            self.setup.search_editor = None;
            w.focus(&self.focus_handle, cx);
        }
        cx.notify();
    }

    pub(super) fn custom_search(&self, t: &Theme, cx: &mut Context<Self>) -> Div {
        let mut body = column().gap(px(6.));
        if let Some(form) = &self.setup.search_editor {
            let fields = form.fields.clone();
            body = body.on_key_down(move |e, w, cx| {
                let k = &e.keystroke;
                if k.key == "tab"
                    && !k.modifiers.alt
                    && !k.modifiers.control
                    && !k.modifiers.platform
                    && let Some(i) = fields.iter().position(|f| f.focus_handle(cx).is_focused(w))
                {
                    w.focus(
                        &fields[(i + if k.modifiers.shift { 2 } else { 1 }) % 3].focus_handle(cx),
                        cx,
                    );
                    cx.stop_propagation();
                }
            });
            for (label, field) in [tr("名称"), tr("指令 @"), tr("网址模板")]
                .into_iter()
                .zip(&form.fields)
            {
                body = body.child(
                    row()
                        .child(div().w(px(70.)).child(label))
                        .child(field.clone()),
                );
            }
            body = body.child(note(
                tr("用 %s 表示搜索词，可放在网址路径或查询参数中。"),
                t,
            ));
            if !form.error.is_empty() {
                body = body.child(note(form.error, t).text_color(t.danger));
            }
            let mut actions = row().justify_end();
            if let Some(site) = form.old.clone() {
                actions = actions.child(button(
                    if form.confirm {
                        tr("确认删除")
                    } else {
                        tr("删除")
                    },
                    false,
                    t,
                    cx,
                    move |a, w, cx| {
                        let Some(editor) = &mut a.setup.search_editor else {
                            return;
                        };
                        if !editor.confirm {
                            editor.confirm = true;
                            return;
                        }
                        let prefs = &mut a.workspace.preferences;
                        prefs.custom_sites.retain(|s| s != &site);
                        if prefs.custom_default == site.key {
                            prefs.custom_default.clear();
                        }
                        a.setup.search_editor = None;
                        w.focus(&a.focus_handle, cx);
                    },
                ));
            }
            return body.child(
                actions
                    .child(button(tr("取消"), false, t, cx, |a, w, cx| {
                        a.setup.search_editor = None;
                        w.focus(&a.focus_handle, cx);
                    }))
                    .child(button(tr("保存"), true, t, cx, Self::save_search)),
            );
        }
        body = body.child(line(tr("自定义搜索")).child(button(
            tr("添加网站"),
            false,
            t,
            cx,
            |a, w, cx| a.edit_search(None, w, cx),
        )));
        let prefs = &self.workspace.preferences;
        for (i, site) in prefs.custom_sites.iter().enumerate() {
            let selected = prefs.custom_default == site.key;
            let key = site.key.clone();
            let saved = site.clone();
            let logo = if let Some(icon) = self.workspace.icons.get(&site.template) {
                img(icon).size(px(16.)).into_any_element()
            } else {
                crate::components::site_mark(crate::sites::icon_for(&site.template), 16., t.ink)
                    .into_any_element()
            };
            body = body.child(
                row()
                    .id(("custom-search", i))
                    .child(logo)
                    .child(div().flex_1().min_w_0().truncate().child(site.name.clone()))
                    .child(note(format!("@{}", site.key), t))
                    .child(button(
                        if selected {
                            tr("默认")
                        } else {
                            tr("设为默认")
                        },
                        selected,
                        t,
                        cx,
                        move |a, _, _| a.workspace.preferences.custom_default = key.clone(),
                    ))
                    .child(button(tr("编辑"), false, t, cx, move |a, w, cx| {
                        a.edit_search(Some(saved.clone()), w, cx)
                    })),
            );
        }
        body
    }
}
