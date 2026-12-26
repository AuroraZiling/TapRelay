use crate::presenter::action::Action;
use nsh_core::prelude::*;
use taprelay_ui::{
    Button, IconName, RADIUS_MD_PT, RADIUS_XL_PT, SegmentOption, SegmentedControl, TooltipGroup,
    adaptive_color, app_icon, icon, shell_nav_active_bg, shell_nav_hover_bg, shell_surface,
    taprelay_scrollbar_theme,
    typography::{BODY, CONTROL_LINE_HEIGHT, CONTROL_SMALL, DESCRIPTION, TITLE, TITLE_COMPACT},
};

use super::{
    context::{UiCommand, UiContext},
    dialogs, pages, toasts,
};

pub const CHROME_SIZE_REMS: f32 = 2.75;
const SIDEBAR_PADDING_REMS: f32 = 0.375;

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
    let escape_active = computed({
        let rec = ctx.recording;
        let dlg = ctx.active_dialog;
        move || {
            !rec.get()
                && dlg.get() == 0
                && ui.with(|u| {
                    (u.groups.editor_open && !u.groups.saving)
                        || (u.mapping.editor && !u.mapping.saving)
                })
        }
    });

    let escape_listener = when(escape_active, {
        let ctx = ctx.clone();
        move || {
            let ctx = ctx.clone();
            on_key_with(
                "escape",
                KeyOptions {
                    when: nsh_core::keymap::When::Always,
                    ..KeyOptions::default()
                },
                move |_| ctx.handle_window_escape("escape", true),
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
        .gap(rems(0.875))
        .px(rems(1.5))
        .py(rems(1.25))
        .bg(move || nsh_base::theme().background)
        .rounded_tl(px(RADIUS_XL_PT))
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
        .child(escape_listener)
        .child(render_title_bar(ctx, is_main_mode))
        .child(workspace)
        .child(dialogs::render_active_dialog(ctx))
        .child(toasts::render_toast_host(ctx))
        .into_element()
}

fn render_title_bar(ctx: &UiContext, is_main_mode: Memo<bool>) -> AnyElement {
    let collapsed = ctx.sidebar_collapsed;
    let ctx_toggle = ctx.clone();

    let mut brand = view()
        .test_id("titlebar-brand")
        .flex_row()
        .items_center()
        .flex_shrink(0.0)
        .child(when(is_main_mode, move || {
            let ctx_lbl = ctx_toggle.clone();
            let ctx_press = ctx_toggle.clone();
            view()
                .w(rems(CHROME_SIZE_REMS))
                .h(rems(CHROME_SIZE_REMS))
                .flex_shrink(0.0)
                .flex_row()
                .items_center()
                .justify_center()
                // Exclude the button container from native caption drag hit-testing.
                .window_drag(false)
                .child(
                    Button::ghost()
                        .small()
                        .test_id("collapse")
                        .with_style(|b| b.size(rems(1.5)).px(px(0.0)))
                        .child(dynamic(move || {
                            let name = if collapsed.get() {
                                IconName::PanelLeftOpen
                            } else {
                                IconName::PanelLeftClose
                            };
                            icon(name)
                                .size(rems(1.0))
                                .color(adaptive_color(|p| p.foreground))
                        }))
                        .optional_accessibility_label(move || {
                            Some(SharedString::from(ctx_lbl.tr(if collapsed.get() {
                                "nav.expand"
                            } else {
                                "nav.collapse"
                            })))
                        })
                        .on_press(move || ctx_press.dispatch(UiCommand::ToggleSidebar)),
                )
        }));

    if !cfg!(target_os = "macos") {
        brand = brand
            .child(
                view()
                    .w(rems(CHROME_SIZE_REMS))
                    .flex_shrink(0.0)
                    .flex_row()
                    .items_center()
                    .justify_center()
                    .child(app_icon(24.0).test_id("titlebar-icon")),
            )
            .child(
                text("TapRelay")
                    .test_id("titlebar-title")
                    .text_size(TITLE_COMPACT)
                    .text_color(adaptive_color(|p| p.foreground)),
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
        render_windows_title_bar(brand)
    }
}

#[cfg(windows)]
fn render_windows_title_bar(brand: View) -> AnyElement {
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
        .child(
            view()
                .test_id("window-controls")
                .h_full()
                .flex_shrink(0.0)
                .flex_row()
                .items_center()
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
                )),
        )
        .into_element()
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

    let make_item = {
        let ctx = ctx.clone();
        move |test_id: &'static str, page: usize, icon_name: IconName| -> AnyElement {
            let ctx = ctx.clone();
            let selected = computed(move || active_page.get() == page as i32);
            dynamic(move || {
                let (_loc, is_collapsed) = nav_state.get();
                let ctx_press = ctx.clone();
                let label_str = SharedString::from(untracked(|| ctx.tr(TITLES[page])));
                let ink = move || {
                    adaptive_color(|p| {
                        if selected.get() {
                            p.primary
                        } else {
                            p.sidebar_foreground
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
                            b.h(rems(2.0))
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
                                .when(is_collapsed, |b| b.px(rems(0.375)))
                                .when(!is_collapsed, |b| b.px(rems(0.5)))
                        });

                    btn = if page == 3 {
                        btn.tooltip(label_str.clone())
                    } else {
                        btn.grouped_tooltip(tips, label_str.clone())
                    };
                    btn = btn.child(icon(icon_name).size(rems(1.0)).color(ink));
                    if !is_collapsed {
                        btn = btn.justify_start().child(
                            text(label_str)
                                .flex_1()
                                .text_size(CONTROL_SMALL)
                                .line_height(CONTROL_LINE_HEIGHT)
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(ink)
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
                rems(CHROME_SIZE_REMS)
            } else {
                rems(11.0)
            }
        })
        .h_full()
        .flex_shrink(0.0)
        .py(rems(0.5))
        .px(rems(SIDEBAR_PADDING_REMS))
        .gap(rems(0.75))
        .overflow_hidden()
        .text_color(adaptive_color(|p| p.sidebar_foreground))
        .child(
            scroll()
                .test_id("navigation-menu")
                .w_full()
                .flex_1()
                .min_h(px(0.0))
                .scrollbar(taprelay_scrollbar_theme(false))
                .child(menu_list),
        )
        .child(view().w_full().flex_shrink(0.0).child(settings_item))
        .into_element()
}

#[derive(Clone, PartialEq, Eq)]
struct HeaderShape {
    locale: String,
    page: i32,
    mapping_editor: bool,
    mapping_new: bool,
    groups_editor: bool,
    groups_new: bool,
}

fn render_page_header(ctx: &UiContext) -> AnyElement {
    let ui = ctx.ui;
    let shape = computed(move || {
        ui.with(|u| HeaderShape {
            locale: u.locale.clone(),
            page: u.page,
            mapping_editor: u.mapping.editor,
            mapping_new: u.mapping.new_mapping,
            groups_editor: u.groups.editor_open,
            groups_new: u.groups.selected_id.is_empty(),
        })
    });

    let groups_busy = computed(move || ui.with(|u| u.groups.busy));
    let groups_saving = computed(move || ui.with(|u| u.groups.saving));
    let mapping_busy = computed(move || ui.with(|u| u.mapping.busy));
    let mapping_open = computed(move || ui.with(|u| u.mapping.open));
    let mapping_saving = computed(move || ui.with(|u| u.mapping.saving));

    let ctx = ctx.clone();
    dynamic(move || {
        let current = shape.get();
        let ctx = ctx.clone();
        untracked(move || {
            let page_idx = (current.page.clamp(0, 4)) as usize;
            let mut heading_row = view()
                .test_id("page-heading-row")
                .w_full()
                .flex_row()
                .items_center()
                .gap(rems(0.75))
                .flex_shrink(0.0);

            let mut crumbs = vec![ctx.tr(TITLES[page_idx])];
            if current.page == 1 && current.mapping_editor {
                crumbs.push(ctx.tr("mappings.title"));
                crumbs.push(ctx.tr(if current.mapping_new {
                    "common.new"
                } else {
                    "common.edit"
                }));
            }
            if current.page == 4 && current.groups_editor {
                crumbs.push(ctx.tr(if current.groups_new {
                    "common.new"
                } else {
                    "common.edit"
                }));
            }

            let last = crumbs.len() - 1;
            for (index, crumb) in crumbs.into_iter().enumerate() {
                if index > 0 {
                    heading_row = heading_row.child(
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
                heading_row = heading_row.child(label);
            }

            if current.page == 2 {
                heading_row = heading_row.child(pages::render_bluetooth_status(&ctx));
            }

            if current.page == 1 && !current.mapping_editor {
                let ctx_select = ctx.clone();
                heading_row = heading_row.child(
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
                );
            }
            heading_row = heading_row.child(view().flex_1());

            match current.page {
                0 => heading_row = heading_row.child(pages::overview::render_controls(&ctx)),
                1 => {
                    if current.mapping_editor {
                        let ctx_back = ctx.clone();
                        let back_label = SharedString::from(ctx.tr("common.back"));
                        heading_row = heading_row.child(
                            Button::secondary()
                                .test_id("mapping-back")
                                .label(back_label.clone())
                                .accessibility_label(back_label)
                                .disabled(mapping_saving)
                                .on_press(move || {
                                    ctx_back.dispatch(UiCommand::Mapping("back", String::new()))
                                }),
                        );
                    } else {
                        let ctx = ctx.clone();
                        heading_row = heading_row.child(when(mapping_open, move || {
                            let create_ref = element_ref();
                            ctx.register_element("mapping-create", create_ref);
                            let ctx_create = ctx.clone();
                            let ctx_focus = ctx.clone();
                            let new_label = SharedString::from(ctx.tr("common.new"));
                            Button::primary()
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
                                    ctx_create.dispatch(UiCommand::Mapping("create", String::new()))
                                })
                        }));
                    }
                }
                2 => {
                    for action_el in pages::render_receiver_actions(&ctx) {
                        heading_row = heading_row.child(action_el);
                    }
                }
                3 => {
                    heading_row = heading_row.child(pages::settings::render_settings_actions(&ctx))
                }
                4 => {
                    if current.groups_editor {
                        let ctx_cancel = ctx.clone();
                        let back_label = SharedString::from(ctx.tr("common.back"));
                        heading_row = heading_row.child(
                            Button::secondary()
                                .test_id("group-cancel")
                                .label(back_label.clone())
                                .accessibility_label(back_label)
                                .disabled(groups_saving)
                                .on_press(move || {
                                    ctx_cancel.dispatch(UiCommand::Group("cancel", String::new()))
                                }),
                        );
                    } else {
                        let create_ref = element_ref();
                        ctx.register_element("group-create", create_ref);
                        let ctx_create = ctx.clone();
                        let ctx_focus = ctx.clone();
                        let new_label = SharedString::from(ctx.tr("common.new"));
                        heading_row = heading_row.child(
                            Button::primary()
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
                                }),
                        );
                    }
                }
                _ => {}
            }

            let description_key = match current.page {
                4 if !current.groups_editor => Some("groups.help"),
                _ => None,
            };

            let mut header = view()
                .test_id("page-header")
                .w_full()
                .gap(rems(0.5))
                .flex_shrink(0.0)
                .child(heading_row);

            if current.page == 2 {
                header = header.child(pages::render_receiver_description(
                    &ctx,
                    Some("page-description"),
                ));
            } else if let Some(desc_key) = description_key {
                header = header.child(
                    text(ctx.tr(desc_key))
                        .test_id("page-description")
                        .text_size(DESCRIPTION)
                        .text_color(adaptive_color(|p| p.muted_foreground)),
                );
            }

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
        .text_size(TITLE)
        .text_color(adaptive_color(|p| p.foreground))
}
