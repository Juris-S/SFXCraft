#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod ui;

use ui::SFXCraftApp;

impl eframe::App for SFXCraftApp {
    fn raw_input_hook(&mut self, _ctx: &egui::Context, raw_input: &mut egui::RawInput) {
        self.intercept_raw_input(raw_input);
    }

    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        #[cfg(not(target_arch = "wasm32"))]
        self.apply_shot_scene(ctx);
        self.ui_frame(ctx);

        // Automated --screenshot <file.png> support:
        // Draw ~120 frames while unfocused, capture PNG, save, and exit cleanly.
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(target_path) = self.screenshot_path.clone() {
            self.frame_count += 1;

            let mut captured: Option<std::sync::Arc<egui::ColorImage>> = None;
            ctx.input(|i| {
                for ev in &i.events {
                    if let egui::Event::Screenshot { image, .. } = ev {
                        captured = Some(image.clone());
                    }
                }
            });

            if let Some(img) = captured {
                if let Some(parent) = target_path.parent() {
                    if !parent.as_os_str().is_empty() {
                        let _ = std::fs::create_dir_all(parent);
                    }
                }
                let rgba: Vec<u8> = img
                    .pixels
                    .iter()
                    .flat_map(|c| [c.r(), c.g(), c.b(), c.a()])
                    .collect();
                let _ = image::save_buffer(
                    &target_path,
                    &rgba,
                    img.width() as u32,
                    img.height() as u32,
                    image::ColorType::Rgba8,
                );
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return;
            }

            if self.frame_count >= 120 && !self.screenshot_requested {
                self.screenshot_requested = true;
                ctx.send_viewport_cmd(egui::ViewportCommand::Screenshot(Default::default()));
            }
            ctx.request_repaint();
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn main() -> eframe::Result<()> {
    use sfxcraft_audio::{enumerate_output_devices, scan_installed_plugins};
    use sfxcraft_control::{
        handle_control_request, parse_cli_args, run_json_control_channel, run_mcp_server, CliMode,
        ControlRequest,
    };

    let (screenshot_path, initial_view) = match parse_cli_args() {
        CliMode::ListDevices => {
            println!(
                "{}",
                serde_json::to_string_pretty(&enumerate_output_devices()).unwrap_or_default()
            );
            return Ok(());
        }
        CliMode::ListPlugins => {
            println!(
                "{}",
                serde_json::to_string_pretty(&scan_installed_plugins()).unwrap_or_default()
            );
            return Ok(());
        }
        CliMode::SearchJson(query) => {
            let resp = handle_control_request(ControlRequest {
                id: None,
                command: "search".to_string(),
                params: serde_json::json!({ "query": query }),
            });
            println!(
                "{}",
                serde_json::to_string_pretty(&resp).unwrap_or_default()
            );
            return Ok(());
        }
        CliMode::JsonControlChannel => {
            run_json_control_channel();
            return Ok(());
        }
        CliMode::McpServer => {
            run_mcp_server();
            return Ok(());
        }
        CliMode::Gui {
            screenshot,
            initial_view,
        } => (screenshot, initial_view),
    };

    let is_shot = screenshot_path.is_some();

    let mut viewport = egui::ViewportBuilder::default()
        .with_title("SFXCraft")
        .with_inner_size([1200.0, 720.0])
        .with_min_inner_size([960.0, ui::MIN_WINDOW_H])
        .with_icon(
            eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon.png"))
                .expect("assets/icon.png is a valid PNG"),
        );

    if !is_shot {
        if let Some(g) = SFXCraftApp::load_window_geometry() {
            // Clamp to the minimum so a bad saved size can't produce an unusable window.
            viewport =
                viewport.with_inner_size([g.size[0].max(960.0), g.size[1].max(ui::MIN_WINDOW_H)]);
            if let Some(pos) = g.pos {
                viewport = viewport.with_position(pos);
            }
            if g.maximized {
                viewport = viewport.with_maximized(true);
            }
        }
    }

    if is_shot {
        // Keep the screenshot canvas at its historical size.
        viewport = viewport.with_inner_size([1360.0, 820.0]);
        viewport = viewport.with_active(false);
        #[cfg(target_os = "windows")]
        {
            viewport = viewport.with_window_level(egui::WindowLevel::AlwaysOnBottom);
        }
    }

    #[allow(unused_mut)]
    let mut native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Wgpu,
        viewport,
        ..Default::default()
    };
    #[cfg(target_os = "windows")]
    if std::env::var_os("WGPU_BACKEND").is_none() {
        if let eframe::egui_wgpu::WgpuSetup::CreateNew(create_new) =
            &mut native_options.wgpu_options.wgpu_setup
        {
            create_new.instance_descriptor.backends = eframe::wgpu::Backends::DX12;
        }
    }

    #[cfg(target_os = "macos")]
    if is_shot {
        native_options.event_loop_builder = Some(Box::new(|builder| {
            use winit::platform::macos::EventLoopBuilderExtMacOS;
            builder.with_activate_ignoring_other_apps(false);
        }));
    }

    eframe::run_native(
        "SFXCraft",
        native_options,
        Box::new(move |cc| {
            SFXCraftApp::configure_visuals(&cc.egui_ctx);
            Ok(Box::new(SFXCraftApp::new(screenshot_path, initial_view)))
        }),
    )
}

#[cfg(target_arch = "wasm32")]
fn main() {
    use wasm_bindgen::JsCast;

    wasm_bindgen_futures::spawn_local(async {
        let document = web_sys::window()
            .expect("No window")
            .document()
            .expect("No document");
        let canvas = document
            .get_element_by_id("sfxcraft_canvas")
            .expect("Missing #sfxcraft_canvas")
            .dyn_into::<web_sys::HtmlCanvasElement>()
            .expect("Not a canvas");

        let web_options = eframe::WebOptions::default();
        let _ = eframe::WebRunner::new()
            .start(
                canvas,
                web_options,
                Box::new(|cc| {
                    SFXCraftApp::configure_visuals(&cc.egui_ctx);
                    Ok(Box::new(SFXCraftApp::new(None, None)))
                }),
            )
            .await;
    });
}
