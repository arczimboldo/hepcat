//! The QML-facing `Mixer` object. It owns the channel to the PipeWire thread
//! and exposes the latest graph snapshot as a JSON string property.

#[cxx_qt::bridge]
pub mod qobject {
    unsafe extern "C++" {
        include!("cxx-qt-lib/qstring.h");
        type QString = cxx_qt_lib::QString;

        include!("cxx-qt-lib/qvariant.h");
        type QVariant = cxx_qt_lib::QVariant;

        include!("hepcat/cpp/shortcuts.h");
        #[cxx_name = "globalShortcutsAvailable"]
        fn global_shortcuts_available() -> bool;
        #[cxx_name = "setGlobalShortcut"]
        fn set_global_shortcut(id: &QString, label: &QString, keys: &QString) -> bool;
        #[cxx_name = "removeGlobalShortcut"]
        fn remove_global_shortcut(id: &QString);
        #[cxx_name = "keySequenceToText"]
        fn key_sequence_to_text(sequence: &QVariant) -> QString;
        #[cxx_name = "keySequenceFromText"]
        fn key_sequence_from_text(keys: &QString) -> QVariant;
        #[cxx_name = "keySequenceNativeText"]
        fn key_sequence_native_text(keys: &QString) -> QString;

        include!("hepcat/cpp/launcher.h");
        /// Create the QApplication, tray icon and QML engine and run the event loop.
        #[cxx_name = "runApp"]
        fn run_app(start_hidden: bool) -> i32;
    }

    unsafe extern "RustQt" {
        #[qobject]
        #[qml_element]
        #[qproperty(QString, state_json, cxx_name = "stateJson")]
        #[qproperty(QString, levels_json, cxx_name = "levelsJson")]
        type Mixer = super::MixerRust;

        // For the About dialog.
        #[qinvokable]
        fn version(self: &Mixer) -> QString;

        #[qinvokable]
        #[cxx_name = "packageType"]
        fn package_type(self: &Mixer) -> QString;

        #[qinvokable]
        #[cxx_name = "setVolume"]
        fn set_volume(self: &Mixer, ids: &QString, volume: f64);

        #[qinvokable]
        #[cxx_name = "setMute"]
        fn set_mute(self: &Mixer, ids: &QString, mute: bool);

        #[qinvokable]
        #[cxx_name = "toggleRoute"]
        fn toggle_route(self: &Mixer, key: &QString, bus: &QString);

        #[qinvokable]
        #[cxx_name = "setBusOutput"]
        fn set_bus_output(self: &Mixer, bus: &QString, output: &QString);

        #[qinvokable]
        #[cxx_name = "setBusMic"]
        fn set_bus_mic(self: &Mixer, bus: &QString, enabled: bool);

        #[qinvokable]
        #[cxx_name = "addBus"]
        fn add_bus(self: &Mixer, label: &QString);

        #[qinvokable]
        #[cxx_name = "removeBus"]
        fn remove_bus(self: &Mixer, name: &QString);

        #[qinvokable]
        #[cxx_name = "renameBus"]
        fn rename_bus(self: &Mixer, name: &QString, label: &QString);

        /// Keep an app in the mixer while it plays nothing.
        #[qinvokable]
        #[cxx_name = "addApp"]
        fn add_app(self: &Mixer, name: &QString);

        #[qinvokable]
        #[cxx_name = "forgetApp"]
        fn forget_app(self: &Mixer, key: &QString);

        // Global shortcuts; see cpp/shortcuts.h.
        #[qinvokable]
        #[cxx_name = "shortcutsAvailable"]
        fn shortcuts_available(self: &Mixer) -> bool;

        #[qinvokable]
        #[cxx_name = "setShortcut"]
        fn set_shortcut(self: &Mixer, id: &QString, label: &QString, keys: &QString) -> bool;

        #[qinvokable]
        #[cxx_name = "removeShortcut"]
        fn remove_shortcut(self: &Mixer, id: &QString);

        #[qinvokable]
        #[cxx_name = "keysFromSequence"]
        fn keys_from_sequence(self: &Mixer, sequence: &QVariant) -> QString;

        #[qinvokable]
        #[cxx_name = "sequenceFromKeys"]
        fn sequence_from_keys(self: &Mixer, keys: &QString) -> QVariant;

        #[qinvokable]
        #[cxx_name = "keysText"]
        fn keys_text(self: &Mixer, keys: &QString) -> QString;

        #[qinvokable]
        #[cxx_name = "setMetersEnabled"]
        fn set_meters_enabled(self: &Mixer, enabled: bool);

        #[qinvokable]
        #[cxx_name = "setDefaultSink"]
        fn set_default_sink(self: &Mixer, name: &QString);

        #[qinvokable]
        #[cxx_name = "setDefaultSource"]
        fn set_default_source(self: &Mixer, name: &QString);

        /// `key` is `mic:…`, `app:…` or `bus:…`; `fx` the effects as JSON,
        /// as found in the state snapshot.
        #[qinvokable]
        #[cxx_name = "setFx"]
        fn set_fx(self: &Mixer, key: &QString, fx: &QString);
    }

    impl cxx_qt::Threading for Mixer {}
    impl cxx_qt::Initialize for Mixer {}
}

use crate::engine::{self, Command};
use core::pin::Pin;
use cxx_qt::{CxxQtType, Threading};
use cxx_qt_lib::{QString, QVariant};

