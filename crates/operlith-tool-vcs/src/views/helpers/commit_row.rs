//! History 列表单行渲染（IDEA Git 风格）

use gpui_kit::component::{
    ActiveTheme, h_flex,
    menu::{ContextMenuExt as _, PopupMenu},
};
use gpui_kit::{
    AnyElement, ClickEvent, Context, InteractiveElement, IntoElement, ParentElement, SharedString,
    StatefulInteractiveElement, Styled, div, px,
};
use operlith_domain::entities::{Commit, MAX_GIT_NAME_ARG_BYTES, ResetKind};

use super::super::commit_graph::{CommitGraphRow, lane_color, render_lane_gutter};
use super::super::vcs_view::VcsView;
use super::{BranchOp, TagOp, stable_path_element_id};

const MAX_VISIBLE_REF_CHIPS: usize = 8;

/// History 单行：lane gutter + subject + refs + author + date + hash。左键打开详情，右键菜单
#[allow(clippy::too_many_arguments)]
pub(in crate::views) fn render_commit_row(
    c: &Commit,
    graph: &CommitGraphRow,
    mono: SharedString,
    fg: gpui_kit::Hsla,
    muted_fg: gpui_kit::Hsla,
    accent: gpui_kit::Hsla,
    warning: gpui_kit::Hsla,
    success: gpui_kit::Hsla,
    info: gpui_kit::Hsla,
    selected: bool,
    cx: &mut Context<VcsView>,
) -> AnyElement {
    let time_str = relative_time(&c.author.timestamp);
    let author_short = super::super::inline_text_preview(&c.author.name, 20);
    let dot_color = lane_color(usize::from(graph.lane));
    let hover_bg = cx.theme().muted;
    let mut sel_bg = accent;
    sel_bg.a = 0.12;

    let entity = cx.entity().clone();
    let cid = c.id.0.clone();

    let mut refs_row = h_flex()
        .gap(px(4.0))
        .flex_shrink_1()
        .min_w_0()
        .overflow_hidden();
    for r in c.refs.iter().take(MAX_VISIBLE_REF_CHIPS) {
        refs_row = refs_row.child(ref_chip(r, accent, warning, success, info));
    }
    if c.refs.len() > MAX_VISIBLE_REF_CHIPS {
        refs_row = refs_row.child(ref_chip(
            &format!("… +{}", c.refs.len() - MAX_VISIBLE_REF_CHIPS),
            accent,
            warning,
            success,
            info,
        ));
    }

    let row_id = stable_path_element_id("commit-row", &cid);
    let row_selector = row_id.to_string();

    let cid_click = cid.clone();
    let on_click_handler = cx.listener(move |this, _: &ClickEvent, _, cx| {
        this.load_commit_detail(cid_click.clone(), cx);
    });

    let mut row = h_flex()
        .id(row_id)
        .debug_selector(move || row_selector.clone())
        .w_full()
        .py(px(2.0))
        .items_center()
        .gap(px(0.0))
        .cursor_pointer()
        .hover(move |s| s.bg(hover_bg))
        .on_click(on_click_handler)
        .child(render_lane_gutter(graph))
        .child(
            h_flex()
                .flex_1()
                .min_w_0()
                .gap(px(6.0))
                .px(px(8.0))
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .text_sm()
                        .text_color(fg)
                        .overflow_hidden()
                        .text_ellipsis()
                        .child(super::super::inline_text_preview(&c.subject, 240)),
                )
                .child(refs_row),
        )
        .child(
            div()
                .flex_shrink_1()
                .min_w_0()
                .w(px(140.0))
                .px(px(6.0))
                .text_xs()
                .text_color(muted_fg)
                .overflow_hidden()
                .text_ellipsis()
                .child(author_short),
        )
        .child(
            div()
                .flex_shrink_1()
                .min_w_0()
                .w(px(96.0))
                .px(px(6.0))
                .text_xs()
                .text_color(muted_fg)
                .child(time_str),
        )
        .child(
            div()
                .flex_shrink_1()
                .min_w_0()
                .w(px(70.0))
                .px(px(6.0))
                .text_xs()
                .font_family(mono.clone())
                .text_color({
                    let mut col = dot_color;
                    col.a = 0.85;
                    col
                })
                .child(c.id.short().to_string()),
        );

    if selected {
        row = row.bg(sel_bg);
    }

    row.context_menu({
        let entity = entity.clone();
        let cid = cid.clone();
        move |menu: PopupMenu, _, _| {
            let (e1, c1) = (entity.clone(), cid.clone());
            let (e_checkout, c_checkout) = (entity.clone(), cid.clone());
            let (e2, c2) = (entity.clone(), cid.clone());
            let (e3, c3) = (entity.clone(), cid.clone());
            let (e_sha, c_sha) = (entity.clone(), cid.clone());
            let (e_msg, c_msg) = (entity.clone(), cid.clone());
            let (e_compare, c_compare) = (entity.clone(), cid.clone());
            let (e_branch, c_branch) = (entity.clone(), cid.clone());
            let (e_tag, c_tag) = (entity.clone(), cid.clone());
            menu.item(operlith_ui::menu_item("复制哈希").on_click(move |_, _, app| {
                app.write_to_clipboard(gpui_kit::ClipboardItem::new_string(c_sha.clone()));
                e_sha.update(app, |this, cx| this.notify_success("已复制完整 SHA", cx));
            }))
            .item(operlith_ui::menu_item("复制说明").on_click(move |_, _, app| {
                e_msg.update(app, |this, cx| {
                    this.copy_commit_message(c_msg.clone(), cx);
                });
            }))
            .separator()
            .item(
                operlith_ui::menu_item("与当前版本比较").on_click(move |_, _, app| {
                    let short: String = c_compare.chars().take(7).collect();
                    e_compare.update(app, |this, cx| {
                        this.open_compare(format!("commit {short}"), c_compare.clone(), cx);
                    });
                }),
            )
            .item(operlith_ui::menu_item("Cherry-pick").on_click(move |_, window, app| {
                use crate::views::confirm_dialogs::open_confirm_dialog;
                let short: String = c1.chars().take(7).collect();
                let c = c1.clone();
                open_confirm_dialog(
                    e1.clone(),
                    "Cherry-pick 此提交？",
                    format!("将把「{short}」应用到当前分支；冲突时需处理后继续。"),
                    "Cherry-pick",
                    false,
                    move |this, cx| this.run_cherry_pick(c, cx),
                    window,
                    app,
                );
            }))
            .item(
                operlith_ui::menu_item("Checkout 到此 commit").on_click(move |_, window, app| {
                    e_checkout.update(app, |this, cx| {
                        this.confirm_checkout_target(c_checkout.clone(), window, cx);
                    });
                }),
            )
            .item(
                operlith_ui::menu_item("新建分支（基于此 commit）").on_click(move |_, window, app| {
                    let short: String = c_branch.chars().take(7).collect();
                    let target = c_branch.clone();
                    let branch_view = e_branch.clone();
                    operlith_ui::open_bounded_prompt(
                        "从 commit 新建分支",
                        format!(
                            "输入分支名，将基于「{short}」创建并切换到新分支。"
                        ),
                        "",
                        "创建并切换",
                        MAX_GIT_NAME_ARG_BYTES,
                        move |name, _, app| {
                            branch_view.update(app, |this, cx| {
                                this.run_branch_op(BranchOp::Create(name, Some(target.clone())), cx);
                            });
                        },
                        window,
                        app,
                    );
                }),
            )
            .item(
                operlith_ui::menu_item("新建 Tag（基于此 commit）").on_click(move |_, window, app| {
                    let short: String = c_tag.chars().take(7).collect();
                    let target = c_tag.clone();
                    let tag_view = e_tag.clone();
                    operlith_ui::open_bounded_prompt(
                        "从 commit 新建 Tag",
                        format!("输入 Tag 名，将指向「{short}」。"),
                        "",
                        "创建",
                        MAX_GIT_NAME_ARG_BYTES,
                        move |name, _, app| {
                            tag_view.update(app, |this, cx| {
                                this.run_tag_op(TagOp::Create {
                                    name,
                                    message: None,
                                    target: Some(target.clone()),
                                }, cx);
                            });
                        },
                        window,
                        app,
                    );
                }),
            )
            .separator()
            .item(
                operlith_ui::menu_item("撤销提交").on_click(move |_, window, app| {
                    use crate::views::confirm_dialogs::open_confirm_dialog;
                    let short: String = c2.chars().take(7).collect();
                    let c = c2.clone();
                    open_confirm_dialog(
                        e2.clone(),
                        "撤销此提交？",
                        format!(
                            "将新建反向提交撤销「{short}」，不改写历史；冲突时需处理后继续。"
                        ),
                        "撤销",
                        false,
                        move |this, cx| this.run_revert(c, cx),
                        window,
                        app,
                    );
                }),
            )
            .item(
                operlith_ui::menu_item("混合重置").on_click(move |_, window, app| {
                    use crate::views::confirm_dialogs::open_confirm_dialog;
                    let short: String = c3.chars().take(7).collect();
                    let c = c3.clone();
                    open_confirm_dialog(
                        e3.clone(),
                        "混合重置？",
                        format!(
                            "HEAD 将移至「{short}」；之后提交可从 reflog 找回，改动回到未暂存状态，工作区文件保留。"
                        ),
                        "重置",
                        false,
                        move |this, cx| this.run_reset(c, ResetKind::Mixed, cx),
                        window,
                        app,
                    );
                }),
            )
        }
    })
    .into_any_element()
}

