use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use chrono::{DateTime, Datelike, Local, NaiveTime, TimeDelta, Timelike};
use eframe::egui::{self, Color32, RichText, TextureHandle, Vec2, ViewportCommand};
use tray_icon::menu::{Menu, MenuEvent, MenuItem};
use tray_icon::{MouseButton, TrayIcon, TrayIconBuilder, TrayIconEvent};

use crate::i18n;
use crate::power::{self, PowerAction};
use crate::process_watch;
use crate::settings::{self, AppSettings};
use crate::updater::{self, UpdateInfo};

pub const APP_VERSION: &str = match option_env!("GOOT_VERSION") {
    Some(v) => v,
    None => env!("CARGO_PKG_VERSION"),
};

// Modern Slate + Semantic Palette (ui-ux-pro-max)
#[derive(Clone, Copy)]
struct Theme {
    sidebar_bg: Color32,
    sidebar_active: Color32,
    sidebar_text: Color32,
    sidebar_muted: Color32,
    bg_canvas: Color32,
    bg_card: Color32,
    bg_subtle: Color32,
    border_subtle: Color32,
    text_primary: Color32,
    text_muted: Color32,
    status_run_dot: Color32,
    status_run_bg: Color32,
    status_run_border: Color32,
    status_run_text: Color32,
    status_ready_dot: Color32,
    status_ready_bg: Color32,
    status_ready_border: Color32,
    status_ready_text: Color32,
}

impl Theme {
    fn from_dark(dark: bool) -> Self {
        if dark {
            Self::dark()
        } else {
            Self::light()
        }
    }

    fn dark() -> Self {
        Self {
            sidebar_bg: Color32::from_rgb(2, 6, 23),           // #020617 Slate-950
            sidebar_active: Color32::from_rgb(30, 41, 59),     // #1E293B Slate-800
            sidebar_text: Color32::from_rgb(203, 213, 225),    // #CBD5E1 Slate-300
            sidebar_muted: Color32::from_rgb(148, 163, 184),   // #94A3B8 Slate-400
            bg_canvas: Color32::from_rgb(11, 17, 32),          // #0B1120 Deep Slate
            bg_card: Color32::from_rgb(15, 23, 42),            // #0F172A Slate-900
            bg_subtle: Color32::from_rgb(30, 41, 59),          // #1E293B Slate-800
            border_subtle: Color32::from_rgb(51, 65, 85),      // #334155 Slate-700
            text_primary: Color32::from_rgb(248, 250, 252),    // #F8FAFC Slate-50
            text_muted: Color32::from_rgb(148, 163, 184),      // #94A3B8 Slate-400
            status_run_dot: Color32::from_rgb(239, 68, 68),    // #EF4444 Red-500
            status_run_bg: Color32::from_rgb(69, 10, 10),      // #450A0A Red-950
            status_run_border: Color32::from_rgb(153, 27, 27), // #991B1B Red-800
            status_run_text: Color32::from_rgb(252, 165, 165), // #FCA5A5 Red-300
            status_ready_dot: Color32::from_rgb(34, 197, 94),  // #22C55E Green-500
            status_ready_bg: Color32::from_rgb(5, 46, 22),     // #052E16 Green-950
            status_ready_border: Color32::from_rgb(22, 101, 52), // #166534 Green-800
            status_ready_text: Color32::from_rgb(134, 239, 172), // #86EFAC Green-300
        }
    }

    fn light() -> Self {
        Self {
            sidebar_bg: Color32::from_rgb(15, 23, 42),           // #0F172A Slate-900
            sidebar_active: Color32::from_rgb(30, 41, 59),       // #1E293B Slate-800
            sidebar_text: Color32::from_rgb(203, 213, 225),      // #CBD5E1 Slate-300
            sidebar_muted: Color32::from_rgb(100, 116, 139),     // #64748B Slate-500
            bg_canvas: Color32::from_rgb(248, 250, 252),         // #F8FAFC Slate-50
            bg_card: Color32::WHITE,
            bg_subtle: Color32::from_rgb(241, 245, 249),         // #F1F5F9 Slate-100
            border_subtle: Color32::from_rgb(226, 232, 240),     // #E2E8F0 Slate-200
            text_primary: Color32::from_rgb(15, 23, 42),         // #0F172A Slate-900
            text_muted: Color32::from_rgb(100, 116, 139),        // #64748B Slate-500
            status_run_dot: Color32::from_rgb(220, 38, 38),
            status_run_bg: Color32::from_rgb(254, 226, 226),
            status_run_border: Color32::from_rgb(252, 165, 165),
            status_run_text: Color32::from_rgb(185, 28, 28),
            status_ready_dot: Color32::from_rgb(16, 185, 129),
            status_ready_bg: Color32::from_rgb(209, 250, 229),
            status_ready_border: Color32::from_rgb(167, 243, 208),
            status_ready_text: Color32::from_rgb(4, 120, 87),
        }
    }
}

fn apply_theme_visuals(ctx: &egui::Context, dark: bool) {
    let t = Theme::from_dark(dark);
    let mut visuals = if dark {
        egui::Visuals::dark()
    } else {
        egui::Visuals::light()
    };
    visuals.panel_fill = t.bg_canvas;
    visuals.window_fill = t.bg_card;
    visuals.window_stroke = egui::Stroke::new(1.0_f32, t.border_subtle);
    visuals.extreme_bg_color = t.bg_subtle;
    visuals.widgets.inactive.bg_fill = t.bg_subtle;
    visuals.widgets.inactive.weak_bg_fill = t.bg_subtle;
    visuals.widgets.inactive.bg_stroke = egui::Stroke::new(1.0_f32, t.border_subtle);
    visuals.widgets.hovered.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248));
    visuals.widgets.active.bg_stroke = egui::Stroke::new(1.0_f32, Color32::from_rgb(56, 189, 248));
    if dark {
        visuals.hyperlink_color = Color32::from_rgb(56, 189, 248); // Sky-400
    }
    ctx.set_visuals(visuals);
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Countdown = 1,
    Schedule = 2,
    Weekly = 4,
    Process = 3,
    About = 5,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum AuthPurpose {
    StopTask,
    ExitApp,
}

#[derive(Default)]
struct TimerState {
    running: bool,
    mode: u8,
    target_time: Option<DateTime<Local>>,
    target_process: String,
    action: PowerAction,
    is_english: bool,
    warned_30s: bool,
    weekly_days: [bool; 7],
    weekly_hour: u32,
    weekly_minute: u32,
    just_stopped_non_weekly: bool,
}

impl Default for PowerAction {
    fn default() -> Self {
        Self::Shutdown
    }
}

pub struct GootApp {
    settings: AppSettings,
    startup_enabled: bool,
    tab: Tab,

    cd_h: i32,
    cd_m: i32,
    cd_s: i32,

    sch_h: i32,
    sch_m: i32,
    sch_s: i32,

    process_input: String,
    running_processes: Vec<String>,

    password_input: String,
    pending_auth: Option<AuthPurpose>,
    auth_input: String,

    show_donate: bool,
    checking_update: bool,
    update_rx: Option<std::sync::mpsc::Receiver<Option<UpdateInfo>>>,
    manual_update_check: bool,
    pending_update: Option<UpdateInfo>,
    updating_rx: Option<std::sync::mpsc::Receiver<bool>>,
    info_modal: Option<String>,

    timer: Arc<Mutex<TimerState>>,
    status_text: String,
    status_is_running: bool,

