use std::sync::Arc;

use egui::{CornerRadius, Key, Modifiers, Role, StrokeKind, TextEdit, Vec2, WidgetInfo};
use procraft_core::{Installed, ItemKind, Store, StoreItem};

use super::*;
use crate::look::{DESTRUCTIVE_LABEL, compact_button, control_focus_ring};
use crate::pictures::Pictures;
use crate::store::{GROUP_FILL, SEP, TILE_FILL, TITLE, ellipsized};

const SIDEBAR: Themed = Themed(0xFF252526, 0xFFEAEAEC);
const SECONDARY: Themed = Themed(0xFFBEBEC6, 0xFF575761);
const FIELD: Themed = Themed(0xFF303033, 0xFFF8F8F9);
const SELECTED: Themed = Themed(0xFF3B3B40, 0xFFD8D8DE);
const CONTROL_BLUE: Themed = Themed(0xFF096BCC, 0xFF0067CD);
const ATTENTION: Themed = Themed(0xFFE4AD6F, 0xFF8F511E);
const BUTTON: Themed = Themed(0xFF333335, 0xFFF9F9FA);
const BORDER: Themed = Themed(0xFF515155, 0xFFC9C9CF);
const COMPACT_WIDTH: f32 = 680.0;
const SIDEBAR_WIDTH: f32 = 266.0;
const LIST_ROW: f32 = 48.0;
const SECURITY_HEIGHT: f32 = 62.0;
const PANE_INSET: f32 = 20.0;

struct Artwork<'a> {
    store: &'a Arc<Store>,
    pictures: &'a mut Pictures,
    items: Vec<StoreItem>,
    installed: Vec<Installed>,
}

impl Artwork<'_> {
    fn icon(&mut self, ctx: &egui::Context, plugin: &PluginInfo, points: f32) -> Option<egui::TextureHandle> {
        let installed = self
            .installed
            .iter()
            .find(|i| i.kind == ItemKind::Plugin && i.id == plugin.id && i.version == plugin.version);
        let item = self.items.iter().find(|item| {
            item.id == plugin.id
                && item.version == plugin.version
                && installed.map_or(item.file.is_empty(), |record| item.source == record.source)
        })?;
        self.pictures.plugin_icon(ctx, self.store, item, points)
    }
}

impl Actions {
    pub(crate) fn inspect_plugin(&mut self, id: String) {
        self.plugin_query.clear();
        self.select_plugin(id);
        self.reveal_plugin = true;
    }

    fn select_plugin(&mut self, id: String) {
        if self.plugin_selected.as_ref() != Some(&id) {
            self.plugin_menu.close();
            self.plugin_choice = None;
            self.plugin_selected = Some(id);
        }
        self.plugin_detail = true;
    }

    pub(crate) fn leave_plugin_field(&self, ctx: &egui::Context) -> bool {
        self.plugin_search.is_some_and(|id| {
            ctx.memory_mut(|m| {
                let focused = m.has_focus(id);
                if focused {
                    m.surrender_focus(id);
                }
                focused
            })
        })
    }

    pub(crate) fn back_from_plugin_detail(&mut self) -> bool {
        self.plugin_compact && std::mem::take(&mut self.plugin_detail)
    }