/// 把 chrono::DateTime 渲染成「3 天前 / 2 小时前 / 刚刚」相对时间
fn relative_time(ts: &chrono::DateTime<chrono::Utc>) -> String {
    let now = chrono::Utc::now();
    let secs = (now - *ts).num_seconds();
    if secs < 60 {
        return "刚刚".into();
    }
    if secs < 3600 {
        return format!("{} 分钟前", secs / 60);
    }
    if secs < 86400 {
        return format!("{} 小时前", secs / 3600);
    }
    if secs < 86400 * 30 {
        return format!("{} 天前", secs / 86400);
    }
    if secs < 86400 * 365 {
        return format!("{} 个月前", secs / (86400 * 30));
    }
    ts.format("%Y-%m-%d").to_string()
}

/// commit refs 标签：根据 ref 名前缀决定颜色（HEAD / origin/* / tag: *）
fn ref_chip_tone(
    name: &str,
    accent: gpui_kit::Hsla,
    warning: gpui_kit::Hsla,
    success: gpui_kit::Hsla,
    info: gpui_kit::Hsla,
) -> gpui_kit::Hsla {
    // tag 名习惯以 "tag: " 前缀（git log --decorate）
    if name.starts_with("tag: ") {
        warning
    } else if name.starts_with("HEAD") {
        success
    } else if name.contains('/') {
        // remote-tracking：origin/main 等
        info
    } else {
        accent
    }
}

