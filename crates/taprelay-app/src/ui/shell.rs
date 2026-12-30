use crate::presenter::action::Action;
use nsh_core::{AuxClickButton, AuxClickEvent, prelude::*};
use taprelay_ui::{
    Button, IconName, Palette, RADIUS_MD_PT, SegmentOption, SegmentedControl, TooltipGroup,
    adaptive_color, app_icon, icon, shell_nav_active_bg, shell_nav_hover_bg, shell_surface,
    taprelay_scrollbar_theme,
    typography::{BODY, CONTROL_LINE_HEIGHT, CONTROL_SMALL, TITLE_COMPACT},
};

use super::{
    context::{Editor, UiCommand, UiContext},
    dialogs, pages, toasts,
};

pub const CHROME_SIZE_REMS: f32 = 2.75;
const SIDEBAR_PADDING_REMS: f32 = 0.375;
const SIDEBAR_COLLAPSED_REMS: f32 = CHROME_SIZE_REMS;
const SIDEBAR_EXPANDED_REMS: f32 = 12.0;
const SIDEBAR_ITEM_SIZE_REMS: f32 = CHROME_SIZE_REMS - SIDEBAR_PADDING_REMS * 2.0;
const SIDEBAR_ICON_INSET_REMS: f32 = (SIDEBAR_ITEM_SIZE_REMS - 1.0) / 2.0;

const TITLES: [&str; 5] = [
    "nav.overview",
    "nav.bindings",
    "nav.receiver",
    "nav.settings",
    "nav.groups",
];

pub fn render_shell(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let mica_active = ctx.mica_active;
    let viewport_width = ctx.viewport_width;

    let is_main_mode = computed(move || ui.with(|u| u.mode == 2));
    let escape_editor = computed({
        let rec = ctx.recording;
        let dlg = ctx.active_dialog;
        move || {
            if rec.get() || dlg.get() != 0 {
                return None;
            }
            ui.with(|u| Editor::visible(u).filter(|_| !u.mapping.saving))
        }
    });

    let escape_listener = when(move || escape_editor.get().is_some(), {
        let ctx = ctx.clone();
        move || {
            let ctx = ctx.clone();
            on_key_with(
                "escape",
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..KeyOptions::default()
                },
                move |_| {
                    if let Some(Editor::Mapping) = escape_editor.get_untracked() {
                        ctx.dispatch(UiCommand::Mapping("back", String::new()));
                    }
                },
            );
            view().hidden()
        }
    });

    let history_listener = when(is_main_mode, {
        let ctx = ctx.clone();
        move || {
            let back_ctx = ctx.clone();
            let fwd_ctx = ctx.clone();
            let (back_key, fwd_key) = if cfg!(target_os = "macos") {
                ("cmd+[", "cmd+]")
            } else {
                ("alt+left", "alt+right")
            };
            on_key_with(
                back_key,
                KeyOptions {
                    when: nsh_core::keymap::When::NotEditing,
                    ..KeyOptions::default()
                },
                move |_| back_ctx.dispatch(UiCommand::NavigateBack),
            );
            on_key_with(
                fwd_key,
                KeyOptions {
                    when: nsh_core::keymap::When::NotEditing,
                    ..KeyOptions::default()
                },
                move |_| fwd_ctx.dispatch(UiCommand::NavigateForward),
            );
            view().hidden()
        }
    });

    let nav_ctx = ctx.clone();
    let header_ctx = ctx.clone();

    let content = view()
        .h_full()
        .flex_1()
        .min_w(px(0.0))
        .min_h(px(0.0))
        .bg(move || nsh_base::theme().background)
        .style_when(
            move || is_main_mode.get(),
            |s| {
                s.border_l_1()
                    .border_color(adaptive_color(Palette::divider))
            },
        )
        .style_when(
            move || !is_main_mode.get(),
            |s| {
                s.border_t_1()
                    .border_color(adaptive_color(Palette::divider))
            },
        )
        .child(when(is_main_mode, move || render_page_header(&header_ctx)))
        .child(pages::render_active_page(ctx));

    let workspace = view()
        .test_id("workspace")
        .flex_row()
        .items_stretch()
        .flex_1()
        .min_h(px(0.0))
        .child(when(is_main_mode, move || render_navigation(&nav_ctx)))
        .child(content);

    view()
        .test_id("taprelay")
        .w_full()
        .h_full()
        .flex_1()
        .relative()
        .items_stretch()
        .bg(move || shell_surface(mica_active.get()))
        .text_size(BODY)
        .text_color(adaptive_color(|p| p.foreground))
        .on_layout(move |bounds: &Bounds<Points>| {
            if bounds.size.width.0 > 0.0 {
                viewport_width.set(bounds.size.width.0);
            }
        })
        .on_aux_click({
            let ctx = ctx.clone();
            move |ev: &AuxClickEvent| match ev.button {
                AuxClickButton::Back => ctx.dispatch(UiCommand::NavigateBack),
                AuxClickButton::Forward => ctx.dispatch(UiCommand::NavigateForward),
                _ => {}
            }
        })
        .child(escape_listener)
        .child(history_listener)
        .child(when(
            move || !is_main_mode.get(),
            render_standalone_title_bar,
        ))
        .child(workspace)
        .child(dialogs::render_active_dialog(ctx))
        .child(toasts::render_toast_host(ctx))
        .into_element()
}

