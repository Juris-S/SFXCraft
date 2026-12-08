use serde::{Deserialize, Serialize};
use serde_json::{json, Value};
use sfxcraft_audio::{
    enumerate_output_devices, platform_audio_backend_name, scan_installed_plugins,
    scan_local_folder_cached, CachedEntry, ScanCache,
};
use sfxcraft_core::{build_demo_library, default_collections, search_sounds_parallel, SoundItem};
use std::io::{self, BufRead, Write};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

/// Folders configured in the GUI (`sfxcraft_state.json` next to the executable).
/// Only `local_folders` is read, so unrelated state fields never break headless modes.
#[derive(Deserialize, Default)]
struct StateFolders {
    #[serde(default)]
    local_folders: Vec<PathBuf>,
}

fn exe_sibling(name: &str) -> PathBuf {
    let mut p = std::env::current_exe().unwrap_or_else(|_| PathBuf::from("."));
    p.pop();
    p.push(name);
    p
}

fn configured_folders() -> Vec<PathBuf> {
    std::fs::read_to_string(exe_sibling("sfxcraft_state.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<StateFolders>(&s).ok())
        .unwrap_or_default()
        .local_folders
}

fn load_scan_cache() -> ScanCache {
    std::fs::read_to_string(exe_sibling("sfxcraft_index.json"))
        .ok()
        .and_then(|s| serde_json::from_str::<Vec<CachedEntry>>(&s).ok())
        .map(|v| v.into_iter().map(|e| (e.path.clone(), e)).collect())
        .unwrap_or_default()
}

/// Per-process scan cache keyed by folder list, so repeated requests do not rescan.
static LIBRARY_CACHE: Mutex<Option<(Vec<PathBuf>, Vec<SoundItem>)>> = Mutex::new(None);

fn scan_folders(folders: &[PathBuf]) -> Vec<SoundItem> {
    let prev = load_scan_cache();
    let mut seen = std::collections::HashSet::new();
    let mut out = Vec::new();
    for folder in folders.iter().filter(|f| Path::new(f).exists()) {
        let (items, _) = scan_local_folder_cached(folder, &prev);
        out.extend(items.into_iter().filter(|s| seen.insert(s.id.clone())));
    }
    out
}

/// The library the GUI would show: configured folders when any exist, else the demo
/// library. An explicit `path` scans just that folder instead.
fn load_library(path: Option<&str>) -> Vec<SoundItem> {
    if let Some(p) = path.filter(|p| !p.is_empty()) {
        return scan_folders(&[PathBuf::from(p)]);
    }
    let folders = configured_folders();
    if folders.is_empty() {
        return build_demo_library();
    }
    let mut guard = LIBRARY_CACHE.lock().unwrap_or_else(|e| e.into_inner());
    if let Some((cached_for, items)) = guard.as_ref() {
        if *cached_for == folders {
            return items.clone();
        }
    }
    let items = scan_folders(&folders);
    *guard = Some((folders, items.clone()));
    items
}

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
    let sounds = load_library(req.params.get("path").and_then(|v| v.as_str()));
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

/// Map an MCP tool name to its control command; `None` for unknown tools.
fn tool_command(tool_name: &str) -> Option<&'static str> {
    match tool_name {
        "search_sounds" => Some("search"),
        "list_devices" => Some("list_devices"),
        "list_plugins" => Some("list_plugins"),
        "get_status" => Some("status"),
        _ => None,
    }
}

/// JSON-RPC reply for `tools/call`: tool result, or error -32602 for an unknown tool.
fn mcp_tool_call(id: Value, tool_name: &str, args: Value) -> Value {
    let Some(cmd) = tool_command(tool_name) else {
        return json!({
            "jsonrpc": "2.0",
            "id": id,
            "error": { "code": -32602, "message": format!("Unknown tool: {}", tool_name) }
        });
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
                                "properties": {
                                    "query": { "type": "string" },
                                    "path": { "type": "string", "description": "Optional folder to scan instead of the configured library" }
                                }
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
                mcp_tool_call(id, tool_name, args)
            }
            _ => continue,
        };

        if let Ok(out) = serde_json::to_string(&reply) {
            let _ = writeln!(stdout, "{}", out);
            let _ = stdout.flush();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn unknown_tool_returns_jsonrpc_error() {
        let r = mcp_tool_call(json!(7), "serch_sounds", json!({}));
        assert_eq!(r["id"], json!(7));
        assert_eq!(r["error"]["code"], json!(-32602));
        assert!(r.get("result").is_none());
    }

    #[test]
    fn known_tools_still_resolve() {
        for (name, cmd) in [
            ("search_sounds", "search"),
            ("list_devices", "list_devices"),
            ("list_plugins", "list_plugins"),
            ("get_status", "status"),
        ] {
            assert_eq!(tool_command(name), Some(cmd));
        }
        let r = mcp_tool_call(json!(1), "get_status", json!({}));
        assert!(r.get("error").is_none());
        assert!(r["result"]["content"][0]["text"].is_string());
    }

    #[test]
    fn search_path_scans_explicit_folder() {
        let dir = std::env::temp_dir().join("sfxcraft_ctl_empty_scan");
        let _ = std::fs::create_dir_all(&dir);
        let res = handle_control_request(ControlRequest {
            id: None,
            command: "search".into(),
            params: json!({ "query": "", "path": dir.to_string_lossy() }),
        });
        assert!(res.ok);
        assert_eq!(res.result["count"], json!(0));
    }
}
