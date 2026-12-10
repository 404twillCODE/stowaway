//! Lazy, off-thread artwork loading with a bounded LRU texture cache.

use crossbeam_channel::{unbounded, Receiver, Sender};
use eframe::egui::{self, ColorImage, TextureHandle, TextureId, TextureOptions, Vec2};
use std::collections::HashMap;
use std::path::{Path, PathBuf};

#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Kind {
    Cover,
    Background,
    Logo,
}

impl Kind {
    fn max_dim(self) -> u32 {
        match self {
            Kind::Cover => 420,
            Kind::Background => 1600,
            Kind::Logo => 600,
        }
    }
    fn cap(self) -> usize {
        match self {
            Kind::Cover => 220,
            Kind::Background => 8,
            Kind::Logo => 32,
        }
    }
}

type Key = (PathBuf, Kind);

struct Decoded {
    key: Key,
    image: Option<(usize, usize, Vec<u8>)>,
}

enum State {
    Pending,
    Ready {
        tex: TextureHandle,
        size: Vec2,
        at: f64,
    },
    Failed,
}

struct Slot {
    state: State,
    last_used: u64,
}

pub struct ArtCache {
    req_tx: Sender<Key>,
    res_rx: Receiver<Decoded>,
    slots: HashMap<Key, Slot>,
    frame: u64,
}

pub struct Art {
    pub id: TextureId,
    pub size: Vec2,
    /// 0..1 fade-in progress.
    pub fade: f32,
}

impl ArtCache {
    pub fn new(ctx: &egui::Context) -> ArtCache {
        let (req_tx, req_rx) = unbounded::<Key>();
        let (res_tx, res_rx) = unbounded::<Decoded>();
        for i in 0..3 {
            let rx = req_rx.clone();
            let tx = res_tx.clone();
            let ctx = ctx.clone();
            std::thread::Builder::new()
                .name(format!("art-decode-{i}"))
                .spawn(move || {
                    while let Ok(key) = rx.recv() {
                        let image = decode(&key.0, key.1.max_dim());
                        if tx.send(Decoded { key, image }).is_err() {
                            return;
                        }
                        ctx.request_repaint();
                    }
                })
                .ok();
        }
        ArtCache {
            req_tx,
            res_rx,
            slots: HashMap::new(),
            frame: 0,
        }
    }

    /// Call once per frame: uploads a few decoded images and evicts old textures.
    pub fn pump(&mut self, ctx: &egui::Context) {
        self.frame += 1;
        let now = ctx.input(|i| i.time);
        for _ in 0..8 {
            let Ok(d) = self.res_rx.try_recv() else { break };
            let state = match d.image {
                Some((w, h, px)) => {
                    let img = ColorImage::from_rgba_unmultiplied([w, h], &px);
                    let tex =
                        ctx.load_texture(d.key.0.to_string_lossy(), img, TextureOptions::LINEAR);
                    State::Ready {
                        tex,
                        size: Vec2::new(w as f32, h as f32),
                        at: now,
                    }
                }
                None => State::Failed,
            };
            if let Some(s) = self.slots.get_mut(&d.key) {
                s.state = state;
            }
        }
        if !self.res_rx.is_empty() {
            ctx.request_repaint();
        }
        // evict per kind
        for kind in [Kind::Cover, Kind::Background, Kind::Logo] {
            let mut keys: Vec<(&Key, u64)> = self
                .slots
                .iter()
                .filter(|(k, _)| k.1 == kind)
                .map(|(k, s)| (k, s.last_used))
                .collect();
            if keys.len() > kind.cap() {
                keys.sort_by_key(|(_, u)| *u);
                let drop: Vec<Key> = keys
                    .iter()
                    .take(keys.len() - kind.cap())
                    .filter(|(_, u)| *u + 2 < self.frame)
                    .map(|(k, _)| (*k).clone())
                    .collect();
                for k in drop {
                    self.slots.remove(&k);
                }
            }
        }
    }

    /// Returns the texture if loaded (queueing a decode otherwise).
    pub fn get(
        &mut self,
        ctx: &egui::Context,
        path: &Path,
        kind: Kind,
        animate: bool,
    ) -> Option<Art> {
        let key = (path.to_path_buf(), kind);
        let frame = self.frame;
        let slot = self.slots.entry(key.clone()).or_insert_with(|| {
            let _ = self.req_tx.send(key.clone());
            Slot {
                state: State::Pending,
                last_used: frame,
            }
        });
        slot.last_used = frame;
        match &slot.state {
            State::Ready { tex, size, at } => {
                let fade = if animate {
                    ((ctx.input(|i| i.time) - at) / 0.28).clamp(0.0, 1.0) as f32
                } else {
                    1.0
                };
                if fade < 1.0 {
                    ctx.request_repaint();
                }
                Some(Art {
                    id: tex.id(),
                    size: *size,
                    fade,
                })
            }
            _ => None,
        }
    }

    pub fn is_pending(&self, path: &Path, kind: Kind) -> bool {
        self.slots
            .get(&(path.to_path_buf(), kind))
            .is_some_and(|s| matches!(s.state, State::Pending))
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

fn decode(path: &Path, max: u32) -> Option<(usize, usize, Vec<u8>)> {
    let meta = std::fs::metadata(path).ok()?;
    if meta.len() > 60 * 1024 * 1024 {
        return None; // refuse absurd files
    }
    let reader = image::ImageReader::open(path)
        .ok()?
        .with_guessed_format()
        .ok()?;
    let mut limits = image::Limits::default();
    limits.max_alloc = Some(512 * 1024 * 1024);
    let mut reader = reader;
    reader.limits(limits);
    let img = reader.decode().ok()?;
    let img = if img.width() > max || img.height() > max {
        img.thumbnail(max, max)
    } else {
        img
    };
    let rgba = img.to_rgba8();
    Some((
        rgba.width() as usize,
        rgba.height() as usize,
        rgba.into_raw(),
    ))
}