    hwnd: Arc<AtomicIsize>,
    allow_exit: Arc<AtomicBool>,
    exit_requested: Arc<AtomicBool>,
    pending_start_hide: bool,

    tex_vn: Option<TextureHandle>,
    tex_us: Option<TextureHandle>,
    tex_qr: Option<TextureHandle>,
    _tray: Option<TrayIcon>,
    mnu_open: MenuItem,
    mnu_exit: MenuItem,
}

impl GootApp {
    pub fn new(cc: &eframe::CreationContext<'_>, tray_icon: Option<tray_icon::Icon>) -> Self {
        let settings = settings::load();
        apply_theme_visuals(&cc.egui_ctx, settings.dark_mode);
        let startup_enabled = settings::is_startup_enabled();
        let now = Local::now();

        let tex_vn = load_flag_texture(&cc.egui_ctx, "flag_vn", include_bytes!("../assets/flag-vn.png"));
        let tex_us = load_flag_texture(&cc.egui_ctx, "flag_us", include_bytes!("../assets/flag-us.png"));
        let tex_qr = load_texture(&cc.egui_ctx, "qr", include_bytes!("../assets/qr.jpg"));

        let s = i18n::strings(settings.is_english);
        let mnu_open = MenuItem::new(s.tray_open, true, None);
        let mnu_exit = MenuItem::new(s.tray_exit, true, None);
        let menu = Menu::new();
        let _ = menu.append(&mnu_open);
        let _ = menu.append(&mnu_exit);

        let tray = tray_icon.and_then(|icon| {
            TrayIconBuilder::new()
                .with_menu(Box::new(menu))
                .with_tooltip("GOOT")
                .with_icon(icon)
                .build()
                .ok()
        });

        let hwnd = Arc::new(AtomicIsize::new(find_app_hwnd()));
        let allow_exit_flag = Arc::new(AtomicBool::new(false));
        let exit_req_flag = Arc::new(AtomicBool::new(false));

        let tray_ctx = cc.egui_ctx.clone();
        let tray_hwnd = Arc::clone(&hwnd);
        TrayIconEvent::set_event_handler(Some(move |ev: TrayIconEvent| {
            if matches!(
                ev,
                TrayIconEvent::DoubleClick {
                    button: MouseButton::Left,
                    ..
                }
            ) {
                win32_restore(resolve_hwnd(&tray_hwnd));
                restore_window(&tray_ctx);
            }
        }));

        let open_id = mnu_open.id().clone();
        let exit_id = mnu_exit.id().clone();
        let menu_ctx = cc.egui_ctx.clone();
        let menu_hwnd = Arc::clone(&hwnd);
        let menu_exit_req = Arc::clone(&exit_req_flag);
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            let h = resolve_hwnd(&menu_hwnd);
            if ev.id == open_id {
                win32_restore(h);
                restore_window(&menu_ctx);
            } else if ev.id == exit_id {
                menu_exit_req.store(true, Ordering::Relaxed);
                win32_restore(h);
                restore_window(&menu_ctx);
            }
        }));

        let timer = Arc::new(Mutex::new(TimerState {
            action: settings.action,
            is_english: settings.is_english,
            weekly_days: settings.weekly_days,
            weekly_hour: settings.weekly_hour,
            weekly_minute: settings.weekly_minute,
            ..Default::default()
        }));

        spawn_timer_thread(Arc::clone(&timer));

        let force_show = std::env::args().any(|a| a == "--show");
        let pending_start_hide = !force_show && settings.start_hidden;

        let mut app = Self {
            settings,
            startup_enabled,
            tab: Tab::Countdown,
            cd_h: 0,
            cd_m: 30,
            cd_s: 0,
            sch_h: now.hour() as i32,
            sch_m: now.minute() as i32,
            sch_s: 0,
            process_input: String::new(),
            running_processes: Vec::new(),
            password_input: String::new(),
            pending_auth: None,
            auth_input: String::new(),
            show_donate: false,
            checking_update: false,
            update_rx: None,
            manual_update_check: false,
            pending_update: None,
            updating_rx: None,
            info_modal: None,
            timer,
            status_text: s.ready.to_string(),
            status_is_running: false,
            hwnd,
            allow_exit: allow_exit_flag,
            exit_requested: exit_req_flag,
            pending_start_hide,
            tex_vn,
            tex_us,
            tex_qr,
            _tray: tray,
            mnu_open,
            mnu_exit,
        };

        if app.settings.is_weekly_active && app.settings.weekly_days.iter().any(|&d| d) {
            app.tab = Tab::Weekly;
            if let Some(next) = next_weekly_time(
                &app.settings.weekly_days,
                app.settings.weekly_hour,
                app.settings.weekly_minute,
            ) {
                app.start_task(4, Some(next), String::new());
            }
        } else {
            app.start_update_check(true);
        }

        app
    }

    fn start_update_check(&mut self, silent: bool) {
        if self.checking_update {
            return;
        }
        self.checking_update = true;
        self.manual_update_check = !silent;
        let (tx, rx) = std::sync::mpsc::channel();
        self.update_rx = Some(rx);
        std::thread::spawn(move || {
            let _ = tx.send(updater::check_for_update(APP_VERSION));
        });
    }

    fn poll_update_result(&mut self, ctx: &egui::Context) {
        if let Some(rx) = &self.updating_rx {
            if let Ok(ok) = rx.try_recv() {
                self.updating_rx = None;
                self.pending_update = None;
                if ok {
                    self.allow_exit.store(true, Ordering::Relaxed);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                } else {
                    let str_tbl = i18n::strings(self.settings.is_english);
                    self.info_modal = Some(str_tbl.msg_update_fail.to_string());
                }
            }
        }

        let Some(rx) = &self.update_rx else { return };
        let Ok(result) = rx.try_recv() else { return };
        self.checking_update = false;
        self.update_rx = None;

        let str_tbl = i18n::strings(self.settings.is_english);
        match result {
            Some(info) => {
                self.pending_update = Some(info);
            }
            None if self.manual_update_check => {
                self.info_modal = Some(str_tbl.msg_latest.to_string());
            }
            None => {}
        }
    }

    fn handle_tray_events(&mut self, ctx: &egui::Context) {
        if self.exit_requested.swap(false, Ordering::Relaxed) {
            if self.status_is_running && self.settings.use_password {
                win32_restore(self.hwnd.load(Ordering::Relaxed));
                restore_window(ctx);
                self.auth_input.clear();
                self.pending_auth = Some(AuthPurpose::ExitApp);
            } else {
                self.allow_exit.store(true, Ordering::Relaxed);
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
    }

    fn start_task(&mut self, mode: u8, target: Option<DateTime<Local>>, proc_name: String) {
        let s = i18n::strings(self.settings.is_english);
        if self.settings.use_password
            && self.password_input.is_empty()
            && self.settings.password_hash.is_empty()
        {
            self.info_modal = Some(s.msg_need_pass.to_string());
            return;
        }

        if !self.password_input.is_empty() {
            self.settings.password_hash = settings::hash_password(&self.password_input);
            self.password_input.clear();
        }
        self.settings.is_weekly_active = mode == 4;
        if mode == 4 {
            let _ = settings::set_startup(true);
            self.startup_enabled = true;
        }
        settings::save(&self.settings);

        {
            let mut st = self.timer.lock().unwrap();
            st.running = true;
            st.mode = mode;
            st.target_time = target;
            st.target_process = proc_name.clone();
            st.action = self.settings.action;
            st.is_english = self.settings.is_english;
            st.warned_30s = false;
            st.weekly_days = self.settings.weekly_days;
            st.weekly_hour = self.settings.weekly_hour;
            st.weekly_minute = self.settings.weekly_minute;
            st.just_stopped_non_weekly = false;
        }

        self.status_is_running = true;
        self.status_text = match (mode, target) {
            (3, _) => format!("{}: {}", s.watching, proc_name),
            (4, Some(t)) => format!("{}: {}", s.next_run, t.format("%d/%m %H:%M")),
            (_, Some(t)) => format!(
                "{} {}: {}",
                i18n::action_name(self.settings.is_english, self.settings.action),
                s.at_word,
                t.format("%H:%M:%S")
            ),
            _ => s.ready.to_string(),
        };
    }

    fn stop_task(&mut self) {
        {
            let mut st = self.timer.lock().unwrap();
            st.running = false;
            st.mode = 0;
            st.target_time = None;
            st.just_stopped_non_weekly = false;
        }
        self.status_is_running = false;
        self.settings.is_weekly_active = false;
        settings::save(&self.settings);
        self.status_text = i18n::strings(self.settings.is_english).ready.to_string();
    }

    fn trigger_active_start(&mut self) {
        let s = i18n::strings(self.settings.is_english);
        match self.tab {
            Tab::Countdown => {
                let total_secs = self.cd_h * 3600 + self.cd_m * 60 + self.cd_s;
                if total_secs <= 0 {
                    self.info_modal = Some(s.msg_cd_zero.to_string());
                    return;
                }
                let target = Local::now() + TimeDelta::seconds(i64::from(total_secs));
                self.start_task(1, Some(target), String::new());
            }
            Tab::Schedule => {
                let now = Local::now();
                let time = NaiveTime::from_hms_opt(
                    self.sch_h as u32,
                    self.sch_m as u32,
                    self.sch_s as u32,
                )
                .unwrap_or_default();
                let mut target = now.date_naive().and_time(time).and_local_timezone(Local).unwrap();
                if target < now {
                    target += TimeDelta::days(1);
                }
                self.start_task(2, Some(target), String::new());
            }
            Tab::Process => {
                let name = self
                    .process_input
                    .trim()
                    .trim_end_matches(".exe")
                    .trim_end_matches(".EXE")
                    .to_ascii_lowercase();
                if !name.is_empty() {
                    self.start_task(3, None, name);
                }
            }
            Tab::Weekly => {
                if !self.settings.weekly_days.iter().any(|&d| d) {
                    self.info_modal = Some(s.msg_pick_day.to_string());
                    return;
                }
                if let Some(next) = next_weekly_time(
                    &self.settings.weekly_days,
                    self.settings.weekly_hour,
                    self.settings.weekly_minute,
                ) {
                    self.start_task(4, Some(next), String::new());
                }
            }
            Tab::About => {}
        }
    }

    fn sync_timer_status(&mut self) {
        let mut st = self.timer.lock().unwrap();
        if st.just_stopped_non_weekly {
            st.just_stopped_non_weekly = false;
            drop(st);
            self.stop_task();
            return;
        }
        if st.running {
            self.status_is_running = true;
            if st.mode == 3 {
                let s = i18n::strings(self.settings.is_english);
                self.status_text = format!("{}: {}", s.watching, st.target_process);
            } else if let Some(target) = st.target_time {
                let rem = (target - Local::now()).num_seconds().max(0);
                let days = rem / 86400;
                let h = (rem % 86400) / 3600;
                let m = (rem % 3600) / 60;
                let sec = rem % 60;
                let s = i18n::strings(self.settings.is_english);
                self.status_text = if st.mode == 4 && days > 0 {
                    format!("{}: {days}.{h:02}:{m:02}:{sec:02}", s.remaining)
                } else {
                    format!("{}: {h:02}:{m:02}:{sec:02}", s.remaining)
                };
            }
        }
    }
}

impl eframe::App for GootApp {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        let hwnd = resolve_hwnd(&self.hwnd);

        if self.pending_start_hide {
            self.pending_start_hide = false;
            win32_hide(hwnd);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        if ctx.input(|i| i.viewport().close_requested()) && !self.allow_exit.load(Ordering::Relaxed) {
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            win32_hide(self.hwnd.load(Ordering::Relaxed));
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
            win32_hide(self.hwnd.load(Ordering::Relaxed));
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }

        self.handle_tray_events(ctx);
        self.poll_update_result(ctx);
        self.sync_timer_status();
        ctx.request_repaint_after(Duration::from_secs(1));

        let s = i18n::strings(self.settings.is_english);
        let en = self.settings.is_english;
        let on_about = self.tab == Tab::About;
        let theme = Theme::from_dark(self.settings.dark_mode);

        // 1. Left Dark Sidebar Navigation
        egui::SidePanel::left("sidebar")
            .exact_width(176.0)
            .resizable(false)
            .frame(egui::Frame::NONE.fill(theme.sidebar_bg).inner_margin(egui::Margin::symmetric(12, 16)))
            .show(ctx, |ui| {
                // Brand Header
                ui.horizontal(|ui| {
                    ui.label(RichText::new("GOOT").size(20.0).strong().color(Color32::WHITE));
                    egui::Frame::NONE
                        .fill(theme.sidebar_active)
                        .corner_radius(4.0_f32)
                        .inner_margin(egui::Margin::symmetric(6, 2))
                        .show(ui, |ui| {
                            ui.label(RichText::new(format!("v{APP_VERSION}")).size(10.5).color(theme.sidebar_text));
                        });
                });
                ui.label(RichText::new("Get Off On Time").size(11.0).color(theme.sidebar_muted));
                ui.add_space(18.0);

                // Mode Nav Items
                for (tab, label) in [
                    (Tab::Countdown, s.tab_countdown),
                    (Tab::Schedule, s.tab_schedule),
                    (Tab::Weekly, s.tab_weekly),
                    (Tab::Process, s.tab_process),
                ] {
                    if sidebar_item(ui, self.tab == tab, label, &theme) {
                        self.try_switch_tab(tab, s.msg_running_tab);
                    }
                    ui.add_space(4.0);
                }

                ui.add_space(8.0);
                ui.separator();
                ui.add_space(8.0);
                if sidebar_item(ui, self.tab == Tab::About, s.tab_about, &theme) {
                    self.try_switch_tab(Tab::About, s.msg_running_tab);
                }

                // Footer: Language + Theme (50/50 on one row) + Live Clock
                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 6.0;
                        let btn_w = 73.0;
                        let flag = if en { self.tex_us.as_ref() } else { self.tex_vn.as_ref() };
                        let lang_label = if en { "EN" } else { "VN" };
                        if sidebar_lang_button(ui, btn_w, flag, lang_label, &theme) {
                            self.settings.is_english = !self.settings.is_english;
                            settings::save(&self.settings);
                            let ns = i18n::strings(self.settings.is_english);
                            self.mnu_open.set_text(ns.tray_open);
                            self.mnu_exit.set_text(ns.tray_exit);
                            self.timer.lock().unwrap().is_english = self.settings.is_english;
                            if !self.status_is_running {
                                self.status_text = ns.ready.to_string();
                            }
                        }

                        let theme_label = if self.settings.dark_mode {
                            s.theme_dark
                        } else {
                            s.theme_light
                        };
                        if sidebar_theme_button(ui, btn_w, self.settings.dark_mode, theme_label, &theme) {
                            self.settings.dark_mode = !self.settings.dark_mode;
                            settings::save(&self.settings);
                            apply_theme_visuals(ctx, self.settings.dark_mode);
                        }
                    });

                    ui.add_space(8.0);
                    ui.label(
                        RichText::new(Local::now().format("%H:%M:%S").to_string())
                            .size(18.0)
                            .monospace()
                            .strong()
                            .color(Color32::WHITE),
                    );
                });
            });

        // 2. Bottom Unified Action Bar (only on action tabs, never overlaps!)
        if !on_about {
            egui::TopBottomPanel::bottom("action_bar")
                .frame(
                    egui::Frame::NONE
                        .fill(theme.bg_card)
                        .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                        .inner_margin(egui::Margin::symmetric(18, 12)),
                )
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        // Left: Power Action + Inline Password Lock
                        ui.vertical(|ui| {
                            ui.add_enabled_ui(!self.status_is_running, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new(s.action_label).size(12.0).color(theme.text_muted));
                                    egui::ComboBox::from_id_salt("action_combo")
                                        .selected_text(i18n::action_name(en, self.settings.action))
                                        .width(120.0)
                                        .show_ui(ui, |ui| {
                                            for act in PowerAction::ALL {
                                                if ui
                                                    .selectable_value(
                                                        &mut self.settings.action,
                                                        act,
                                                        i18n::action_name(en, act),
                                                    )
                                                    .changed()
                                                {
                                                    settings::save(&self.settings);
                                                }
                                            }
                                        });
                                });
                                ui.add_space(4.0);
                                ui.horizontal(|ui| {
                                    if ui.checkbox(&mut self.settings.use_password, s.use_password).changed() {
                                        settings::save(&self.settings);
                                    }
                                    if self.settings.use_password {
                                        let hint = if !self.settings.password_hash.is_empty() {
                                            "••••••"
                                        } else {
                                            ""
                                        };
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.password_input)
                                                .password(true)
                                                .hint_text(hint)
                                                .desired_width(120.0),
                                        );
                                    }
                                });
                            });
                        });

                        // Right: Primary Start/Schedule OR Red Stop button (never both!)
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let (btn_text, btn_color) = if self.status_is_running {
                                (s.btn_stop_now, Color32::from_rgb(220, 38, 38))
                            } else {
                                active_tab_button_style(self.tab, s)
                            };
                            if colored_button(ui, btn_text, btn_color, Vec2::new(150.0, 42.0)).clicked() {
                                if self.status_is_running {
                                    if self.settings.use_password {
                                        self.auth_input.clear();
                                        self.pending_auth = Some(AuthPurpose::StopTask);
                                    } else {
                                        self.stop_task();
                                    }
                                } else {
                                    self.trigger_active_start();
                                }
                            }
                        });
                    });
                });
        }

        // 3. Right Main Workspace
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(theme.bg_canvas).inner_margin(egui::Margin::same(18)))
            .show(ctx, |ui| {
                // Header: Title + Status Pill
                ui.horizontal(|ui| {
                    let (title, subtitle) = tab_header(self.tab, s, en);
                    ui.vertical(|ui| {
                        ui.label(RichText::new(title).size(18.0).strong().color(theme.text_primary));
                        ui.label(RichText::new(subtitle).size(12.0).color(theme.text_muted));
                    });
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        let (dot_col, pill_bg, pill_border, txt_col) = if self.status_is_running {
                            (
                                theme.status_run_dot,
                                theme.status_run_bg,
                                theme.status_run_border,
                                theme.status_run_text,
                            )
                        } else {
                            (
                                theme.status_ready_dot,
                                theme.status_ready_bg,
                                theme.status_ready_border,
                                theme.status_ready_text,
                            )
                        };
                        egui::Frame::NONE
                            .fill(pill_bg)
                            .stroke(egui::Stroke::new(1.0_f32, pill_border))
                            .corner_radius(12.0_f32)
                            .inner_margin(egui::Margin::symmetric(10, 4))
                            .show(ui, |ui| {
                                ui.horizontal(|ui| {
                                    ui.label(RichText::new("●").size(10.0).color(dot_col));
                                    ui.label(RichText::new(&self.status_text).size(12.0).strong().color(txt_col));
                                });
                            });
                    });
                });

                ui.add_space(14.0);

                // Elevated Workspace Card
                egui::Frame::NONE
                    .fill(theme.bg_card)
                    .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                    .corner_radius(12.0_f32)
                    .inner_margin(egui::Margin::same(20))
                    .show(ui, |ui| {
                        ui.set_min_size(ui.available_size());
                        match self.tab {
                            Tab::Countdown => {
                                ui.add_enabled_ui(!self.status_is_running, |ui| {
                                    ui.add_space(16.0);
                                    centered_time_row(
                                        ui,
                                        &mut self.cd_h,
                                        99,
                                        &mut self.cd_m,
                                        59,
                                        Some((&mut self.cd_s, 59)),
                                        en,
                                        &theme,
                                    );
                                    ui.add_space(20.0);
                                    ui.horizontal(|ui| {
                                        let pad = ((ui.available_width() - 252.0) / 2.0).max(0.0);
                                        ui.add_space(pad);
                                        for (label, mins) in [("15m", 15), ("30m", 30), ("1h", 60), ("2h", 120)] {
                                            let pill = egui::Button::new(RichText::new(label).size(12.0).color(theme.text_primary))
                                                .fill(theme.bg_subtle)
                                                .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                                                .corner_radius(14.0_f32)
                                                .min_size(Vec2::new(56.0, 28.0));
                                            if ui.add(pill).clicked() {
                                                self.cd_h = mins / 60;
                                                self.cd_m = mins % 60;
                                                self.cd_s = 0;
                                            }
                                        }
                                    });
                                });
                            }
                            Tab::Schedule => {
                                ui.add_enabled_ui(!self.status_is_running, |ui| {
                                    ui.add_space(28.0);
                                    centered_time_row(
                                        ui,
                                        &mut self.sch_h,
                                        23,
                                        &mut self.sch_m,
                                        59,
                                        Some((&mut self.sch_s, 59)),
                                        en,
                                        &theme,
                                    );
                                    ui.add_space(16.0);
                                    ui.vertical_centered(|ui| {
                                        let note = if en {
                                            "If the selected time has passed today, it schedules for tomorrow."
                                        } else {
                                            "Nếu mốc giờ đã qua trong ngày, lịch sẽ tự đặt sang ngày mai."
                                        };
                                        ui.label(RichText::new(note).size(12.0).color(theme.text_muted));
                                    });
                                });
                            }
                            Tab::Weekly => {
                                ui.add_enabled_ui(!self.status_is_running, |ui| {
                                    // 7 Horizontal Day Pills
                                    let short_days = if en {
                                        ["Sun", "Mon", "Tue", "Wed", "Thu", "Fri", "Sat"]
                                    } else {
                                        ["CN", "T2", "T3", "T4", "T5", "T6", "T7"]
                                    };
                                    ui.horizontal(|ui| {
                                        let total_w = 7.0 * 54.0 + 6.0 * 6.0;
                                        let pad = ((ui.available_width() - total_w) / 2.0).max(0.0);
                                        ui.add_space(pad);
                                        ui.spacing_mut().item_spacing.x = 6.0;
                                        for (i, label) in short_days.iter().enumerate() {
                                            let on = self.settings.weekly_days[i];
                                            let accent = Color32::from_rgb(124, 58, 237);
                                            let txt = if on {
                                                RichText::new(*label).color(Color32::WHITE).strong()
                                            } else {
                                                RichText::new(*label).color(theme.text_primary)
                                            };
                                            let pill = egui::Button::new(txt)
                                                .fill(if on { accent } else { theme.bg_subtle })
                                                .stroke(egui::Stroke::new(1.0_f32, if on { accent } else { theme.border_subtle }))
                                                .corner_radius(8.0_f32)
                                                .min_size(Vec2::new(54.0, 32.0));
                                            if ui.add(pill).clicked() {
                                                self.settings.weekly_days[i] = !on;
                                            }
                                        }
                                    });

                                    ui.add_space(8.0);
                                    ui.horizontal(|ui| {
                                        let pad = ((ui.available_width() - 160.0) / 2.0).max(0.0);
                                        ui.add_space(pad);
                                        let all_on = self.settings.weekly_days.iter().all(|&d| d);
                                        let all_btn = egui::Button::new(
                                            RichText::new(s.select_all).size(11.5).color(theme.text_primary),
                                        )
                                        .fill(theme.bg_subtle)
                                        .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                                        .corner_radius(10.0_f32);
                                        if ui.add(all_btn).clicked() {
                                            self.settings.weekly_days = [!all_on; 7];
                                        }
                                        let mf_label = if en { "Mon-Fri" } else { "T2-T6" };
                                        let mf_btn = egui::Button::new(
                                            RichText::new(mf_label).size(11.5).color(theme.text_primary),
                                        )
                                        .fill(theme.bg_subtle)
                                        .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                                        .corner_radius(10.0_f32);
                                        if ui.add(mf_btn).clicked() {
                                            self.settings.weekly_days = [false, true, true, true, true, true, false];
                                        }
                                    });

                                    ui.add_space(16.0);
                                    let mut h = self.settings.weekly_hour as i32;
                                    let mut m = self.settings.weekly_minute as i32;
                                    centered_time_row(ui, &mut h, 23, &mut m, 59, None, en, &theme);
                                    self.settings.weekly_hour = h as u32;
                                    self.settings.weekly_minute = m as u32;
                                });
                            }
                            Tab::Process => {
                                ui.add_enabled_ui(!self.status_is_running, |ui| {
                                    ui.add_space(20.0);
                                    ui.label(RichText::new(s.process_hint).color(theme.text_muted));
                                    ui.add_space(10.0);
                                    ui.horizontal(|ui| {
                                        ui.add(
                                            egui::TextEdit::singleline(&mut self.process_input)
                                                .desired_width(235.0),
                                        );
                                        egui::ComboBox::from_id_salt("proc_pick")
                                            .selected_text(s.pick_process)
                                            .width(155.0)
                                            .show_ui(ui, |ui| {
                                                if self.running_processes.is_empty() {
                                                    self.running_processes = process_watch::list_running_processes();
                                                }
                                                for name in &self.running_processes {
                                                    if ui.selectable_label(false, name).clicked() {
                                                        self.process_input = name.clone();
                                                    }
                                                }
                                            });
                                        if ui.button("↻").clicked() {
                                            self.running_processes = process_watch::list_running_processes();
                                        }
                                    });
                                    ui.add_space(16.0);
                                    let note = if en {
                                        "Action triggers immediately when this process is detected."
                                    } else {
                                        "Hành động sẽ kích hoạt ngay khi phát hiện tiến trình này chạy."
                                    };
                                    ui.label(RichText::new(note).size(12.0).color(theme.text_muted));
                                });
                            }
                            Tab::About => {
                                ui.vertical_centered(|ui| {
                                    ui.add_space(8.0);
                                    ui.label(
                                        RichText::new("GOOT - Get Off On Time")
                                            .strong()
                                            .size(20.0)
                                            .color(theme.text_primary),
                                    );
                                    ui.label(
                                        RichText::new(format!("{} {}", s.version_prefix, APP_VERSION))
                                            .color(theme.text_muted)
                                            .size(13.0),
                                    );
                                    ui.add_space(16.0);
                                    let link_pad = ((ui.available_width() - 262.0) / 2.0).max(0.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(link_pad);
                                        let (btn_bg, btn_border, btn_txt) = if self.settings.dark_mode {
                                            (
                                                Color32::from_rgb(241, 245, 249), // #F1F5F9 light slate
                                                Color32::from_rgb(203, 213, 225), // #CBD5E1 slate-300
                                                Color32::from_rgb(15, 23, 42),    // #0F172A dark text
                                            )
                                        } else {
                                            (
                                                Color32::from_rgb(49, 46, 129),   // #312E81 indigo
                                                Color32::from_rgb(167, 139, 250), // #A78BFA pastel violet
                                                Color32::from_rgb(221, 214, 254), // #DDD6FE lavender text
                                            )
                                        };
                                        let link_btn = |text: &str| {
                                            egui::Button::new(
                                                RichText::new(text).size(11.5).strong().color(btn_txt),
                                            )
                                            .fill(btn_bg)
                                            .stroke(egui::Stroke::new(1.0_f32, btn_border))
                                            .corner_radius(7.0_f32)
                                        };
                                        if ui.add_sized([126.0, 28.0], link_btn(s.homepage)).clicked() {
                                            ctx.open_url(egui::OpenUrl::new_tab(
                                                "https://toanbbpro.github.io/GOOT/",
                                            ));
                                        }
                                        ui.add_space(10.0);
                                        if ui.add_sized([126.0, 28.0], link_btn(s.author)).clicked() {
                                            ctx.open_url(egui::OpenUrl::new_tab(
                                                "https://www.facebook.com/toanbb.pro/",
                                            ));
                                        }
                                    });
                                    ui.add_space(18.0);
                                    let pad = ((ui.available_width() - 372.0) / 2.0).max(0.0);
                                    ui.horizontal(|ui| {
                                        ui.add_space(pad);
                                        let upd_label = if self.checking_update {
                                            s.checking
                                        } else {
                                            s.check_update
                                        };
                                        ui.add_enabled_ui(!self.checking_update, |ui| {
                                            if colored_button(
                                                ui,
                                                upd_label,
                                                Color32::from_rgb(37, 99, 235),
                                                Vec2::new(180.0, 38.0),
                                            )
                                            .clicked()
                                            {
                                                self.start_update_check(false);
                                            }
                                        });
                                        ui.add_space(12.0);
                                        if colored_button(
                                            ui,
                                            s.donate,
                                            Color32::from_rgb(120, 53, 15),
                                            Vec2::new(180.0, 38.0),
                                        )
                                        .clicked()
                                        {
                                            self.show_donate = true;
                                        }
                                    });
                                });
                                ui.with_layout(egui::Layout::bottom_up(egui::Align::Min), |ui| {
                                    ui.add_enabled_ui(!self.status_is_running, |ui| {
                                        ui.horizontal(|ui| {
                                            if ui.checkbox(&mut self.startup_enabled, s.start_with_win).changed() {
                                                let _ = settings::set_startup(self.startup_enabled);
                                            }
                                            ui.add_space(16.0);
                                            if ui.checkbox(&mut self.settings.start_hidden, s.start_hidden).changed() {
                                                settings::save(&self.settings);
                                            }
                                        });
                                    });
                                });
                            }
                        }
                    });
            });

        // Dim backdrop when any modal is active
        let has_modal = self.pending_auth.is_some()
            || self.pending_update.is_some()
            || self.info_modal.is_some()
            || self.show_donate;
        if has_modal {
            egui::Area::new(egui::Id::new("modal_backdrop"))
                .order(egui::Order::Middle)
                .fixed_pos(egui::pos2(0.0, 0.0))
                .show(ctx, |ui| {
                    let screen = ctx.screen_rect();
                    let resp = ui.allocate_rect(screen, egui::Sense::click());
                    ui.painter().rect_filled(screen, 0.0_f32, Color32::from_black_alpha(130));
                    let _ = resp;
                });
        }

        let modal_frame = egui::Frame::NONE
            .fill(theme.bg_card)
            .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
            .corner_radius(12.0_f32)
            .inner_margin(egui::Margin::same(20))
            .shadow(egui::Shadow {
                offset: [0, 8],
                blur: 24,
                spread: 0,
                color: Color32::from_black_alpha(90),
            });

        // Update modal
        if let Some(info) = self.pending_update.clone() {
            let is_downloading = self.updating_rx.is_some();
            let enter_pressed = !is_downloading && self.info_modal.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Enter));
            let esc_pressed = !is_downloading && self.info_modal.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Escape));

            egui::Window::new("update_modal")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Foreground)
                .frame(modal_frame)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(340.0, 0.0))
                .show(ctx, |ui| {
                    ui.horizontal(|ui| {
                        ui.label(
                            RichText::new(s.update_title)
                                .size(16.0)
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.add_space(6.0);
                        egui::Frame::NONE
                            .fill(Color32::from_rgb(19, 78, 74))
                            .stroke(egui::Stroke::new(1.0_f32, Color32::from_rgb(45, 212, 191)))
                            .corner_radius(6.0_f32)
                            .inner_margin(egui::Margin::symmetric(7, 2))
                            .show(ui, |ui| {
                                ui.label(
                                    RichText::new(format!("v{}", info.version))
                                        .size(11.0)
                                        .strong()
                                        .color(Color32::from_rgb(153, 246, 228)),
                                );
                            });
                    });
                    ui.add_space(10.0);
                    if is_downloading {
                        ui.horizontal(|ui| {
                            ui.spinner();
                            ui.add_space(6.0);
                            ui.label(RichText::new(s.updating).size(13.0).color(theme.text_muted));
                        });
                    } else {
                        ui.label(
                            RichText::new(s.msg_update_avail)
                                .size(13.0)
                                .color(theme.text_muted),
                        );
                        ui.add_space(18.0);
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            let cancel_btn = egui::Button::new(
                                RichText::new(s.cancel).size(12.5).color(theme.text_primary),
                            )
                            .fill(theme.bg_subtle)
                            .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                            .corner_radius(8.0_f32);
                            if ui.add_sized([84.0, 32.0], cancel_btn).clicked() || esc_pressed {
                                self.pending_update = None;
                            }
                            ui.add_space(8.0);
                            if colored_button(
                                ui,
                                s.update_now,
                                Color32::from_rgb(37, 99, 235),
                                Vec2::new(124.0, 32.0),
                            )
                            .clicked()
                                || enter_pressed
                            {
                                if self.status_is_running {
                                    self.pending_update = None;
                                    self.info_modal = Some(s.msg_update_stop_first.to_string());
                                } else {
                                    let (tx, rx) = std::sync::mpsc::channel();
                                    self.updating_rx = Some(rx);
                                    let url = info.download_url.clone();
                                    std::thread::spawn(move || {
                                        let _ = tx.send(updater::download_and_apply(&url));
                                    });
                                }
                            }
                        });
                    }
                });
        }

        // Password modal
        if let Some(purpose) = self.pending_auth {
            let enter_pressed = self.info_modal.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Enter));
            let esc_pressed = self.info_modal.is_none()
                && ctx.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Window::new("auth_modal")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Foreground)
                .frame(modal_frame)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(300.0, 0.0))
                .show(ctx, |ui| {
                    let (title, desc) = match (purpose, en) {
                        (AuthPurpose::StopTask, true) => {
                            ("Password Required", "Enter password to stop the active task.")
                        }
                        (AuthPurpose::StopTask, false) => {
                            ("Xác nhận mật khẩu", "Nhập mật khẩu để dừng tác vụ đang chạy.")
                        }
                        (AuthPurpose::ExitApp, true) => {
                            ("Password Required", "Enter password to exit GOOT.")
                        }
                        (AuthPurpose::ExitApp, false) => {
                            ("Xác nhận mật khẩu", "Nhập mật khẩu để thoát ứng dụng.")
                        }
                    };
                    ui.label(
                        RichText::new(title)
                            .size(15.5)
                            .strong()
                            .color(theme.text_primary),
                    );
                    ui.add_space(4.0);
                    ui.label(RichText::new(desc).size(12.0).color(theme.text_muted));
                    ui.add_space(12.0);
                    let resp = ui.add(
                        egui::TextEdit::singleline(&mut self.auth_input)
                            .password(true)
                            .hint_text("••••••")
                            .margin(egui::Margin::symmetric(10, 8))
                            .desired_width(f32::INFINITY),
                    );
                    if self.info_modal.is_none() && !resp.has_focus() {
                        resp.request_focus();
                    }
                    ui.add_space(14.0);
                    let btn_w = (ui.available_width() - 8.0) / 2.0;
                    ui.horizontal(|ui| {
                        ui.spacing_mut().item_spacing.x = 8.0;
                        if colored_button(
                            ui,
                            s.ok,
                            Color32::from_rgb(37, 99, 235),
                            Vec2::new(btn_w, 34.0),
                        )
                        .clicked()
                            || enter_pressed
                        {
                            if settings::verify_password(&self.auth_input, &self.settings.password_hash) {
                                self.pending_auth = None;
                                self.auth_input.clear();
                                match purpose {
                                    AuthPurpose::StopTask => self.stop_task(),
                                    AuthPurpose::ExitApp => {
                                        self.allow_exit.store(true, Ordering::Relaxed);
                                        ctx.send_viewport_cmd(ViewportCommand::Close);
                                    }
                                }
                            } else {
                                self.auth_input.clear();
                                self.info_modal = Some(s.msg_wrong_pass.to_string());
                            }
                        }
                        let cancel_btn = egui::Button::new(
                            RichText::new(s.cancel).size(12.5).color(theme.text_primary),
                        )
                        .fill(theme.bg_subtle)
                        .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                        .corner_radius(8.0_f32);
                        if ui.add_sized([btn_w, 34.0], cancel_btn).clicked() || esc_pressed {
                            self.pending_auth = None;
                            self.auth_input.clear();
                        }
                    });
                });
        }

        // Donate modal
        if self.show_donate {
            let esc_pressed = ctx.input(|i| i.key_pressed(egui::Key::Escape));
            egui::Window::new("donate_modal")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Foreground)
                .frame(modal_frame)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .show(ctx, |ui| {
                    ui.vertical_centered(|ui| {
                        ui.label(
                            RichText::new(s.donate)
                                .size(15.0)
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.add_space(10.0);
                        if let Some(tex) = &self.tex_qr {
                            ui.image((tex.id(), Vec2::new(210.0, 210.0)));
                        }
                        ui.add_space(8.0);
                        ui.label(
                            RichText::new("TP BANK: 03024836402\nContent: Buy coffee")
                                .strong()
                                .color(theme.text_primary),
                        );
                        ui.add_space(12.0);
                        let close_btn = egui::Button::new(
                            RichText::new(s.close).size(12.5).color(theme.text_primary),
                        )
                        .fill(theme.bg_subtle)
                        .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                        .corner_radius(8.0_f32);
                        if ui.add_sized([100.0, 30.0], close_btn).clicked() || esc_pressed {
                            self.show_donate = false;
                        }
                    });
                });
        }

        // Info / Notice modal (replaces native Win32 MessageBox)
        if let Some(msg) = self.info_modal.clone() {
            let dismiss = ctx.input(|i| {
                i.key_pressed(egui::Key::Enter) || i.key_pressed(egui::Key::Escape)
            });
            egui::Window::new("info_modal")
                .title_bar(false)
                .collapsible(false)
                .resizable(false)
                .order(egui::Order::Tooltip)
                .frame(modal_frame)
                .anchor(egui::Align2::CENTER_CENTER, Vec2::ZERO)
                .fixed_size(Vec2::new(320.0, 0.0))
                .show(ctx, |ui| {
                    ui.label(
                        RichText::new(s.notice_title)
                            .size(15.0)
                            .strong()
                            .color(theme.text_primary),
                    );
                    ui.add_space(8.0);
                    ui.label(RichText::new(msg).size(13.0).color(theme.text_muted));
                    ui.add_space(16.0);
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        if colored_button(
                            ui,
                            s.ok,
                            Color32::from_rgb(37, 99, 235),
                            Vec2::new(88.0, 30.0),
                        )
                        .clicked()
                            || dismiss
                        {
                            self.info_modal = None;
                        }
                    });
                });
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        settings::save(&self.settings);
    }
}