    pub(crate) fn installed_plugins(
        &mut self,
        ui: &mut Ui,
        look: &mut Look,
        body: Rect,
        prefs: &Prefs,
        pictures: Option<(&Arc<Store>, &mut Pictures)>,
    ) -> Option<Act> {
        let plugins = prefs.plugins.plugins();
        if self.plugin_selected.as_ref().is_none_or(|id| !plugins.iter().any(|p| p.id == *id)) {
            self.plugin_selected = plugins.first().map(|p| p.id.clone());
            self.plugin_detail = false;
        }
        let mut art = pictures.map(|(store, pictures)| Artwork {
            store,
            pictures,
            items: store.items().into_iter().filter(|item| item.kind == ItemKind::Plugin).collect(),
            installed: store.installed(),
        });
        self.plugin_compact = body.width() < COMPACT_WIDTH;
        let show_list = !self.plugin_compact || !self.plugin_detail;
        let show_details = !self.plugin_compact || self.plugin_detail;
        let security = Rect::from_min_size(body.min, vec2(body.width(), SECURITY_HEIGHT));
        let mut changed = self.restricted_setting(ui, look, security, &prefs.plugins);
        let body = Rect::from_min_max(pos2(body.left(), security.bottom()), body.max);
        if show_list {
            let width = if self.plugin_compact { body.width() } else { SIDEBAR_WIDTH };
            let sidebar = Rect::from_min_size(body.min, vec2(width, body.height()));
            self.plugin_sidebar(ui, look, sidebar, prefs, &plugins, art.as_mut());
        } else {
            self.plugin_search = None;
        }
        if show_details {
            let mut details = body.shrink2(vec2(PANE_INSET, 16.0));
            if !self.plugin_compact {
                let rule = body.left() + SIDEBAR_WIDTH;
                ui.painter().vline(rule, body.y_range(), Stroke::new(1.0, argb(SEP)));
                details.min.x = rule + PANE_INSET;
            }
            if let Some(plugin) = plugins.iter().find(|p| Some(&p.id) == self.plugin_selected.as_ref()) {
                let picture = art.and_then(|mut art| art.icon(ui.ctx(), plugin, 52.0));
                changed |= self.plugin_inspector(ui, look, details, &prefs.plugins, plugin, picture.as_ref());
            } else {
                text(
                    ui.painter(),
                    details.center(),
                    Align2::CENTER_CENTER,
                    "No plugins installed",
                    17.0,
                    Weight::Medium,
                    argb(SECONDARY),
                );
            }
        }
        if !ui.input(|i| i.pointer.any_down())
            && let Some((key, value)) = self.plugin_moved.take()
        {
            changed |= prefs.plugins.set_slider(key, value).is_some();
        }
        if self.plugin_action.is_some() {
            return Some(Act::PluginAction);
        }
        changed.then_some(Act::Prefs)
    }