fn render_standalone_title_bar() -> AnyElement {
    let mut brand = view()
        .test_id("titlebar-brand")
        .flex_row()
        .items_center()
        .flex_shrink(0.0);

    if !cfg!(target_os = "macos") {
        brand = brand.child(
            view()
                .flex_row()
                .items_center()
                .gap(rems(0.5))
                .pl(rems(0.75))
                .child(app_icon(18.0).test_id("titlebar-icon"))
                .child(
                    text("TapRelay")
                        .test_id("titlebar-title")
                        .text_size(TITLE_COMPACT)
                        .font_weight(FontWeight::SEMIBOLD)
                        .text_color(adaptive_color(|p| p.foreground)),
                ),
        );
    }

    #[cfg(not(windows))]
    {
        nsh_base::title_bar()
            .test_id("title-bar")
            .w_full()
            .h(rems(CHROME_SIZE_REMS))
            .child(brand)
            .into_element()
    }

    #[cfg(windows)]
    {
        view()
            .test_id("title-bar")
            .w_full()
            .h(rems(CHROME_SIZE_REMS))
            .flex_shrink(0.0)
            .flex_row()
            .items_center()
            .child(
                view()
                    .flex_1()
                    .h_full()
                    .flex_row()
                    .items_center()
                    .window_drag(true)
                    .child(brand),
            )
            .child(render_windows_caption_buttons())
            .into_element()
    }
}

#[cfg(windows)]
fn render_windows_caption_buttons() -> AnyElement {
    use nsh_core::{
        desktop::{WindowControl, WindowMode},
        element::desktop::current_window,
    };

    let win = current_window();
    let is_maximized =
        computed(move || win.state().is_some_and(|s| s.mode == WindowMode::Maximized));

    let caption_button =
        |id: &'static str, label: &'static str, ic: IconName, ctrl: WindowControl, close: bool| {
            view()
                .test_id(id)
                .role(AccessibilityRole::Button)
                .label(label)
                .w(rems(3.0))
                .h_full()
                .flex_shrink(0.0)
                .flex_row()
                .items_center()
                .justify_center()
                .window_drag(false)
                .window_control(ctrl)
                .text_color(adaptive_color(|p| p.foreground))
                .transition_colors()
                .duration(100.0)
                .hover(move |s| {
                    if close {
                        s.bg(adaptive_color(|p| p.danger))
                            .text_color(adaptive_color(|p| p.danger_foreground))
                    } else {
                        s.bg(adaptive_color(|p| p.secondary_hover))
                            .text_color(adaptive_color(|p| p.secondary_foreground))
                    }
                })
                .active(move |s| {
                    if close {
                        s.bg(adaptive_color(|p| p.danger_active))
                            .text_color(adaptive_color(|p| p.danger_foreground))
                    } else {
                        s.bg(adaptive_color(|p| p.secondary_active))
                            .text_color(adaptive_color(|p| p.secondary_foreground))
                    }
                })
                .child(icon(ic).size(rems(0.75)))
        };

    let max_restore = dynamic(move || {
        let maximized = is_maximized.get();
        untracked(move || {
            if maximized {
                caption_button(
                    "restore",
                    "Restore",
                    IconName::WindowRestore,
                    WindowControl::Maximize,
                    false,
                )
                .into_element()
            } else {
                caption_button(
                    "maximize",
                    "Maximize",
                    IconName::WindowMaximize,
                    WindowControl::Maximize,
                    false,
                )
                .into_element()
            }
        })
    });

    view()
        .test_id("window-controls")
        .h_full()
        .flex_shrink(0.0)
        .flex_row()
        .items_center()
        .window_drag(false)
        .child(caption_button(
            "minimize",
            "Minimize",
            IconName::WindowMinimize,
            WindowControl::Minimize,
            false,
        ))
        .child(max_restore)
        .child(caption_button(
            "close",
            "Close",
            IconName::WindowClose,
            WindowControl::Close,
            true,
        ))
        .into_element()
}