fn ref_chip(
    name: &str,
    accent: gpui_kit::Hsla,
    warning: gpui_kit::Hsla,
    success: gpui_kit::Hsla,
    info: gpui_kit::Hsla,
) -> AnyElement {
    let tone = ref_chip_tone(name, accent, warning, success, info);
    let label = name.strip_prefix("tag: ").unwrap_or(name);
    let mut bg = tone;
    bg.a = 0.16;
    div()
        .px(px(6.0))
        .py(px(1.0))
        .rounded(px(4.0))
        .bg(bg)
        .text_xs()
        .font_weight(gpui_kit::FontWeight::SEMIBOLD)
        .text_color(tone)
        .child(super::super::inline_text_preview(label, 80))
        .into_any_element()
}

#[cfg(test)]
mod tests {
    use super::ref_chip_tone;

    #[test]
    fn ref_chip_tones_follow_theme_semantic_colors() {
        let accent = gpui_kit::hsla(0.11, 0.61, 0.51, 1.0);
        let warning = gpui_kit::hsla(0.22, 0.62, 0.52, 1.0);
        let success = gpui_kit::hsla(0.33, 0.63, 0.53, 1.0);
        let info = gpui_kit::hsla(0.44, 0.64, 0.54, 1.0);

        assert_eq!(
            ref_chip_tone("tag: v1.0", accent, warning, success, info),
            warning
        );
        assert_eq!(
            ref_chip_tone("HEAD -> main", accent, warning, success, info),
            success
        );
        assert_eq!(
            ref_chip_tone("origin/main", accent, warning, success, info),
            info
        );
        assert_eq!(
            ref_chip_tone("feature/ui", accent, warning, success, info),
            info
        );
        assert_eq!(
            ref_chip_tone("main", accent, warning, success, info),
            accent
        );
        assert_eq!(
            ref_chip_tone("…另有 2 个引用已省略", accent, warning, success, info),
            accent
        );
    }
}