    fn plugin_sidebar(
        &mut self,
        ui: &mut Ui,
        look: &mut Look,
        panel: Rect,
        prefs: &Prefs,
        plugins: &[PluginInfo],
        mut art: Option<&mut Artwork<'_>>,
    ) {
        if !self.plugin_compact {
            ui.painter().rect_filled(panel, CornerRadius { sw: 22, ..CornerRadius::ZERO }, argb(SIDEBAR));
        }
        let search = Rect::from_min_size(panel.min + vec2(14.0, 12.0), vec2(panel.width() - 28.0, 32.0));
        ui.painter().rect_filled(search, 6, argb(FIELD));
        ui.painter().rect_stroke(search, 6, Stroke::new(1.0, argb(BORDER)), StrokeKind::Inside);
        let mag = pos2(search.left() + 16.0, search.center().y - 1.0);
        let stroke = Stroke::new(1.5, argb(SECONDARY));
        ui.painter().circle_stroke(mag, 4.5, stroke);
        ui.painter().line_segment([mag + vec2(3.2, 3.2), mag + vec2(6.6, 6.6)], stroke);
        let id = ui.scope_id().with("installed plugin search");
        self.plugin_search = Some(id);
        let field = Rect::from_min_max(pos2(search.left() + 28.0, search.top()), search.max - vec2(27.0, 0.0));
        let edit = ui
            .scope(|ui| {
                ui.visuals_mut().weak_text_color = Some(argb(SECONDARY));
                ui.put(
                    field,
                    TextEdit::singleline(&mut self.plugin_query)
                        .id(id)
                        .frame(egui::Frame::NONE)
                        .font(Weight::Regular.font(14.0))
                        .text_color(argb(TITLE))
                        .hint_text("Search Installed Plugins")
                        .align(Align2::LEFT_CENTER)
                        .min_size(field.size())
                        .desired_width(field.width()),
                )
            })
            .inner;
        control_focus_ring(ui, search, &edit);
        if !self.plugin_query.is_empty() {
            let clear = Rect::from_center_size(search.right_center() - vec2(14.0, 0.0), vec2(25.0, 30.0));
            let response = ui.interact(clear, id.with("clear"), Sense::click());
            response.widget_info(|| WidgetInfo::labeled(Role::Button, true, "Clear Search"));
            let at = clear.center();
            ui.painter().circle_filled(at, 7.0, argb(SELECTED));
            for dy in [-2.5, 2.5] {
                ui.painter().line_segment([at + vec2(-2.5, dy), at + vec2(2.5, -dy)], stroke);
            }
            control_focus_ring(ui, clear, &response);
            if response.clicked() {
                self.plugin_query.clear();
                edit.request_focus();
            }
        }
        let list = Rect::from_min_max(
            search.left_bottom() + vec2(-4.0, 8.0),
            pos2(search.right() + 4.0, panel.bottom() - 12.0),
        );
        let query = self.plugin_query.trim().to_lowercase();
        let visible: Vec<_> = plugins
            .iter()
            .enumerate()
            .filter(|(_, p)| {
                query.is_empty()
                    || p.name.to_lowercase().contains(&query)
                    || p.publisher.to_lowercase().contains(&query)
            })
            .collect();
        let row_id = |plugin: &PluginInfo| id.with(&plugin.id);
        let focused = ui.memory(|m| m.focused());
        let reveal = std::mem::take(&mut self.reveal_plugin);
        let mut next_focus = None;
        if ui.is_enabled()
            && let Some(at) = visible.iter().position(|(_, p)| focused == Some(row_id(p)))
        {
            let next = ui.input_mut(|input| {
                if input.consume_key(Modifiers::NONE, Key::ArrowDown) {
                    (at + 1).min(visible.len() - 1)
                } else if input.consume_key(Modifiers::NONE, Key::ArrowUp) {
                    at.saturating_sub(1)
                } else {
                    at
                }
            });
            if next != at
                && let Some((_, plugin)) = visible.get(next)
            {
                next_focus = Some(row_id(plugin));
                if !self.plugin_compact {
                    self.select_plugin(plugin.id.clone());
                }
            }
        }
        let lifted = self.card_press.clone().filter(|p| p.lifted);
        let mut rects = Vec::new();
        let mut selected = None;
        ui.scope_builder(UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(list));
            ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
            ScrollArea::vertical()
                .id_salt("installed plugin list")
                .scroll_source(if lifted.is_some() {
                    egui::scroll_area::ScrollSource::NONE
                } else {
                    egui::scroll_area::ScrollSource::default()
                })
                .show(ui, |ui| {
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let empty_label = if plugins.is_empty() {
                        self.plugin_compact.then_some("No plugins installed")
                    } else {
                        visible.is_empty().then_some("No matching plugins")
                    };
                    if let Some(label) = empty_label {
                        let (empty, _) = ui.allocate_exact_size(vec2(list.width(), 52.0), Sense::hover());
                        text(
                            ui.painter(),
                            empty.center(),
                            Align2::CENTER_CENTER,
                            label,
                            14.0,
                            Weight::Regular,
                            argb(SECONDARY),
                        );
                    }
                    for &(i, plugin) in &visible {
                        let (row, _) = ui.allocate_exact_size(vec2(list.width(), LIST_ROW), Sense::hover());
                        let item = row_id(plugin);
                        let response = ui.interact(row, item, Sense::click());
                        let active = self.plugin_selected.as_ref() == Some(&plugin.id);
                        response.widget_info(|| {
                            WidgetInfo::selected(
                                Role::Button,
                                ui.is_enabled(),
                                active,
                                format!("{}, {}", plugin.name, plugin_status(plugin)),
                            )
                        });
                        if next_focus == Some(item) {
                            response.request_focus();
                            ui.scroll_to_rect(row, None);
                        } else if active && reveal {
                            ui.scroll_to_rect(row, None);
                        }
                        if response.has_focus() {
                            ui.memory_mut(|m| {
                                m.set_focus_lock_filter(
                                    item,
                                    egui::EventFilter { vertical_arrows: true, ..Default::default() },
                                )
                            });
                        }
                        if response.clicked() && lifted.is_none() {
                            selected = Some(plugin.id.clone());
                        }
                        if self.card_press.is_none()
                            && response.is_pointer_button_down_on()
                            && let Some(p) = response.interact_pointer_pos()
                        {
                            self.card_press = Some(CardPress {
                                card: i,
                                id: plugin.id.clone(),
                                origin: p,
                                since: Instant::now(),
                                grab: p - row.min,
                                last: p,
                                lifted: false,
                                spent: false,
                            });
                        }
                        if ui.is_rect_visible(row) {
                            let picture = art.as_mut().and_then(|art| art.icon(ui.ctx(), plugin, 30.0));
                            let faint = lifted.as_ref().is_some_and(|p| p.card == i);
                            ui.scope(|ui| {
                                if faint {
                                    ui.multiply_opacity(0.35);
                                }
                                plugin_list_row(
                                    ui,
                                    look,
                                    row,
                                    plugin,
                                    picture.as_ref(),
                                    active,
                                    response.has_focus(),
                                    response.hovered(),
                                );
                            });
                            if crate::look::text_width(ui.painter(), &plugin.name, 14.0, Weight::Medium)
                                > row.width() - 65.0
                            {
                                response.on_hover_text(&plugin.name);
                            }
                            rects.push((i, row.intersect(list)));
                        }
                    }
                });
            if let Some(p) = lifted
                && let Some(plugin) = plugins.get(p.card)
            {
                let at = Rect::from_min_size(p.last - p.grab, vec2(list.width(), LIST_ROW));
                plugin_list_row(ui, look, at, plugin, None, true, true, false);
            }
        });
        self.card_rects = rects;
        self.follow_card_press(ui.ctx(), prefs);
        if let Some(id) = selected {
            self.select_plugin(id);
        }
    }

    fn restricted_setting(&mut self, ui: &mut Ui, look: &mut Look, area: Rect, plugins: &Plugins) -> bool {
        let on = plugins.restricted();
        let left = area.left() + PANE_INSET;
        let top = area.top() + 13.0;
        let rule = Stroke::new(1.0, argb(SEP));
        ui.painter().hline(area.x_range(), area.top(), rule);
        ui.painter().hline(area.x_range(), area.bottom(), rule);
        look.icon(ui, &icons::LOCK, pos2(left + 9.0, area.center().y), 18.0, argb(SECONDARY));
        text(
            ui.painter(),
            pos2(left + 29.0, top),
            Align2::LEFT_TOP,
            "Restricted Mode",
            14.0,
            Weight::SemiBold,
            argb(TITLE),
        );
        let words =
            if on { "Only plugins that ship with ProCraft can run." } else { "Plugins from other publishers can run." };
        text(
            ui.painter(),
            pos2(left + 29.0, top + 20.0),
            Align2::LEFT_TOP,
            words,
            13.0,
            Weight::Regular,
            argb(SECONDARY),
        );
        let row = area.shrink2(vec2(PANE_INSET, 7.0));
        if !plugin_switch(ui, row, "Restricted Mode", "restricted mode", on, true) {
            return false;
        }
        if on {
            self.ask_unrestrict(plugins);
            false
        } else {
            if !plugins.set_restricted(true) {
                crate::files::say("Restricted Mode changed for this session. The setting couldn't be saved.");
            }
            true
        }
    }

    pub(super) fn plugin_inspector(
        &mut self,
        ui: &mut Ui,
        look: &mut Look,
        rect: Rect,
        plugins: &Plugins,
        plugin: &PluginInfo,
        picture: Option<&egui::TextureHandle>,
    ) -> bool {
        let mut settings = rect;
        if plugin.source == PluginSource::File {
            settings.max.y -= 46.0;
            let top = settings.bottom() + 5.0;
            ui.painter().hline(rect.x_range(), top, Stroke::new(1.0, argb(SEP)));
            let remove = Rect::from_min_size(pos2(rect.right() - 136.0, top + 10.0), vec2(136.0, 30.0));
            if compact_button(ui, remove, "Remove Plugin...", "remove plugin", DESTRUCTIVE_LABEL, true) {
                self.ask_remove(plugin);
            }
        }
        ui.scope_builder(UiBuilder::new().max_rect(settings), |ui| {
            ui.set_clip_rect(ui.clip_rect().intersect(settings));
            ui.spacing_mut().scroll = egui::style::ScrollStyle::floating();
            ScrollArea::vertical()
                .id_salt(("plugin settings", &plugin.id))
                .show(ui, |ui| {
                    ui.set_width(rect.width());
                    ui.spacing_mut().item_spacing.y = 0.0;
                    let mut changed = plugin_header(ui, look, plugin, plugins, picture);
                    ui.add_space(16.0);
                    changed |= self.plugin_settings(ui, plugins, plugin);
                    ui.add_space(6.0);
                    changed
                })
                .inner
        })
        .inner
    }

    fn plugin_settings(&mut self, ui: &mut Ui, plugins: &Plugins, plugin: &PluginInfo) -> bool {
        let (heading, _) = ui.allocate_exact_size(vec2(ui.available_width(), 31.0), Sense::hover());
        text(
            ui.painter(),
            heading.left_center() - vec2(0.0, 3.0),
            Align2::LEFT_CENTER,
            "Settings",
            16.0,
            Weight::SemiBold,
            argb(TITLE),
        );
        if !controls_show(plugin)
            || (plugin.controls.is_empty() && plugin.features.is_empty() && plugin.actions.is_empty())
        {
            let message = if plugin.problem.is_some() {
                "Settings are unavailable."
            } else if !plugin.on {
                "Enable this plugin to use its settings."
            } else {
                "This plugin has no settings."
            };
            let (empty, _) = ui.allocate_exact_size(vec2(ui.available_width(), 48.0), Sense::hover());
            ui.painter().rect_filled(empty, 10, argb(GROUP_FILL));
            text(
                ui.painter(),
                empty.left_center() + vec2(14.0, 0.0),
                Align2::LEFT_CENTER,
                message,
                14.0,
                Weight::Regular,
                argb(SECONDARY),
            );
            return false;
        }
        if plugin.features.is_empty() {
            return self.settings_group(ui, plugins, &plugin.controls, &plugin.actions, None);
        }
        let mut changed = false;
        if !plugin.top.is_empty() {
            changed |= self.settings_group(ui, plugins, &plugin.top, &[], None);
            ui.add_space(8.0);
        }
        for feature in &plugin.features {
            let (controls, actions) = if feature.control.on {
                (feature.controls.as_slice(), feature.actions.as_slice())
            } else {
                (&[][..], &[][..])
            };
            changed |= self.settings_group(ui, plugins, controls, actions, Some(feature));
            ui.add_space(8.0);
        }
        changed
    }

    fn settings_group(
        &mut self,
        ui: &mut Ui,
        plugins: &Plugins,
        controls: &[PluginControl],
        actions: &[PluginAction],
        feature: Option<&procraft_core::PluginFeature>,
    ) -> bool {
        let width = ui.available_width();
        let head = feature.map_or(0.0, |f| feature_head_height(ui.painter(), f, width));
        let height =
            head + controls.iter().map(control_height).sum::<f32>() + actions.len() as f32 * (ROW_HEIGHT + 1.0);
        let (area, _) = ui.allocate_exact_size(vec2(width, height), Sense::hover());
        let painter = ui.painter().clone();
        painter.rect_filled(area, 8, argb(GROUP_FILL));
        painter.rect_stroke(area, 8, Stroke::new(1.0, argb(SEP)), StrokeKind::Inside);
        let divider = |y: f32| painter.hline(area.x_range().shrink(16.0), y, Stroke::new(1.0, argb(ACTIONS_SEPARATOR)));
        let mut y = area.top();
        let mut changed = false;
        if let Some(feature) = feature {
            let switch = &feature.control;
            let name_at = area.min + vec2(16.0, FEATURE_PAD);
            text(&painter, name_at, Align2::LEFT_TOP, &switch.label, 14.0, Weight::SemiBold, argb(TITLE));
            if !feature.description.is_empty() {
                let said = wrapped(
                    &painter,
                    &feature.description,
                    13.0,
                    Weight::Regular,
                    argb(SECONDARY),
                    width - FEATURE_ROOM,
                );
                painter.galley(name_at + vec2(0.0, FEATURE_NAME + 4.0), said, argb(SECONDARY));
            }
            let row = Rect::from_min_size(area.min, vec2(width, head));
            if plugin_switch(ui, row.shrink2(vec2(12.0, 0.0)), &switch.label, &switch.key, switch.on, true) {
                changed |= plugins.set_switch(switch.key.clone(), !switch.on);
            }
            y += head;
        }
        for control in controls {
            if y > area.top() {
                divider(y);
            }
            y += 1.0;
            changed |= card_control(
                ui,
                &painter,
                area,
                &mut y,
                control,
                plugins,
                &mut self.plugin_moved,
                &mut self.plugin_choice,
                &mut self.textures_asked,
            );
        }
        for action in actions {
            if y > area.top() {
                divider(y);
            }
            y += 1.0;
            let row = Rect::from_min_size(pos2(area.left(), y), vec2(width, ROW_HEIGHT));
            let width =
                (crate::look::text_width(&painter, &action.label, 14.0, Weight::Medium) + 22.0).min(width - 32.0);
            let button = Rect::from_center_size(row.left_center() + vec2(16.0 + width / 2.0, 0.0), vec2(width, 28.0));
            if compact_button(ui, button, &action.label, &action.key, TITLE, true) {
                self.plugin_action = Some(action.key.clone());
            }
            y += ROW_HEIGHT;
        }
        changed
    }
}

