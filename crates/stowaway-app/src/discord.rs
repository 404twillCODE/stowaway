//! Optional Discord Rich Presence over Discord's local IPC named pipe. Needs a Discord
//! application client id supplied by the user; nothing is sent anywhere else.

use crossbeam_channel::{unbounded, Sender};
use std::io::{Read, Write};

pub struct Discord {
    tx: Sender<Option<String>>,
}

fn frame(op: u32, json: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(8 + json.len());
    v.extend_from_slice(&op.to_le_bytes());
    v.extend_from_slice(&(json.len() as u32).to_le_bytes());
    v.extend_from_slice(json.as_bytes());
    v
}

fn read_frame(f: &mut std::fs::File) -> std::io::Result<String> {
    let mut hdr = [0u8; 8];
    f.read_exact(&mut hdr)?;
    let len = u32::from_le_bytes(hdr[4..8].try_into().unwrap()) as usize;
    if len > 1 << 20 {
        return Err(std::io::Error::other("oversized frame"));
    }
    let mut body = vec![0u8; len];
    f.read_exact(&mut body)?;
    Ok(String::from_utf8_lossy(&body).into_owned())
}

fn connect() -> Option<std::fs::File> {
    for i in 0..10 {
        let path = format!("\\\\.\\pipe\\discord-ipc-{i}");
        if let Ok(f) = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(path)
        {
            return Some(f);
        }
    }
    None
}

impl Discord {
    pub fn start(client_id: String) -> Discord {
        let (tx, rx) = unbounded::<Option<String>>();
        std::thread::Builder::new()
            .name("discord-rpc".into())
            .spawn(move || {
                let mut pipe: Option<std::fs::File> = None;
                let mut nonce = 0u64;
                let pid = std::process::id();
                while let Ok(mut want) = rx.recv() {
                    while let Ok(n) = rx.try_recv() {
                        want = n; // latest wins
                    }
                    if pipe.is_none() {
                        if let Some(mut f) = connect() {
                            let hs = format!("{{\"v\":1,\"client_id\":{}}}", serde_json::Value::String(client_id.clone()));
                            if f.write_all(&frame(0, &hs)).is_ok() && read_frame(&mut f).is_ok() {
                                pipe = Some(f);
                            }
                        }
                    }
                    let Some(f) = pipe.as_mut() else { continue };
                    nonce += 1;
                    let activity = match &want {
                        Some(title) => serde_json::json!({ "details": format!("Playing {title}"), "state": "via Launched", "timestamps": { "start": chrono::Utc::now().timestamp() } }),
                        None => serde_json::Value::Null,
                    };
                    let payload = serde_json::json!({ "cmd": "SET_ACTIVITY", "args": { "pid": pid, "activity": activity }, "nonce": nonce.to_string() });
                    if f.write_all(&frame(1, &payload.to_string())).is_err() || read_frame(f).is_err() {
                        pipe = None; // Discord closed; reconnect next time
                    }
                }
            })
            .ok();
        Discord { tx }
    }

    pub fn set(&self, playing: Option<String>) {
        let _ = self.tx.send(playing);
    }
}
