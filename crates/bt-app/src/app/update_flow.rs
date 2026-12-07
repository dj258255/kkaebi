//! 새 판 알림의 앱 쪽 흐름(#1082): 확인 때, 알약·알림 창의 열기·키·눌림, 설치, 다시 시작.
//! 무엇을 할지는 `bt_core::update`(순수), 입출력은 `crate::update`, 모양은 `crate::update_ui`가 맡는다

use super::*;
use crate::update as upd;
use crate::update_ui;
use bt_core::update::{self as core_upd, DialogAction, DialogKey, InstallMethod, Phase};

/// 켠 지 이만큼 뒤에 처음 확인한다
const FIRST_CHECK_AFTER: Duration = Duration::from_secs(10);
/// 그 뒤로 이 간격으로 "확인할 때인가"를 본다(하루에 한 번만 실제로 확인한다)
const TICK_EVERY: Duration = Duration::from_secs(3600);

impl App {
    /// 한 번만: 실행 횟수를 세고, 처음 확인할 때와 이후 주기를 알려 줄 스레드를 띄운다
    pub(super) fn update_start(&mut self) {
        if self.update_started {
            return;
        }
        self.update_started = true;
        if let Some(path) = upd::state_file() {
            let mut st = upd::load_state(&path);
            st.runs = st.runs.saturating_add(1);
            if let Err(e) = upd::save_state(&path, &st) {
                log::debug!("업데이트 상태를 쓰지 못했습니다: {e}");
            }
        }
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            std::thread::sleep(FIRST_CHECK_AFTER);
            while proxy.send_event(UserEvent::UpdateTick).is_ok() {
                std::thread::sleep(TICK_EVERY);
            }
        });
    }

    /// 지금 창이 새 질문 막대를 받을 수 있는가(열려 있는 다른 막대를 덮지 않는다)
    fn update_can_ask(&self) -> bool {
        self.w.gfx.is_some()
            && self.w.confirm.is_none()
            && self.w.palette.is_none()
            && self.w.title_prompt.is_none()
            && self.w.search.is_none()
            && !self.update_dialog_open()
    }

    /// 주기 알림: 처음 한 번 묻거나, 하루가 지났으면 확인한다
    pub(super) fn on_update_tick(&mut self) {
        let Some(path) = upd::state_file() else { return };
        let mut st = upd::load_state(&path);
        let auto = self.config.auto_update;
        if core_upd::should_ask(auto, &st) {
            if self.update_can_ask() {
                st.asked = true;
                let _ = upd::save_state(&path, &st);
                self.ask(
                    Pending::AutoUpdateAsk,
                    "업데이트를 자동으로 확인할까요?".into(),
                    "자동 확인",
                );
            }
            return;
        }
        let now = upd::now_secs();
        if core_upd::check_due(auto, st.last_check, now) && !self.update_checking {
            st.last_check = Some(now);
            let _ = upd::save_state(&path, &st);
            self.update_check_now(false);
        }
    }

    /// 막 물은 "자동으로 확인할까요?"의 답을 설정 파일에 적는다(설정 창·`+set-config`와 같은 길)
    pub(super) fn answer_auto_update(&mut self, on: bool) {
        let value = if on { "check" } else { "off" };
        self.config.auto_update = if on {
            bt_core::config::AutoUpdate::Check
        } else {
            bt_core::config::AutoUpdate::Off
        };
        if let Err(e) = crate::clisettings::set_config(&bt_core::config::kkaebi_config_path(), "auto-update", value) {
            log::warn!("auto-update를 설정 파일에 적지 못했습니다: {e}");
            self.toast(format!("설정 파일에 적지 못했습니다: {e}"));
        } else if on {
            self.toast("새 판이 나오면 알려 드립니다".into());
        }
    }

    /// 새 판을 확인한다(`manual`이면 메뉴에서 눌러 결과를 알림 띠로도 말한다)
    pub(super) fn update_check_now(&mut self, manual: bool) {
        if self.update_checking {
            if manual {
                self.toast("업데이트를 확인하는 중입니다".into());
            }
            return;
        }
        self.update_checking = true;
        if manual {
            self.toast("업데이트를 확인하는 중…".into());
        }
        let skipped = upd::state_file().and_then(|p| upd::load_state(&p).skipped);
        let source = std::env::var(upd::ENV_FEED).ok();
        let brew = upd::find_brew(std::env::var(upd::ENV_BREW).ok().as_deref(), |p| p.is_file());
        let forced = upd::method_from_env(std::env::var(upd::ENV_METHOD).ok().as_deref());
        let exe = std::env::current_exe()
            .and_then(std::fs::canonicalize)
            .unwrap_or_default();
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = upd::check(
                source.as_deref(),
                env!("CARGO_PKG_VERSION"),
                skipped.as_deref(),
                manual,
                brew.as_deref(),
                forced,
                &exe,
            );
            let _ = proxy.send_event(UserEvent::UpdateChecked { manual, result });
        });
    }

    pub(super) fn on_update_checked(
        &mut self,
        manual: bool,
        result: Result<Option<(bt_core::update::Release, InstallMethod)>, String>,
    ) {
        self.update_checking = false;
        match result {
            Err(e) => {
                log::info!("업데이트 확인 실패: {e}");
                if manual {
                    self.toast(format!("업데이트를 확인하지 못했습니다: {e}"));
                }
            }
            Ok(None) => {
                if manual {
                    self.toast(format!("최신 판입니다({})", env!("CARGO_PKG_VERSION")));
                }
            }
            Ok(Some((release, method))) => {
                let same = self
                    .update_offer
                    .as_ref()
                    .is_some_and(|o| o.release.version == release.version);
                if !same {
                    self.update_offer = Some(upd::Offer {
                        release,
                        method,
                        phase: Phase::Offer,
                    });
                }
                if manual {
                    self.w.update_dialog = true;
                } else if self.config.auto_update == bt_core::config::AutoUpdate::Download
                    && method == InstallMethod::Cask
                {
                    self.update_install();
                }
                self.request_redraw_all();
            }
        }
    }

    /// 알릴 판이 있고 이 창의 알림 창이 열려 있는가
    pub(super) fn update_dialog_open(&self) -> bool {
        bt_core::update::dialog_swallows_input(self.w.update_dialog) && self.update_offer.is_some()
    }

    /// 이번 프레임에 그릴 알약·알림 창
    pub(super) fn update_view(&self) -> Option<update_ui::View> {
        let o = self.update_offer.as_ref()?;
        Some(update_ui::view(&o.release, &o.phase, o.method, self.w.update_dialog))
    }

    /// 알약을 놓을 자리: 탭 줄 아래 오른쪽 위. 보안 자물쇠가 있으면 그 왼쪽
    pub(super) fn update_place(&self, cell: update_ui::Cell) -> (u32, u32) {
        let g = self.bar_geom();
        let mut right = if g.edge == bt_core::tabstyle::TabBarEdge::Right {
            g.band_x()
        } else {
            0
        };
        if self.secure.enabled() && self.config.macos_secure_input_indication {
            right += update_ui::secure_badge_extent(cell);
        }
        (g.content_top(), right)
    }

    /// 알림 창이 떠 있으면 키를 모두 가로챈다(PTY로 보내지 않는다). Esc는 나중에, Enter는 주 단추
    pub(super) fn update_key(&mut self, event: &winit::event::KeyEvent, event_loop: &ActiveEventLoop) -> bool {
        use winit::keyboard::{Key, NamedKey};
        if self.w.update_dialog && self.update_offer.is_none() {
            self.w.update_dialog = false;
        }
        if !self.update_dialog_open() {
            return false;
        }
        let key = match &event.logical_key {
            Key::Named(NamedKey::Enter) => DialogKey::Enter,
            Key::Named(NamedKey::Escape) => DialogKey::Escape,
            _ => DialogKey::Other,
        };
        let Some(o) = &self.update_offer else { return false };
        let action = core_upd::dialog_key(key, &o.phase, o.method);
        self.update_action(action, event_loop);
        true
    }

    /// 마우스 누름·뗌: 알림 창이 열려 있으면 모두 삼키고 단추를 처리한다. 알약을 누르면 알림 창을 연다. 삼켰으면 `true`
    pub(super) fn update_mouse(
        &mut self,
        state: ElementState,
        button: MouseButton,
        event_loop: &ActiveEventLoop,
    ) -> bool {
        if self.update_offer.is_none() || self.w.confirm.is_some() {
            return false;
        }
        let (Some(m), Some(g)) = (self.chrome_metrics(), self.w.gfx.as_ref()) else {
            return false;
        };
        let size = g.window.inner_size();
        let cell = update_ui::Cell {
            w: m.width,
            h: m.height,
        };
        let (top, right) = self.update_place(cell);
        let Some(view) = self.update_view() else { return false };
        let at = update_ui::hit(
            (size.width, size.height),
            cell,
            (top, right),
            &view,
            (self.w.cursor_pos.x, self.w.cursor_pos.y),
        );
        let open = self.update_dialog_open();
        if state == ElementState::Released {
            return open;
        }
        if button != MouseButton::Left {
            return open || at == update_ui::Hit::Pill;
        }
        match at {
            update_ui::Hit::Pill => {
                self.w.update_dialog = true;
                self.request_redraw();
                true
            }
            update_ui::Hit::Button(i) => {
                let action = view.dialog.as_ref().and_then(|d| d.buttons.get(i)).map(|b| b.1);
                if let Some(a) = action {
                    self.update_action(a, event_loop);
                }
                true
            }
            update_ui::Hit::Link => {
                self.update_action(DialogAction::OpenNotes, event_loop);
                true
            }
            update_ui::Hit::Inside | update_ui::Hit::Outside => open,
        }
    }

    fn update_action(&mut self, action: DialogAction, event_loop: &ActiveEventLoop) {
        let Some(offer) = self.update_offer.clone() else { return };
        match action {
            DialogAction::Install => self.update_install(),
            DialogAction::Relaunch => {
                self.w.update_dialog = false;
                self.relaunch_app = Some(Self::relaunch_app_path());
                // 돌고 있는 프로그램이 있으면 끝내기 확인을 지난다. 거절하면 `denied`가 표시를 지운다
                self.request(Pending::Quit, event_loop);
            }
            DialogAction::OpenPage => {
                upd::open_url(&core_upd::notes_url(&offer.release));
                self.w.update_dialog = false;
            }
            DialogAction::OpenNotes => upd::open_url(&core_upd::notes_url(&offer.release)),
            DialogAction::Later => self.w.update_dialog = false,
            DialogAction::Skip => {
                if let Some(path) = upd::state_file() {
                    let mut st = upd::load_state(&path);
                    st.skipped = Some(offer.release.version.clone());
                    if let Err(e) = upd::save_state(&path, &st) {
                        log::debug!("건너뛴 판을 적지 못했습니다: {e}");
                    }
                }
                self.update_offer = None;
                self.w.update_dialog = false;
            }
            DialogAction::Swallow => {}
        }
        self.request_redraw_all();
    }

    /// 설치를 시작한다(brew를 백그라운드에서). 직접 설치면 다운로드 페이지를 연다
    fn update_install(&mut self) {
        let Some(o) = self.update_offer.as_mut() else { return };
        if !matches!(o.phase, Phase::Offer | Phase::Failed(_)) {
            return;
        }
        if o.method == InstallMethod::Manual {
            upd::open_url(&core_upd::notes_url(&o.release));
            return;
        }
        let Some(brew) = upd::find_brew(std::env::var(upd::ENV_BREW).ok().as_deref(), |p| p.is_file()) else {
            o.phase = Phase::Failed("Homebrew(brew)를 찾지 못했습니다".into());
            return;
        };
        o.phase = Phase::Installing;
        let (method, version) = (o.method, o.release.version.clone());
        let proxy = self.proxy.clone();
        std::thread::spawn(move || {
            let result = upd::run_install(method, &brew);
            let _ = proxy.send_event(UserEvent::UpdateInstalled { version, result });
        });
    }

    pub(super) fn on_update_installed(&mut self, version: String, result: Result<(), String>) {
        let Some(o) = self.update_offer.as_mut().filter(|o| o.release.version == version) else {
            return;
        };
        o.phase = match result {
            Ok(()) if o.method == InstallMethod::Cask => Phase::Ready,
            Ok(()) => Phase::Done,
            Err(why) => {
                log::warn!("업데이트 설치 실패: {why}");
                Phase::Failed(why)
            }
        };
        self.request_redraw_all();
    }

    /// 다시 시작할 앱: 앱 묶음 안에서 돌면 그 묶음, 아니면 `/Applications/Kkaebi.app`
    fn relaunch_app_path() -> std::path::PathBuf {
        #[cfg(target_os = "macos")]
        if let Some(b) = Self::own_bundle() {
            return b;
        }
        std::path::PathBuf::from("/Applications/Kkaebi.app")
    }

    /// 끝낼 때: 다시 시작하기로 했으면 이 프로세스가 끝난 뒤 앱을 여는 도우미를 띄운다
    pub(super) fn spawn_pending_relaunch(&mut self) {
        if let Some(app) = self.relaunch_app.take() {
            if let Err(e) = upd::spawn_relaunch(&app) {
                log::warn!("다시 시작 도우미를 띄우지 못했습니다: {e}");
            }
        }
    }
}
