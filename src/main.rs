#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod audio;
mod config;
mod icon;
mod tray;

use std::sync::Arc;

use tray_icon::menu::MenuEvent;
use tray_icon::{MouseButtonState, TrayIconEvent};
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::WindowId;

use crate::audio::{AudioEvent, AudioWorker};
use crate::config::Config;
use crate::tray::{TrayAction, TrayController};

#[derive(Debug, Clone)]
enum AppEvent {
    Menu(MenuEvent),
    Audio(AudioEvent),
    RefreshDevice,
}

struct App {
    config: Config,
    last_device: Option<String>,
    tray: Option<TrayController>,
    worker: Option<AudioWorker>,
    proxy: EventLoopProxy<AppEvent>,
}

impl App {
    fn new(config: Config, proxy: EventLoopProxy<AppEvent>) -> Self {
        Self {
            config,
            last_device: None,
            tray: None,
            worker: None,
            proxy,
        }
    }

    fn init_runtime(&mut self) {
        if self.tray.is_none() {
            match TrayController::new(&self.config) {
                Ok(tray) => {
                    self.tray = Some(tray);
                    self.refresh_device();
                }
                Err(err) => eprintln!("Tray init error: {err}"),
            }
        }

        if self.worker.is_none() {
            let proxy = self.proxy.clone();
            let worker = AudioWorker::start(self.config.clone(), move |event| {
                let _ = proxy.send_event(AppEvent::Audio(event));
            });
            self.worker = Some(worker);
        }
    }

    fn refresh_device(&mut self) {
        match audio::current_default_device_name() {
            Ok(device) => {
                if self.last_device.as_deref() != Some(device.as_str()) {
                    self.last_device = Some(device.clone());
                    if let Some(tray) = &self.tray {
                        tray.set_last_ping_ok(&self.config, &device);
                    }
                }
            }
            Err(error) => {
                if self.last_device.as_deref() != Some(error.as_str()) {
                    self.last_device = Some(error.clone());
                    if let Some(tray) = &self.tray {
                        tray.set_last_ping_err(&self.config, &error);
                    }
                }
            }
        }
    }

    fn handle_action(&mut self, action: TrayAction, event_loop: &ActiveEventLoop) {
        match action {
            TrayAction::ToggleEnabled => {
                self.config.enabled = !self.config.enabled;
                self.persist_and_sync();
            }
            TrayAction::PingNow => {
                if let Some(worker) = &self.worker {
                    worker.ping_now();
                }
            }
            TrayAction::AudibleTest => {
                if let Some(worker) = &self.worker {
                    worker.test_tone();
                }
            }
            TrayAction::SetInterval(secs) => {
                if self.config.interval_secs != secs {
                    self.config.interval_secs = secs;
                    self.persist_and_sync();
                }
            }
            TrayAction::SetSignalDb(db) => {
                if self.config.signal_db != db {
                    self.config.signal_db = db;
                    self.persist_and_sync();
                }
            }
            TrayAction::Quit => {
                if let Some(mut worker) = self.worker.take() {
                    worker.shutdown();
                }
                self.tray = None;
                event_loop.exit();
            }
        }
    }

    fn persist_and_sync(&self) {
        let _ = self.config.save();
        if let Some(worker) = &self.worker {
            worker.update_config(self.config.clone());
        }
        if let Some(tray) = &self.tray {
            tray.sync_config(&self.config, self.last_device.as_deref());
        }
    }
}

impl ApplicationHandler<AppEvent> for App {
    fn new_events(&mut self, _event_loop: &ActiveEventLoop, cause: StartCause) {
        if cause == StartCause::Init {
            self.init_runtime();
        }
    }

    fn resumed(&mut self, _event_loop: &ActiveEventLoop) {}

    fn user_event(&mut self, event_loop: &ActiveEventLoop, event: AppEvent) {
        match event {
            AppEvent::Menu(menu_event) => {
                let action = self
                    .tray
                    .as_ref()
                    .and_then(|tray| tray.handle_menu_event(menu_event.id()));
                if let Some(action) = action {
                    self.handle_action(action, event_loop);
                }
            }
            AppEvent::Audio(audio_event) => match audio_event {
                AudioEvent::PingSucceeded { device } => {
                    self.last_device = Some(device.clone());
                    if let Some(tray) = &self.tray {
                        tray.set_last_ping_ok(&self.config, &device);
                    }
                }
                AudioEvent::PingFailed { error } => {
                    self.last_device = Some(error.clone());
                    if let Some(tray) = &self.tray {
                        tray.set_last_ping_err(&self.config, &error);
                    }
                }
            },
            AppEvent::RefreshDevice => self.refresh_device(),
        }
    }

    fn window_event(
        &mut self,
        _event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        _event: WindowEvent,
    ) {
    }
}

fn main() {
    let mut builder = EventLoop::<AppEvent>::with_user_event();

    #[cfg(target_os = "macos")]
    {
        use winit::platform::macos::{ActivationPolicy, EventLoopBuilderExtMacOS};
        builder
            .with_activation_policy(ActivationPolicy::Accessory)
            .with_default_menu(false);
    }

    let event_loop = builder.build().expect("failed to create event loop");
    event_loop.set_control_flow(ControlFlow::Wait);

    let proxy = event_loop.create_proxy();
    MenuEvent::set_event_handler(Some(Arc::new(move |event| {
        let _ = proxy.send_event(AppEvent::Menu(event));
    })));

    let tray_proxy = event_loop.create_proxy();
    TrayIconEvent::set_event_handler(Some(move |event| match event {
        TrayIconEvent::Enter { .. }
        | TrayIconEvent::Click {
            button_state: MouseButtonState::Down,
            ..
        } => {
            let _ = tray_proxy.send_event(AppEvent::RefreshDevice);
        }
        _ => {}
    }));

    let config = Config::load();
    let mut app = App::new(config, event_loop.create_proxy());
    if let Err(err) = event_loop.run_app(&mut app) {
        eprintln!("Event loop exited with error: {err}");
    }
}