impl GootApp {
    fn try_switch_tab(&mut self, tab: Tab, running_msg: &str) {
        if self.status_is_running
            && tab != Tab::About
            && (tab as u8) != self.timer.lock().unwrap().mode
        {
            self.info_modal = Some(running_msg.to_string());
        } else {
            self.tab = tab;
        }
    }
}

fn sidebar_item(ui: &mut egui::Ui, active: bool, label: &str, theme: &Theme) -> bool {
    let size = Vec2::new(152.0, 34.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let accent = Color32::from_rgb(56, 189, 248); // Unified Sky-400 active border
        let fill = if active {
            theme.sidebar_active
        } else if hovered {
            Color32::from_rgba_unmultiplied(30, 41, 59, 140)
        } else {
            Color32::TRANSPARENT
        };
        let stroke = if active {
            egui::Stroke::new(1.0_f32, accent)
        } else {
            egui::Stroke::NONE
        };
        let painter = ui.painter();
        painter.rect(rect, 8.0_f32, fill, stroke, egui::StrokeKind::Inside);

        let text_col = if active {
            Color32::WHITE
        } else {
            theme.sidebar_text
        };
        painter.text(
            egui::pos2(rect.left() + 14.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(13.5),
            text_col,
        );
    }
    response.clicked()
}

fn sidebar_theme_button(
    ui: &mut egui::Ui,
    width: f32,
    dark_mode: bool,
    label: &str,
    theme: &Theme,
) -> bool {
    let size = Vec2::new(width, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let bg = theme.sidebar_active;
        let stroke_col = if hovered {
            Color32::from_rgb(56, 189, 248)
        } else {
            theme.border_subtle
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            6.0_f32,
            bg,
            egui::Stroke::new(1.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );

        let icon_center = egui::pos2(rect.left() + 16.0, rect.center().y);
        if dark_mode {
            // Crisp vector crescent moon (font-independent)
            painter.circle_filled(icon_center, 5.4, Color32::from_rgb(147, 197, 253));
            painter.circle_filled(icon_center + Vec2::new(2.6, -1.7), 4.6, bg);
        } else {
            // Crisp vector sun with 8 rays
            let sun_col = Color32::from_rgb(251, 191, 36);
            painter.circle_filled(icon_center, 3.0, sun_col);
            for i in 0..8 {
                let angle = (i as f32) * std::f32::consts::FRAC_PI_4;
                let dir = Vec2::new(angle.cos(), angle.sin());
                painter.line_segment(
                    [icon_center + dir * 4.5, icon_center + dir * 6.4],
                    egui::Stroke::new(1.3_f32, sun_col),
                );
            }
        }

        painter.text(
            egui::pos2(rect.left() + 29.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.5),
            theme.sidebar_text,
        );
    }
    response.clicked()
}

fn sidebar_lang_button(
    ui: &mut egui::Ui,
    width: f32,
    flag: Option<&TextureHandle>,
    label: &str,
    theme: &Theme,
) -> bool {
    let size = Vec2::new(width, 28.0);
    let (rect, response) = ui.allocate_exact_size(size, egui::Sense::click());
    if ui.is_rect_visible(rect) {
        let hovered = response.hovered();
        let stroke_col = if hovered {
            Color32::from_rgb(56, 189, 248)
        } else {
            theme.border_subtle
        };
        let painter = ui.painter();
        painter.rect(
            rect,
            6.0_f32,
            theme.sidebar_active,
            egui::Stroke::new(1.0_f32, stroke_col),
            egui::StrokeKind::Inside,
        );

        if let Some(tex) = flag {
            let flag_size = Vec2::new(22.0, 15.0);
            let flag_rect = egui::Rect::from_center_size(
                egui::pos2(rect.left() + 20.0, rect.center().y),
                flag_size,
            );
            painter.image(
                tex.id(),
                flag_rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }

        painter.text(
            egui::pos2(rect.left() + 38.0, rect.center().y),
            egui::Align2::LEFT_CENTER,
            label,
            egui::FontId::proportional(11.5),
            theme.sidebar_text,
        );
    }
    response.clicked()
}

fn tab_header(tab: Tab, s: &i18n::Strings, en: bool) -> (&'static str, &'static str) {
    match (tab, en) {
        (Tab::Countdown, true) => (s.tab_countdown, "Run power action after a countdown timer"),
        (Tab::Countdown, false) => (s.tab_countdown, "Thực hiện hành động sau khi hết thời gian đếm ngược"),
        (Tab::Schedule, true) => (s.tab_schedule, "Run power action at a specific time of day"),
        (Tab::Schedule, false) => (s.tab_schedule, "Tự động thực hiện hành động vào đúng mốc giờ đã chọn"),
        (Tab::Weekly, true) => (s.tab_weekly, "Repeat automatically on selected days of the week"),
        (Tab::Weekly, false) => (s.tab_weekly, "Lặp lại tự động theo các ngày trong tuần đã chọn"),
        (Tab::Process, true) => (s.tab_process, "Trigger power action when a target app opens"),
        (Tab::Process, false) => (s.tab_process, "Kích hoạt hành động ngay khi ứng dụng được mở"),
        (Tab::About, true) => (s.tab_about, "App info, startup settings, and updates"),
        (Tab::About, false) => (s.tab_about, "Thông tin phần mềm, khởi động cùng Windows và cập nhật"),
    }
}

fn spawn_timer_thread(timer: Arc<Mutex<TimerState>>) {
    std::thread::spawn(move || loop {
        std::thread::sleep(Duration::from_secs(1));
        let mut action_to_run: Option<PowerAction> = None;
        let mut balloon_msg: Option<String> = None;

        {
            let mut st = timer.lock().unwrap();
            if !st.running {
                continue;
            }
            if st.mode == 3 {
                if process_watch::is_process_running(&st.target_process) {
                    st.running = false;
                    st.mode = 0;
                    st.just_stopped_non_weekly = true;
                    action_to_run = Some(st.action);
                }
            } else if let Some(target) = st.target_time {
                let rem = (target - Local::now()).num_seconds();
                if rem <= 0 {
                    let is_weekly = st.mode == 4;
                    if !is_weekly {
                        st.running = false;
                        st.mode = 0;
                        st.target_time = None;
                        st.just_stopped_non_weekly = true;
                    } else {
                        st.target_time = next_weekly_time(&st.weekly_days, st.weekly_hour, st.weekly_minute);
                        st.warned_30s = false;
                    }
                    action_to_run = Some(st.action);
                } else if rem <= 30 && !st.warned_30s {
                    st.warned_30s = true;
                    let s = i18n::strings(st.is_english);
                    balloon_msg = Some(format!(
                        "{} {}",
                        i18n::action_name(st.is_english, st.action),
                        s.msg_in_30s
                    ));
                }
            }
        }

        if let Some(msg) = balloon_msg {
            power::show_balloon("GOOT", &msg);
        }
        if let Some(act) = action_to_run {
            let _ = power::execute(act);
        }
    });
}

fn next_weekly_time(days: &[bool; 7], hour: u32, minute: u32) -> Option<DateTime<Local>> {
    let now = Local::now();
    let time = NaiveTime::from_hms_opt(hour, minute, 0)?;
    let mut check = now.date_naive();
    for i in 0..8 {
        let dt = check.and_time(time).and_local_timezone(Local).single()?;
        if i == 0 && dt < now {
            check = check.succ_opt()?;
            continue;
        }
        let weekday_idx = dt.weekday().num_days_from_sunday() as usize;
        if days[weekday_idx] {
            return Some(dt);
        }
        check = check.succ_opt()?;
    }
    None
}

fn active_tab_button_style(tab: Tab, s: &i18n::Strings) -> (&'static str, Color32) {
    match tab {
        Tab::Countdown => (s.btn_start_cd, Color32::from_rgb(13, 148, 136)),
        Tab::Schedule => (s.btn_start_time, Color32::from_rgb(37, 99, 235)),
        Tab::Weekly => (s.btn_start_weekly, Color32::from_rgb(124, 58, 237)),
        Tab::Process => (s.btn_start_process, Color32::from_rgb(217, 119, 6)),
        Tab::About => (s.btn_start_cd, Color32::GRAY),
    }
}

fn centered_time_row(
    ui: &mut egui::Ui,
    h: &mut i32,
    h_max: i32,
    m: &mut i32,
    m_max: i32,
    sec: Option<(&mut i32, i32)>,
    is_english: bool,
    theme: &Theme,
) {
    let box_w = 78.0;
    let colon_w = 14.0;
    let total_w = if sec.is_some() {
        box_w * 3.0 + colon_w * 2.0 + 16.0
    } else {
        box_w * 2.0 + colon_w + 8.0
    };
    let pad = ((ui.available_width() - total_w) / 2.0).max(0.0);
    let (lh, lm, ls) = if is_english {
        ("Hours", "Mins", "Secs")
    } else {
        ("Giờ", "Phút", "Giây")
    };
    ui.horizontal(|ui| {
        ui.add_space(pad);
        time_spinner(ui, h, h_max, box_w, lh, theme);
        ui.label(RichText::new(":").size(26.0).strong().color(theme.text_muted));
        time_spinner(ui, m, m_max, box_w, lm, theme);
        if let Some((s_val, s_max)) = sec {
            ui.label(RichText::new(":").size(26.0).strong().color(theme.text_muted));
            time_spinner(ui, s_val, s_max, box_w, ls, theme);
        }
    });
}

fn time_spinner(ui: &mut egui::Ui, val: &mut i32, max: i32, width: f32, unit: &str, theme: &Theme) {
    ui.vertical(|ui| {
        ui.set_width(width);
        ui.with_layout(egui::Layout::top_down(egui::Align::Center), |ui| {
            let arrow_btn = |label: &str| {
                egui::Button::new(RichText::new(label).size(11.0).color(theme.text_muted))
                    .fill(theme.bg_subtle)
                    .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                    .corner_radius(6.0_f32)
            };
            if ui.add_sized([width, 22.0], arrow_btn("▲")).clicked() {
                *val = if *val >= max { 0 } else { *val + 1 };
            }
            egui::Frame::NONE
                .fill(theme.bg_subtle)
                .stroke(egui::Stroke::new(1.0_f32, theme.border_subtle))
                .corner_radius(8.0_f32)
                .show(ui, |ui| {
                    ui.add_sized(
                        [width, 40.0],
                        egui::DragValue::new(val)
                            .range(-1..=(max + 1))
                            .speed(0.15)
                            .custom_formatter(|n, _| format!("{:02}", (n as i32).clamp(0, max))),
                    );
                });
            if *val > max {
                *val = 0;
            } else if *val < 0 {
                *val = max;
            }
            if ui.add_sized([width, 22.0], arrow_btn("▼")).clicked() {
                *val = if *val <= 0 { max } else { *val - 1 };
            }
            ui.label(RichText::new(unit).size(11.0).color(theme.text_muted));
        });
    });
}

fn colored_button(ui: &mut egui::Ui, text: &str, color: Color32, size: Vec2) -> egui::Response {
    ui.add_sized(
        size,
        egui::Button::new(RichText::new(text).color(Color32::WHITE).strong())
            .fill(color)
            .corner_radius(8.0_f32),
    )
}

fn find_app_hwnd() -> isize {
    let title = format!("GOOT - Get Off On Time (v{APP_VERSION})");
    let wide: Vec<u16> = title.encode_utf16().chain(std::iter::once(0)).collect();
    let h = unsafe {
        windows_sys::Win32::UI::WindowsAndMessaging::FindWindowW(std::ptr::null(), wide.as_ptr())
    };
    if h.is_null() { 0 } else { h as isize }
}

fn resolve_hwnd(hwnd: &AtomicIsize) -> isize {
    let mut h = hwnd.load(Ordering::Relaxed);
    if h == 0 {
        h = find_app_hwnd();
        if h != 0 {
            hwnd.store(h, Ordering::Relaxed);
        }
    }
    h
}

fn win32_hide(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            windows_sys::Win32::UI::WindowsAndMessaging::ShowWindow(
                hwnd as _,
                windows_sys::Win32::UI::WindowsAndMessaging::SW_HIDE,
            );
        }
    }
}

fn win32_restore(hwnd: isize) {
    if hwnd != 0 {
        unsafe {
            use windows_sys::Win32::UI::WindowsAndMessaging::{
                SW_RESTORE, SW_SHOW, SetForegroundWindow, ShowWindow,
            };
            ShowWindow(hwnd as _, SW_RESTORE);
            ShowWindow(hwnd as _, SW_SHOW);
            SetForegroundWindow(hwnd as _);
        }
    }
}

fn restore_window(ctx: &egui::Context) {
    ctx.send_viewport_cmd(ViewportCommand::Visible(true));
    ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
    ctx.send_viewport_cmd(ViewportCommand::Focus);
    ctx.request_repaint();
}

fn load_flag_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let (w, h) = img.dimensions();
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (w, h, 0u32, 0u32);
    for (x, y, px) in img.enumerate_pixels() {
        if px.0[3] > 10 {
            min_x = min_x.min(x);
            min_y = min_y.min(y);
            max_x = max_x.max(x);
            max_y = max_y.max(y);
        }
    }
    let cropped = if max_x >= min_x && max_y >= min_y {
        image::imageops::crop_imm(&img, min_x, min_y, max_x - min_x + 1, max_y - min_y + 1).to_image()
    } else {
        img
    };
    let size = [cropped.width() as usize, cropped.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, cropped.as_raw());
    Some(ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR))
}

fn load_texture(ctx: &egui::Context, name: &str, bytes: &[u8]) -> Option<TextureHandle> {
    let img = image::load_from_memory(bytes).ok()?.to_rgba8();
    let size = [img.width() as usize, img.height() as usize];
    let color_image = egui::ColorImage::from_rgba_unmultiplied(size, img.as_raw());
    Some(ctx.load_texture(name, color_image, egui::TextureOptions::LINEAR))
}