fn plugin_header(
    ui: &mut Ui,
    look: &mut Look,
    plugin: &PluginInfo,
    plugins: &Plugins,
    picture: Option<&egui::TextureHandle>,
) -> bool {
    let width = ui.available_width();
    let description = wrapped(ui.painter(), &plugin.description, 14.0, Weight::Regular, argb(SECONDARY), width);
    let description_height = if plugin.description.trim().is_empty() { 0.0 } else { description.size().y + 10.0 };
    let (header, _) = ui.allocate_exact_size(vec2(width, 56.0 + description_height), Sense::hover());
    let icon = Rect::from_min_size(header.min, Vec2::splat(52.0));
    plugin_icon(ui, look, icon, 10, picture);
    let at = pos2(icon.right() + 12.0, header.top() + 15.0);
    let toggle = Rect::from_center_size(header.right_top() + vec2(-67.0, 25.0), vec2(134.0, 44.0));
    ellipsized(ui.painter(), at, &plugin.name, toggle.left() - at.x - 12.0, 23.0, Weight::SemiBold, argb(TITLE));
    let by = if plugin.publisher.trim().is_empty() {
        format!("Version {}", plugin.version)
    } else {
        format!("{}  /  Version {}", plugin.publisher, plugin.version)
    };
    ellipsized(
        ui.painter(),
        at + vec2(0.0, 22.0),
        &by,
        toggle.left() - at.x - 12.0,
        13.0,
        Weight::Regular,
        argb(SECONDARY),
    );
    if description_height > 0.0 {
        ui.painter().galley(pos2(header.left(), header.top() + 61.0), description, argb(SECONDARY));
    }

    let blocked = plugins.blocked_by_restricted_mode(plugin.id.clone());
    let label = if blocked { "Blocked" } else { "Enabled" };
    text(
        ui.painter(),
        toggle.left_center() + vec2(2.0, 0.0),
        Align2::LEFT_CENTER,
        label,
        14.0,
        Weight::Medium,
        argb(SECONDARY),
    );
    let changed = plugin_switch(ui, toggle, label, &plugin.id, plugin.on, !blocked)
        && plugins.set_on(plugin.id.clone(), !plugin.on);

    if let Some(problem) = &plugin.problem {
        ui.add_space(8.0);
        let warning = wrapped(ui.painter(), problem, 13.0, Weight::Regular, argb(ATTENTION), width - 24.0);
        let (line, _) = ui.allocate_exact_size(vec2(width, warning.size().y + 18.0), Sense::hover());
        ui.painter().rect_filled(line, 6, argb(ATTENTION).gamma_multiply(0.12));
        ui.painter().galley(line.min + vec2(12.0, 9.0), warning, argb(ATTENTION));
    }
    changed
}

