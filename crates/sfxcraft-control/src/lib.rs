use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sfxcraft_audio::{
    enumerate_output_devices, platform_audio_backend_name, scan_installed_plugins,
};
use sfxcraft_core::{build_demo_library, default_collections, search_sounds_parallel};
use std::io::{self, BufRead, Write};
use std::path::PathBuf;

#[derive(Clone, Debug)]
pub enum CliMode {
    Gui {
        screenshot: Option<PathBuf>,
        initial_view: Option<String>,
    },
    ListDevices,
    ListPlugins,
    SearchJson(String),
    JsonControlChannel,
    McpServer,
}

pub fn parse_cli_args() -> CliMode {
    let mut args = std::env::args().skip(1);
    let mut screenshot: Option<PathBuf> = None;
    let mut initial_view: Option<String> = None;

    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--screenshot" => {
                if let Some(p) = args.next() {
                    screenshot = Some(PathBuf::from(p));
                }
            }
            "--view" => {
                initial_view = args.next();
            }
            "--list-devices" => return CliMode::ListDevices,
            "--list-plugins" => return CliMode::ListPlugins,
            "--search" => {
                let q = args.next().unwrap_or_default();
                return CliMode::SearchJson(q);
            }
            "--json-control" => return CliMode::JsonControlChannel,
            "--mcp" => return CliMode::McpServer,
            other => {
                if let Some(rest) = other.strip_prefix("--screenshot=") {
                    screenshot = Some(PathBuf::from(rest));
                }
            }
        }
    }

    CliMode::Gui {
        screenshot,
        initial_view,
    }
}

#[derive(Debug, Deserialize)]
pub struct ControlRequest {
    pub id: Option<Value>,
    pub command: String,
    #[serde(default)]
    pub params: Value,
}

#[derive(Debug, Serialize)]
pub struct ControlResponse {
    pub id: Option<Value>,
    pub ok: bool,
    pub result: Value,
}

pub fn handle_control_request(req: ControlRequest) -> ControlResponse {
    let sounds = build_demo_library();
    match req.command.as_str() {
        "status" => ControlResponse {
            id: req.id,
            ok: true,
            result: json!({
                "app": "SFXCraft",
                "backend": platform_audio_backend_name(),
                "sound_count": sounds.len(),
                "plugin_formats": ["CLAP", "VST3", "AudioUnit"],
            }),
        },
        "list_devices" => ControlResponse {
            id: req.id,
            ok: true,
            result: json!(enumerate_output_devices()),
        },
        "list_plugins" => ControlResponse {
            id: req.id,
            ok: true,
            result: json!(scan_installed_plugins()),
        },
        "list_collections" => ControlResponse {
            id: req.id,
            ok: true,
            result: json!(default_collections()),
        },
        "search" => {
            let query = req
                .params
                .get("query")
                .and_then(|v| v.as_str())
                .unwrap_or("");
            let matches: Vec<_> = search_sounds_parallel(&sounds, query)
                .into_iter()
                .map(|i| {
                    let s = &sounds[i];
                    json!({
                        "id": s.id,
                        "name": s.name,
                        "duration_secs": s.duration_secs,
                        "library": s.library_path,
                        "category": s.category,
                        "ucs_code": s.ucs_code,
                    })
                })
                .collect();
            ControlResponse {
                id: req.id,
                ok: true,
                result: json!({ "count": matches.len(), "items": matches }),
            }
        }
        other => ControlResponse {
            id: req.id,
            ok: false,
            result: json!({ "error": format!("Unknown command: {}", other) }),
        },
    }
}

/// Line-delimited JSON control channel over stdio.
pub fn run_json_control_channel() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let resp = match serde_json::from_str::<ControlRequest>(trimmed) {
            Ok(req) => handle_control_request(req),
            Err(e) => ControlResponse {
                id: None,
                ok: false,
                result: json!({ "error": format!("Invalid JSON: {}", e) }),
            },
        };
        if let Ok(out) = serde_json::to_string(&resp) {
            let _ = writeln!(stdout, "{}", out);
            let _ = stdout.flush();
        }
    }
}

/// Stdio JSON-RPC 2.0 MCP server exposing SFXCraft library & audio device tools.
pub fn run_mcp_server() {
    let stdin = io::stdin();
    let mut stdout = io::stdout();
    for line in stdin.lock().lines().map_while(Result::ok) {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        let Ok(msg) = serde_json::from_str::<Value>(trimmed) else {
            continue;
        };
        let id = msg.get("id").cloned().unwrap_or(Value::Null);
        let method = msg.get("method").and_then(|m| m.as_str()).unwrap_or("");

        let reply = match method {
            "initialize" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "protocolVersion": "2024-11-05",
                    "serverInfo": { "name": "sfxcraft-mcp", "version": "0.1.0" },
                    "capabilities": { "tools": {} }
                }
            }),
            "tools/list" => json!({
                "jsonrpc": "2.0",
                "id": id,
                "result": {
                    "tools": [
                        {
                            "name": "search_sounds",
                            "description": "Search SFXCraft sound effects by keyword or UCS category",
                            "inputSchema": {
                                "type": "object",
                                "properties": { "query": { "type": "string" } }
                            }
                        },
                        {
                            "name": "list_devices",
                            "description": "Enumerate available CPAL audio output devices",
                            "inputSchema": { "type": "object", "properties": {} }
                        },
                        {
                            "name": "list_plugins",
                            "description": "List discovered CLAP, VST3, and Audio Unit plugins",
                            "inputSchema": { "type": "object", "properties": {} }
                        },
                        {
                            "name": "get_status",
                            "description": "Return SFXCraft audio engine and library status",
                            "inputSchema": { "type": "object", "properties": {} }
                        }
                    ]
                }
            }),
            "tools/call" => {
                let params = msg.get("params").cloned().unwrap_or(Value::Null);
                let tool_name = params.get("name").and_then(|v| v.as_str()).unwrap_or("");
                let args = params.get("arguments").cloned().unwrap_or(json!({}));
                let cmd = match tool_name {
                    "search_sounds" => "search",
                    "list_devices" => "list_devices",
                    "list_plugins" => "list_plugins",
                    _ => "status",
                };
                let res = handle_control_request(ControlRequest {
                    id: None,
                    command: cmd.to_string(),
                    params: args,
                });
                json!({
                    "jsonrpc": "2.0",
                    "id": id,
                    "result": {
                        "content": [{ "type": "text", "text": res.result.to_string() }]
                    }
                })
            }
            _ => continue,
        };

        if let Ok(out) = serde_json::to_string(&reply) {
            let _ = writeln!(stdout, "{}", out);
            let _ = stdout.flush();
        }
    }
}
