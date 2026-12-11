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
            Kind::Cover => 640,
            Kind::Background => 1600,
            Kind::Logo => 600,
        }
    }
    fn cap(self) -> usize {
        match self {
            Kind::Cover => 80,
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
    file_stamp: Option<(u64, std::time::SystemTime)>,
    checked_at: std::time::Instant,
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
                file_stamp: file_stamp(path),
                checked_at: std::time::Instant::now(),
            }
        });
        slot.last_used = frame;
        // Covers can be repaired or replaced at the same path. Do not cache a
        // decode failure (or an old texture) forever. Limit file stats per tile.
        if !matches!(slot.state, State::Pending)
            && slot.checked_at.elapsed() >= std::time::Duration::from_secs(2)
        {
            slot.checked_at = std::time::Instant::now();
            let stamp = file_stamp(path);
            if slot.file_stamp != stamp {
                slot.file_stamp = stamp;
                slot.state = State::Pending;
                let _ = self.req_tx.send(key);
            }
        }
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

    /// True while the file is queued or still decoding (so callers don't fall back early).
    pub fn is_pending(&self, path: &Path, kind: Kind) -> bool {
        self.slots
            .get(&(path.to_path_buf(), kind))
            .is_some_and(|s| matches!(s.state, State::Pending))
    }

    pub fn clear(&mut self) {
        self.slots.clear();
    }
}

fn file_stamp(path: &Path) -> Option<(u64, std::time::SystemTime)> {
    let meta = std::fs::metadata(path).ok()?;
    Some((meta.len(), meta.modified().ok()?))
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

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{Duration, Instant};

    fn wait_for_decode(cache: &mut ArtCache, ctx: &egui::Context, path: &Path) {
        let key = (path.to_path_buf(), Kind::Cover);
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            cache.pump(ctx);
            if !matches!(cache.slots[&key].state, State::Pending) {
                return;
            }
            assert!(Instant::now() < deadline, "art decoder did not finish");
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn repaired_and_deleted_art_at_the_same_path_is_reloaded() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join("cover.png");
        std::fs::write(&path, b"corrupt image").unwrap();
        let ctx = egui::Context::default();
        let mut cache = ArtCache::new(&ctx);
        assert!(cache.get(&ctx, &path, Kind::Cover, false).is_none());
        wait_for_decode(&mut cache, &ctx, &path);
        assert!(matches!(
            cache.slots[&(path.clone(), Kind::Cover)].state,
            State::Failed
        ));

        image::RgbaImage::new(24, 36).save(&path).unwrap();
        cache
            .slots
            .get_mut(&(path.clone(), Kind::Cover))
            .unwrap()
            .checked_at = Instant::now() - Duration::from_secs(3);
        assert!(cache.get(&ctx, &path, Kind::Cover, false).is_none());
        wait_for_decode(&mut cache, &ctx, &path);
        assert_eq!(
            cache.get(&ctx, &path, Kind::Cover, false).unwrap().size,
            Vec2::new(24.0, 36.0)
        );

        std::fs::remove_file(&path).unwrap();
        cache
            .slots
            .get_mut(&(path.clone(), Kind::Cover))
            .unwrap()
            .checked_at = Instant::now() - Duration::from_secs(3);
        assert!(cache.get(&ctx, &path, Kind::Cover, false).is_none());
        wait_for_decode(&mut cache, &ctx, &path);
        assert!(matches!(
            cache.slots[&(path, Kind::Cover)].state,
            State::Failed
        ));
    }
}