pub use qobject::run_app;

#[derive(Default)]
pub struct MixerRust {
    state_json: QString,
    levels_json: QString,
    sender: Option<engine::Sender>,
}

impl cxx_qt::Initialize for qobject::Mixer {
    fn initialize(mut self: Pin<&mut Self>) {
        // Development aid: show a saved state (from HEPCAT_DEBUG output)
        // without touching PipeWire, e.g. for screenshots.
        if let Ok(path) = std::env::var("HEPCAT_FAKE_STATE") {
            match std::fs::read_to_string(&path) {
                Ok(json) => {
                    // May carry meter levels too: { "levels": { "<id>": 0.7 } }.
                    if let Some(levels) = serde_json::from_str::<serde_json::Value>(&json).ok().and_then(|v| v.get("levels").cloned()) {
                        self.as_mut().set_levels_json(QString::from(&levels.to_string()));
                    }
                    self.as_mut().set_state_json(QString::from(json.trim()));
                }
                Err(e) => eprintln!("hepcat: cannot read {path}: {e}"),
            }
            return;
        }
        let qt_thread = self.qt_thread();
        let sender = engine::spawn(move |event| {
            // Fails only if the Mixer is already gone, in which case nobody is listening.
            let _ = match event {
                engine::Event::State(json) => qt_thread.queue(move |m| m.set_state_json(QString::from(&json))),
                engine::Event::Levels(json) => qt_thread.queue(move |m| m.set_levels_json(QString::from(&json))),
            };
        });
        self.as_mut().rust_mut().get_mut().sender = Some(sender);
    }
}

/// Node ids travel from QML as a comma separated string.
fn parse_ids(ids: &QString) -> Vec<u32> {
    ids.to_string().split(',').filter_map(|s| s.trim().parse().ok()).collect()
}

impl qobject::Mixer {
    fn send(&self, cmd: Command) {
        if let Some(sender) = &self.rust().sender {
            let _ = sender.send(cmd);
        }
    }

    fn set_volume(&self, ids: &QString, volume: f64) {
        self.send(Command::SetVolume { ids: parse_ids(ids), volume });
    }

    fn set_mute(&self, ids: &QString, mute: bool) {
        self.send(Command::SetMute { ids: parse_ids(ids), mute });
    }

    fn toggle_route(&self, key: &QString, bus: &QString) {
        self.send(Command::ToggleRoute { key: key.to_string(), bus: bus.to_string() });
    }

    fn set_bus_output(&self, bus: &QString, output: &QString) {
        let output = output.to_string();
        let output = (!output.is_empty()).then_some(output);
        self.send(Command::SetBusOutput { bus: bus.to_string(), output });
    }

    fn set_bus_mic(&self, bus: &QString, enabled: bool) {
        self.send(Command::SetBusMic { bus: bus.to_string(), enabled });
    }

    fn add_bus(&self, label: &QString) {
        self.send(Command::AddBus { label: label.to_string() });
    }

    fn remove_bus(&self, name: &QString) {
        self.send(Command::RemoveBus { name: name.to_string() });
    }

    fn set_meters_enabled(&self, enabled: bool) {
        self.send(Command::SetMeters(enabled));
    }

    fn set_default_sink(&self, name: &QString) {
        self.send(Command::SetDefaultSink { name: name.to_string() });
    }

    fn set_default_source(&self, name: &QString) {
        self.send(Command::SetDefaultSource { name: name.to_string() });
    }

    fn set_fx(&self, key: &QString, fx: &QString) {
        match serde_json::from_str(&fx.to_string()) {
            Ok(fx) => self.send(Command::SetFx { key: key.to_string(), fx }),
            Err(e) => eprintln!("hepcat: ignoring bad effects settings: {e}"),
        }
    }
}

impl qobject::Mixer {
    /// Packages of unreleased code set HEPCAT_VERSION at build time.
    fn version(&self) -> QString {
        QString::from(option_env!("HEPCAT_VERSION").unwrap_or(env!("CARGO_PKG_VERSION")))
    }

    /// How this copy was packaged; packages set HEPCAT_PACKAGE at build time.
    fn package_type(&self) -> QString {
        QString::from(option_env!("HEPCAT_PACKAGE").unwrap_or("Built from source"))
    }

    fn rename_bus(&self, name: &QString, label: &QString) {
        self.send(Command::RenameBus { name: name.to_string(), label: label.to_string() });
    }

    fn add_app(&self, name: &QString) {
        self.send(Command::AddApp { name: name.to_string() });
    }

    fn forget_app(&self, key: &QString) {
        self.send(Command::ForgetApp { key: key.to_string() });
    }

    fn shortcuts_available(&self) -> bool {
        qobject::global_shortcuts_available()
    }

    fn set_shortcut(&self, id: &QString, label: &QString, keys: &QString) -> bool {
        qobject::set_global_shortcut(id, label, keys)
    }

    fn remove_shortcut(&self, id: &QString) {
        qobject::remove_global_shortcut(id);
    }

    fn keys_from_sequence(&self, sequence: &QVariant) -> QString {
        qobject::key_sequence_to_text(sequence)
    }

    fn sequence_from_keys(&self, keys: &QString) -> QVariant {
        qobject::key_sequence_from_text(keys)
    }

    fn keys_text(&self, keys: &QString) -> QString {
        qobject::key_sequence_native_text(keys)
    }
}