fn plugin_status(plugin: &PluginInfo) -> &'static str {
    if plugin.problem.is_some() {
        "Unavailable"
    } else if plugin.on {
        "On"
    } else {
        "Off"
    }
}

fn plugin_list_row(
    ui: &Ui,
    look: &mut Look,
    row: Rect,
    plugin: &PluginInfo,
    picture: Option<&egui::TextureHandle>,
    active: bool,
    focused: bool,
    hovered: bool,
) {
    let painter = ui.painter();
    let card = row.shrink2(vec2(1.0, 2.0));
    if active || focused || hovered {
        let fill = if focused {
            CONTROL_BLUE
        } else if active {
            SELECTED
        } else {
            FIELD
        };
        painter.rect_filled(card, 6, argb(fill));
    }
    let icon = Rect::from_center_size(pos2(row.left() + 23.0, row.center().y), Vec2::splat(30.0));
    plugin_icon(ui, look, icon, 6, picture);
    let x = icon.right() + 10.0;
    let ink = if focused { Color32::WHITE } else { argb(TITLE) };
    ellipsized(painter, pos2(x, row.center().y - 8.0), &plugin.name, row.right() - x - 10.0, 14.0, Weight::Medium, ink);
    let status_ink = if focused { Color32::WHITE } else { argb(SECONDARY) };
    text(
        painter,
        pos2(x, row.center().y + 9.0),
        Align2::LEFT_CENTER,
        plugin_status(plugin),
        12.0,
        Weight::Regular,
        status_ink,
    );
}