fn make_collapse_button(ctx: &UiContext) -> Button {
    let ctx_lbl = ctx.clone();
    let ctx_press = ctx.clone();
    let collapsed = ctx.sidebar_collapsed;
    Button::ghost()
        .small()
        .test_id("collapse")
        .with_style(|b| {
            b.size(rems(SIDEBAR_ITEM_SIZE_REMS))
                .px(px(0.0))
                .py(px(0.0))
                .rounded(px(RADIUS_MD_PT))
        })
        .child(dynamic(move || {
            let name = if collapsed.get() {
                IconName::PanelLeftOpen
            } else {
                IconName::PanelLeftClose
            };
            icon(name)
                .size(rems(1.0))
                .color(adaptive_color(|p| p.muted_foreground))
        }))
        .optional_accessibility_label(move || {
            Some(SharedString::from(ctx_lbl.tr(if collapsed.get() {
                "nav.expand"
            } else {
                "nav.collapse"
            })))
        })
        .on_press(move || ctx_press.dispatch(UiCommand::ToggleSidebar))
}

fn render_navigation(ctx: &UiContext) -> AnyElement {
    let nav_ref = element_ref();
    ctx.register_element("navigation", nav_ref);

    let collapsed = ctx.sidebar_collapsed;
    let ui = ctx.ui;
    let active_page = computed(move || ui.with(|u| u.page));
    let locale = computed(move || ui.with(|u| u.locale.clone()));

    let nav_state = computed(move || (locale.get(), collapsed.get()));
    let tips = TooltipGroup::column();

    #[cfg(windows)]
    let sidebar_header = view()
        .w_full()
        .h(rems(CHROME_SIZE_REMS))
        .flex_shrink(0.0)
        .px(rems(SIDEBAR_PADDING_REMS))
        .flex_row()
        .items_center()
        .window_drag(true)
        .child(
            view()
                .flex_shrink(0.0)
                .window_drag(false)
                .child(make_collapse_button(ctx)),
        );

    #[cfg(not(windows))]
    let sidebar_header = {
        let ctx_header = ctx.clone();
        dynamic(move || {
            let (_loc, is_collapsed) = nav_state.get();
            let ctx_btn = ctx_header.clone();
            untracked(move || {
                if is_collapsed {
                    let collapse_btn = make_collapse_button(&ctx_btn);
                    view()
                        .w_full()
                        .flex_shrink(0.0)
                        .child(
                            view()
                                .w_full()
                                .h(rems(CHROME_SIZE_REMS))
                                .flex_shrink(0.0)
                                .window_drag(true),
                        )
                        .child(
                            view()
                                .w_full()
                                .px(rems(SIDEBAR_PADDING_REMS))
                                .pt(rems(0.5))
                                .child(collapse_btn),
                        )
                        .into_element()
                } else {
                    let collapse_btn = make_collapse_button(&ctx_btn);
                    nsh_base::title_bar()
                        .w_full()
                        .h(rems(CHROME_SIZE_REMS))
                        .px(rems(SIDEBAR_PADDING_REMS))
                        .child(view().flex_1())
                        .child(
                            view()
                                .flex_shrink(0.0)
                                .window_drag(false)
                                .child(collapse_btn),
                        )
                        .into_element()
                }
            })
        })
    };

    let make_item = {
        let ctx = ctx.clone();
        move |test_id: &'static str, page: usize, icon_name: IconName| -> AnyElement {
            let ctx = ctx.clone();
            let selected = computed(move || active_page.get() == page as i32);
            dynamic(move || {
                let (_loc, is_collapsed) = nav_state.get();
                let ctx_press = ctx.clone();
                let label_str = SharedString::from(untracked(|| ctx.tr(TITLES[page])));
                let icon_ink = move || {
                    adaptive_color(|p| {
                        if selected.get() {
                            p.primary
                        } else {
                            p.muted_foreground
                        }
                    })
                };
                let label_ink = move || {
                    adaptive_color(|p| {
                        if selected.get() {
                            p.foreground
                        } else {
                            p.muted_foreground
                        }
                    })
                };
                untracked(move || {
                    let mut btn = Button::ghost()
                        .test_id(test_id)
                        .accessibility_label(label_str.clone())
                        .full_width()
                        .selected(selected)
                        .toggled(move || Some(selected.get()))
                        .on_press(move || {
                            ctx_press.dispatch(UiCommand::App(Action::Navigate, page.to_string()))
                        })
                        .with_style(move |b| {
                            b.h(rems(SIDEBAR_ITEM_SIZE_REMS))
                                .gap(rems(0.625))
                                .rounded(px(RADIUS_MD_PT))
                                .bg(move || {
                                    if selected.get() {
                                        shell_nav_active_bg()
                                    } else {
                                        AdaptiveColor::TRANSPARENT
                                    }
                                })
                                .hover(|s| s.bg(shell_nav_hover_bg()))
                                .active(|s| s.bg(shell_nav_active_bg()))
                                .when(is_collapsed, |b| b.px(px(0.0)).justify_center())
                                .when(!is_collapsed, |b| {
                                    b.px(rems(SIDEBAR_ICON_INSET_REMS)).justify_start()
                                })
                        });

                    btn = if page == 3 {
                        btn.tooltip(label_str.clone())
                    } else {
                        btn.grouped_tooltip(tips, label_str.clone())
                    };
                    btn = btn.child(icon(icon_name).size(rems(1.0)).color(icon_ink));
                    if !is_collapsed {
                        btn = btn.child(
                            text(label_str)
                                .flex_1()
                                .text_size(CONTROL_SMALL)
                                .line_height(CONTROL_LINE_HEIGHT)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(label_ink)
                                .truncate(),
                        );
                    }

                    btn.into_element()
                })
            })
            .into_element()
        }
    };

    let menu_list = view()
        .w_full()
        .gap(rems(0.25))
        .child(make_item("0-0", 0, IconName::LayoutDashboard))
        .child(make_item("0-1", 1, IconName::Keyboard))
        .child(make_item("0-2", 4, IconName::Folder))
        .child(make_item("0-3", 2, IconName::Bluetooth));

    let settings_item = make_item("nav-3", 3, IconName::Settings);

    view()
        .test_id("navigation")
        .role(AccessibilityRole::Navigation)
        .element_ref(&nav_ref)
        .w(move || {
            if collapsed.get() {
                rems(SIDEBAR_COLLAPSED_REMS)
            } else {
                rems(SIDEBAR_EXPANDED_REMS)
            }
        })
        .h_full()
        .flex_shrink(0.0)
        .overflow_hidden()
        .text_color(adaptive_color(|p| p.sidebar_foreground))
        .child(sidebar_header)
        .child(
            scroll()
                .test_id("navigation-menu")
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .scrollbar(taprelay_scrollbar_theme(false))
                .child(
                    view()
                        .w_full()
                        .px(rems(SIDEBAR_PADDING_REMS))
                        .py(rems(SIDEBAR_PADDING_REMS))
                        .child(menu_list),
                ),
        )
        .child(
            view()
                .w_full()
                .flex_shrink(0.0)
                .px(rems(SIDEBAR_PADDING_REMS))
                .pb(rems(SIDEBAR_PADDING_REMS))
                .child(settings_item),
        )
        .into_element()
}

