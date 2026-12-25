#[cfg(not(target_os = "android"))]
fn main() -> eframe::Result<()> {
    use pulse_android::PulseApp;
    use std::path::PathBuf;

    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Pulse Music (Phone Preview)")
            .with_inner_size([400.0, 820.0])
            .with_min_inner_size([340.0, 620.0]),
        ..Default::default()
    };

    let state_path = PathBuf::from("pulse_desktop_state.json");
    eframe::run_native(
        "Pulse Music",
        options,
        Box::new(move |_cc| {
            Ok(Box::new(PulseApp::new(
                Some(state_path),
                Box::new(|cmd| {
                    log::info!("Desktop bridge command: {:?}", cmd);
                }),
                false,
            )))
        }),
    )
}

#[cfg(target_os = "android")]
fn main() {}