fn plugin_icon(ui: &Ui, look: &mut Look, rect: Rect, corner: u8, picture: Option<&egui::TextureHandle>) {
    ui.painter().rect_filled(rect, corner, argb(TILE_FILL));
    if let Some(picture) = picture {
        let size = picture.size_vec2() * (rect.size() / picture.size_vec2()).min_elem();
        let fit = Rect::from_center_size(rect.center(), size);
        let uv = Rect::from_min_max(Pos2::ZERO, pos2(1.0, 1.0));
        ui.painter().add(egui::epaint::RectShape::filled(fit, corner, Color32::WHITE).with_texture(picture.id(), uv));
    } else {
        look.icon(ui, &icons::ACTIONS, rect.center(), rect.width() * 0.53, argb(SECONDARY));
    }
}

pub(super) fn plugin_choice_field(ui: &Ui, row: Rect, label: &str, value: &str, key: &str) -> (bool, Rect) {
    let painter = ui.painter();
    let width = (crate::look::text_width(painter, value, 14.0, Weight::Medium) + 32.0).clamp(90.0, row.width() * 0.53);
    let field = Rect::from_center_size(row.right_center() - vec2(16.0 + width / 2.0, 0.0), vec2(width, 28.0));
    ellipsized(
        painter,
        row.left_center() + vec2(16.0, 0.0),
        label,
        field.left() - row.left() - 28.0,
        14.0,
        Weight::Regular,
        argb(TITLE),
    );
    let response = ui.interact(row, ui.scope_id().with(("plugin choice", key)), Sense::click());
    response.widget_info(|| WidgetInfo::labeled(Role::Button, ui.is_enabled(), format!("{label}, {value}")));
    painter.rect_filled(field, 6, argb(if response.hovered() { FIELD } else { BUTTON }));
    painter.rect_stroke(field, 6, Stroke::new(1.0, argb(BORDER)), StrokeKind::Inside);
    ellipsized(painter, field.left_center() + vec2(9.0, 0.0), value, width - 29.0, 14.0, Weight::Medium, argb(TITLE));
    let at = field.right_center() - vec2(11.0, 0.0);
    painter.line(
        [at + vec2(-3.0, -1.5), at + vec2(0.0, 1.5), at + vec2(3.0, -1.5)].to_vec(),
        Stroke::new(1.3, argb(SECONDARY)),
    );
    control_focus_ring(ui, field, &response);
    (response.clicked(), field)
}