#[derive(Clone, PartialEq, Eq)]
struct HeaderShape {
    locale: String,
    page: i32,
    mapping_editor: bool,
    mapping_new: bool,
}

fn render_page_header(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let shape = computed(move || {
        ui.with(|u| HeaderShape {
            locale: u.locale.clone(),
            page: u.page,
            mapping_editor: u.mapping.editor,
            mapping_new: u.mapping.new_mapping,
        })
    });

    let groups_busy = computed(move || ui.with(|u| u.groups.busy));
    let mapping_busy = computed(move || ui.with(|u| u.mapping.busy));
    let mapping_open = computed(move || ui.with(|u| u.mapping.open));
    let mapping_saving = computed(move || ui.with(|u| u.mapping.saving));

    let ctx = ctx.clone();
    dynamic(move || {
        let current = shape.get();
        let ctx = ctx.clone();
        untracked(move || {
            let page_idx = (current.page.clamp(0, 4)) as usize;
            let mut heading_content = view()
                .flex_1()
                .min_w(px(0.0))
                .h_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .pl(rems(1.5))
                .when(cfg!(not(windows)), |v| v.pr(rems(1.5)))
                .window_drag(true);

            let mut crumbs = vec![ctx.tr(TITLES[page_idx])];
            if current.page == 1 && current.mapping_editor {
                crumbs.push(ctx.tr("mappings.title"));
                crumbs.push(ctx.tr(if current.mapping_new {
                    "common.new"
                } else {
                    "common.edit"
                }));
            }

            let last = crumbs.len() - 1;
            for (index, crumb) in crumbs.into_iter().enumerate() {
                if index > 0 {
                    heading_content = heading_content.child(
                        icon(IconName::ChevronRight)
                            .size(rems(0.875))
                            .color(adaptive_color(|p| p.muted_foreground)),
                    );
                }
                let mut label = if index == last {
                    page_heading(crumb)
                } else {
                    text(crumb)
                        .text_size(BODY)
                        .text_color(adaptive_color(|p| p.muted_foreground))
                };
                if index > 0 {
                    label = label.test_id(&format!("breadcrumb-{}", index - 1));
                }
                heading_content = heading_content.child(label);
            }

            if current.page == 2 {
                heading_content = heading_content.child(pages::render_bluetooth_status(&ctx));
            }

            if current.page == 1 && !current.mapping_editor {
                let ctx_select = ctx.clone();
                heading_content = heading_content.child(
                    view().flex_shrink(0.0).window_drag(false).child(
                        SegmentedControl::new(
                            mapping_open,
                            [
                                SegmentOption::new(false, ctx.tr("nav.builtin"))
                                    .test_id("mappings-back"),
                                SegmentOption::new(true, ctx.tr("mappings.title"))
                                    .test_id("custom-mappings"),
                            ],
                        )
                        .accessibility_label(ctx.tr("nav.bindings"))
                        .disabled(move || {
                            if mapping_open.get() {
                                mapping_saving.get()
                            } else {
                                groups_busy.get()
                            }
                        })
                        .on_change(move |custom| {
                            ctx_select.dispatch(UiCommand::Mapping(
                                if *custom { "open" } else { "back" },
                                String::new(),
                            ))
                        }),
                    ),
                );
            }
            heading_content = heading_content.child(view().flex_1());

            let mut actions: Vec<AnyElement> = Vec::new();
            let mut action_divider_inside = false;
            match current.page {
                1 => {
                    if current.mapping_editor {
                        let ctx_back = ctx.clone();
                        let back_label = SharedString::from(ctx.tr("common.back"));
                        actions.push(
                            Button::secondary()
                                .small()
                                .test_id("mapping-back")
                                .label(back_label.clone())
                                .accessibility_label(back_label)
                                .disabled(mapping_saving)
                                .on_press(move || {
                                    ctx_back.dispatch(UiCommand::Mapping("back", String::new()))
                                })
                                .into_element(),
                        );
                    } else {
                        action_divider_inside = true;
                        let ctx = ctx.clone();
                        actions.push(
                            when(mapping_open, move || {
                                let create_ref = element_ref();
                                ctx.register_element("mapping-create", create_ref);
                                let ctx_create = ctx.clone();
                                let ctx_focus = ctx.clone();
                                let new_label = SharedString::from(ctx.tr("common.new"));
                                let create_btn = Button::secondary()
                                    .small()
                                    .test_id("mapping-create")
                                    .element_ref(&create_ref)
                                    .icon(IconName::Plus)
                                    .icon_scale(0.875)
                                    .label(new_label.clone())
                                    .accessibility_label(new_label)
                                    .disabled(mapping_busy)
                                    .with_style(move |b| {
                                        b.on_layout(move |_: &Bounds<Points>| {
                                            if ctx_focus.take_pending_focus("mapping-create") {
                                                create_ref.focus();
                                            }
                                        })
                                    })
                                    .on_press(move || {
                                        ctx_create
                                            .dispatch(UiCommand::Mapping("create", String::new()))
                                    });
                                #[cfg(windows)]
                                {
                                    view()
                                        .flex_row()
                                        .items_center()
                                        .gap(rems(0.5))
                                        .child(create_btn)
                                        .child(
                                            view()
                                                .w(px(1.0))
                                                .h(rems(0.875))
                                                .flex_shrink(0.0)
                                                .ml(rems(0.25))
                                                .bg(adaptive_color(Palette::divider)),
                                        )
                                        .into_element()
                                }
                                #[cfg(not(windows))]
                                {
                                    create_btn.into_element()
                                }
                            })
                            .into_element(),
                        );
                    }
                }
                2 => {
                    actions.extend(pages::render_receiver_actions(&ctx));
                }
                4 => {
                    let create_ref = element_ref();
                    ctx.register_element("group-create", create_ref);
                    let ctx_create = ctx.clone();
                    let ctx_focus = ctx.clone();
                    let new_label = SharedString::from(ctx.tr("common.new"));
                    actions.push(
                        Button::secondary()
                            .small()
                            .test_id("group-create")
                            .element_ref(&create_ref)
                            .icon(IconName::Plus)
                            .icon_scale(0.875)
                            .label(new_label.clone())
                            .accessibility_label(new_label)
                            .disabled(groups_busy)
                            .with_style(move |b| {
                                b.on_layout(move |_: &Bounds<Points>| {
                                    if ctx_focus.take_pending_focus("group-create") {
                                        create_ref.focus();
                                    }
                                })
                            })
                            .on_press(move || {
                                ctx_create.dispatch(UiCommand::Group("create", String::new()))
                            })
                            .into_element(),
                    );
                }
                _ => {}
            }

            if !actions.is_empty() {
                let mut actions_row = view()
                    .flex_row()
                    .items_center()
                    .flex_shrink(0.0)
                    .gap(rems(0.5))
                    .window_drag(false)
                    .when(cfg!(windows), |v| v.mr(rems(0.5)));
                for action in actions {
                    actions_row = actions_row.child(action);
                }
                #[cfg(windows)]
                if !action_divider_inside {
                    actions_row = actions_row.child(
                        view()
                            .w(px(1.0))
                            .h(rems(0.875))
                            .flex_shrink(0.0)
                            .ml(rems(0.25))
                            .bg(adaptive_color(Palette::divider)),
                    );
                }
                #[cfg(not(windows))]
                let _ = action_divider_inside;
                heading_content = heading_content.child(actions_row);
            }

            #[cfg(windows)]
            let heading_row = view()
                .test_id("page-heading-row")
                .w_full()
                .h(rems(CHROME_SIZE_REMS))
                .flex_row()
                .items_center()
                .flex_shrink(0.0)
                .child(heading_content)
                .child(render_windows_caption_buttons());

            #[cfg(not(windows))]
            let heading_row = nsh_base::title_bar()
                .test_id("page-heading-row")
                .w_full()
                .h(rems(CHROME_SIZE_REMS))
                .flex_shrink(0.0)
                .child(heading_content);

            let header = view()
                .test_id("page-header")
                .w_full()
                .flex_shrink(0.0)
                .border_b_1()
                .border_color(adaptive_color(Palette::divider))
                .child(heading_row);

            header.into_element()
        })
    })
    .into_element()
}

fn page_heading(label: String) -> Text {
    text(label)
        .role(AccessibilityRole::Header)
        .accessibility_level(1u32)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(BODY)
        .text_color(adaptive_color(|p| p.foreground))
}