pub(super) fn plugin_file_field(
    ui: &Ui,
    row: Rect,
    label: &str,
    name: Option<&str>,
    key: &str,
    command: &str,
) -> (bool, bool) {
    let pick = Rect::from_center_size(row.right_center() - vec2(58.0, 0.0), vec2(84.0, 28.0));
    let clear = pick.translate(vec2(-78.0, 0.0)).shrink2(vec2(12.0, 0.0));
    let tail = if name.is_some() { clear.left() } else { pick.left() };
    let left = row.left() + 16.0;
    let split = left + (tail - left - 12.0) * if name.is_some() { 0.52 } else { 1.0 };
    ellipsized(ui.painter(), pos2(left, row.center().y), label, split - left, 14.0, Weight::Regular, argb(TITLE));
    if let Some(name) = name {
        ellipsized(
            ui.painter(),
            pos2(split + 8.0, row.center().y),
            name,
            tail - split - 16.0,
            13.0,
            Weight::Regular,
            argb(SECONDARY),
        );
    }
    let picking = compact_button(ui, pick, command, key, TITLE, true);
    let clearing = name.is_some() && compact_button(ui, clear, "Clear", (key, "clear"), TITLE, true);
    (picking, clearing)
}

pub(super) fn plugin_switch(ui: &mut Ui, row: Rect, label: &str, id: &str, on: bool, enabled: bool) -> bool {
    let size = vec2(63.0, 28.0);
    let track = Rect::from_center_size(row.right_center() - vec2(size.x / 2.0, 0.0), size);
    let response = ui.interact(
        row,
        ui.scope_id().with(("plugin switch", id)),
        if enabled { Sense::click() } else { Sense::hover() },
    );
    response.widget_info(|| WidgetInfo::selected(Role::Switch, enabled && ui.is_enabled(), on, label));
    ui.scope(|ui| {
        if !enabled {
            ui.multiply_opacity(0.55);
        }
        crate::transform::switch(ui, track.min, on, id);
    });
    control_focus_ring(ui, track, &response);
    enabled && response.clicked()
}
