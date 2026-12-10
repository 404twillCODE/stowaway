//! Confidence-based "is this directory a game?" classifier. It never executes
//! anything: it looks at file names, sizes and executable version resources.

use crate::util::{exe_info, ExeInfo};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct Verdict {
    pub score: f32,
    pub title: String,
    pub exe: Option<PathBuf>,
    pub reasons: Vec<String>,
}

const NEG_EXE: &[&str] = &[
    "unins",
    "uninstall",
    "setup",
    "install",
    "crash",
    "report",
    "redist",
    "vcredist",
    "vc_redist",
    "dxsetup",
    "dxwebsetup",
    "dotnet",
    "ndp",
    "easyanticheat",
    "easy anti",
    "battleye",
    "beclient",
    "eosinstaller",
    "anticheat",
    "updater",
    "update",
    "helper",
    "webhelper",
    "cefsubprocess",
    "crashpad",
    "handler",
    "oalinst",
    "physx",
    "7z",
    "notification_helper",
    "gamingrepair",
    "bootstrapper",
    "diagnos",
    "vulkan-1",
    "msiexec",
    "createdump",
    "dumpuploader",
    "wininst",
    "cleanup",
    "repair",
    "benchmarktool",
];

/// Names that are only weak negatives: many real games ship a `launcher.exe`.
const WEAK_NEG_EXE: &[&str] = &[
    "launcher",
    "config",
    "settings",
    "editor",
    "tool",
    "server",
    "dedicated",
];

const BLOCKED_PATH_PARTS: &[&str] = &[
    "\\windows\\",
    "\\$recycle.bin",
    "\\system volume information",
    "\\windowsapps",
    "\\common files\\",
    "\\microsoft visual studio",
    "\\jetbrains",
    "\\adobe",
    "\\microsoft office",
    "\\nvidia corporation",
    "\\windows kits",
    "\\dotnet",
    "\\java\\",
    "\\python",
    "\\nodejs",
    "\\node_modules",
    "\\.git\\",
    "\\appdata\\local\\temp",
    "\\programdata\\microsoft",
    "\\msys64",
    "\\.cargo",
    "\\.rustup",
    "\\windows defender",
    "\\google\\chrome",
    "\\microsoft\\edge",
    "\\mozilla firefox",
    "\\7-zip",
    "\\vmware",
    "\\virtualbox",
    "\\docker",
    "\\steam\\steamapps\\common\\steamworks shared",
    "\\steamapps\\common\\steam controller configs",
    "\\program files\\git",
    "\\obs-studio",
    "\\discord",
    "\\microsoft sql server",
    "\\intel\\",
    "\\amd\\",
    "\\rockstar games\\launcher",
    "\\rockstar games\\social club",
    "\\riot vanguard",
    "\\riot client",
    "\\epic games\\launcher",
    "\\epic online services",
    "\\battle.net\\",
    "\\realtek",
    "\\razer",
    "\\logitech",
    "\\corsair",
    "\\steelseries",
    "\\msi afterburner",
];

/// Game-store clients and similar: they are not games and must never be listed as one.
const LAUNCHER_EXES: &[&str] = &[
    "steam.exe",
    "epicgameslauncher.exe",
    "battle.net.exe",
    "battle.net launcher.exe",
    "galaxyclient.exe",
    "ubisoftconnect.exe",
    "upc.exe",
    "eadesktop.exe",
    "origin.exe",
    "riotclientservices.exe",
    "riotclientux.exe",
    "playnite.desktopapp.exe",
    "launcher.exe.rockstar",
    "itch.exe",
    "amazon games.exe",
    "xboxpcapp.exe",
];

const GAME_COMPANIES: &[&str] = &[
    "valve",
    "epic games",
    "ubisoft",
    "electronic arts",
    "blizzard",
    "bethesda",
    "cd projekt",
    "rockstar",
    "square enix",
    "capcom",
    "bandai namco",
    "sega",
    "paradox",
    "devolver",
    "2k",
    "take-two",
    "activision",
    "konami",
    "team17",
    "remedy",
    "id software",
    "arkane",
    "firaxis",
    "larian",
    "riot games",
    "mojang",
    "supergiant",
    "re-logic",
    "landfall",
    "playstack",
    "annapurna",
    "focus",
    "thq",
    "deep silver",
    "warner bros",
    "frontier developments",
    "krafton",
    "nexon",
    "coffee stain",
    "mediatonic",
    "obsidian",
    "naughty dog",
    "from software",
    "fromsoftware",
    "gearbox",
    "creative assembly",
    "relic",
    "gaijin",
    "wargaming",
    "hello games",
    "ninja kiwi",
    "behaviour interactive",
    "kojima",
];

const ASSET_EXTS: &[&str] = &[
    "pak", "pck", "bsa", "ba2", "vpk", "wad", "arc", "bundle", "assets", "forge", "upk", "uasset",
    "xp3", "rpa", "resource", "resS", "bank", "fsb", "xnb", "gcf", "big", "cpk", "psarc", "ucas",
    "utoc", "npk",
];

fn lower(s: &std::ffi::OsStr) -> String {
    s.to_string_lossy().to_lowercase()
}

pub fn publisher_is_game_company(publisher: &str) -> bool {
    let p = publisher.to_lowercase();
    !p.is_empty() && GAME_COMPANIES.iter().any(|g| p.contains(g))
}

pub fn is_blocked_path(p: &Path) -> bool {
    let mut s = p.to_string_lossy().to_lowercase().replace('/', "\\");
    if !s.ends_with('\\') {
        s.push('\\');
    }
    BLOCKED_PATH_PARTS.iter().any(|b| s.contains(b))
}

pub fn is_negative_exe(name_lower: &str) -> bool {
    NEG_EXE.iter().any(|n| name_lower.contains(n))
}

fn weak_negative(name_lower: &str) -> bool {
    WEAK_NEG_EXE.iter().any(|n| name_lower.contains(n))
}

/// Turns a folder or exe name into a readable title.
pub fn pretty_title(raw: &str) -> String {
    let stem = raw.trim_end_matches(".exe").trim_end_matches(".EXE");
    let mut s = String::with_capacity(stem.len() + 4);
    let chars: Vec<char> = stem.chars().collect();
    for (i, &c) in chars.iter().enumerate() {
        if c == '_' || c == '.' {
            s.push(' ');
            continue;
        }
        // split camelCase: "DarkSouls" -> "Dark Souls"
        if i > 0 && c.is_uppercase() && chars[i - 1].is_lowercase() {
            s.push(' ');
        }
        s.push(c);
    }
    let t = s.split_whitespace().collect::<Vec<_>>().join(" ");
    for suffix in [" Win64", " x64", " x86", " Shipping", " Win32", " 64"] {
        if let Some(stripped) = t.strip_suffix(suffix) {
            return stripped.to_string();
        }
    }
    t
}

fn generic_product(name: &str) -> bool {
    let l = name.to_lowercase();
    l.len() < 2
        || l.len() > 64
        || [
            "bootstrappackagedgame",
            "unity",
            "unreal",
            "microsoft",
            "game",
            "application",
            "launcher",
            "shipping",
            "win64",
            "client",
        ]
        .iter()
        .any(|g| l == *g || l.starts_with("unity player") || l.starts_with("unrealengine"))
        || l.contains(".exe")
}

struct Entry {
    name: String,
    path: PathBuf,
    is_dir: bool,
    len: u64,
}

fn list(dir: &Path) -> Vec<Entry> {
    let Ok(rd) = std::fs::read_dir(dir) else {
        return Vec::new();
    };
    rd.flatten()
        .filter_map(|e| {
            let md = e.metadata().ok()?;
            Some(Entry {
                name: lower(&e.file_name()),
                path: e.path(),
                is_dir: md.is_dir(),
                len: md.len(),
            })
        })
        .collect()
}

/// Examines `dir` (not recursively beyond a few well-known sub-folders).
/// Returns `None` when there is no candidate executable at all.
pub fn classify_dir(dir: &Path) -> Option<Verdict> {
    if is_blocked_path(dir) {
        return None;
    }
    let top = list(dir);
    if top.is_empty() {
        return None;
    }
    let mut reasons: Vec<String> = Vec::new();
    let mut score: f32 = 0.0;
    let add = |score: &mut f32, v: f32, why: &str, reasons: &mut Vec<String>| {
        *score += v;
        reasons.push(why.to_string());
    };

    // Gather executables from the root and common binary sub-folders.
    let mut exes: Vec<&Entry> = top
        .iter()
        .filter(|e| !e.is_dir && e.name.ends_with(".exe"))
        .collect();
    let mut sub_entries: Vec<Entry> = Vec::new();
    for e in top.iter().filter(|e| e.is_dir) {
        if matches!(
            e.name.as_str(),
            "bin" | "bin64" | "x64" | "win64" | "binaries" | "game" | "bin_x64"
        ) {
            sub_entries.extend(list(&e.path));
            if e.name == "binaries" {
                if let Some(w) = top
                    .iter()
                    .find(|x| x.name == "binaries")
                    .map(|x| x.path.join("Win64"))
                {
                    sub_entries.extend(list(&w));
                }
            }
        }
        // Unreal: <Game>\Binaries\Win64
        if e.is_dir && !matches!(e.name.as_str(), "engine" | "bin" | "binaries") {
            let w = e.path.join("Binaries").join("Win64");
            if w.is_dir() {
                sub_entries.extend(list(&w));
            }
        }
    }
    let names: std::collections::HashSet<&str> = top
        .iter()
        .chain(sub_entries.iter())
        .map(|e| e.name.as_str())
        .collect();
    exes.extend(
        sub_entries
            .iter()
            .filter(|e| !e.is_dir && e.name.ends_with(".exe")),
    );
    if exes.is_empty()
        || exes
            .iter()
            .any(|e| LAUNCHER_EXES.contains(&e.name.as_str()))
    {
        return None;
    }

    // ----- negatives that mark ordinary desktop software
    let electron = names.contains("chrome_100_percent.pak")
        || names.contains("libcef.dll") && !names.contains("unityplayer.dll");
    let app_asar = top.iter().any(|e| e.is_dir && e.name == "resources")
        && names.contains("ffmpeg.dll")
        && names.contains("icudtl.dat");
    if electron || app_asar {
        score -= 0.8;
        reasons.push("looks like an Electron/CEF desktop app".into());
    }
    if names.contains("qt5core.dll") || names.contains("qt6core.dll") {
        score -= 0.3;
        reasons.push("Qt desktop application".into());
    }
    if names.contains("python3.dll")
        || names.contains("jvm.dll")
        || names.contains("coreclr.dll") && !names.contains("unityplayer.dll")
    {
        score -= 0.2;
    }

    // ----- engine signatures
    let has_data_dir = top.iter().any(|e| e.is_dir && e.name.ends_with("_data"));
    if names.contains("unityplayer.dll") && (has_data_dir || names.contains("gameassembly.dll")) {
        add(&mut score, 0.75, "Unity player", &mut reasons);
    } else if top.iter().any(|e| e.is_dir && e.name == "engine")
        && top
            .iter()
            .any(|e| e.is_dir && e.name == "binaries" || e.name.ends_with("-win64-shipping.exe"))
        || sub_entries
            .iter()
            .any(|e| e.name.ends_with("-win64-shipping.exe"))
    {
        add(&mut score, 0.75, "Unreal Engine layout", &mut reasons);
    }
    if top.iter().any(|e| e.name.ends_with(".pck")) && exes.iter().any(|e| e.name.ends_with(".exe"))
    {
        add(&mut score, 0.50, "Godot data pack", &mut reasons);
    }
    if names.contains("data.win") || names.contains("game.droid") {
        add(&mut score, 0.50, "GameMaker data", &mut reasons);
    }
    if top.iter().any(|e| e.is_dir && e.name == "renpy") {
        add(&mut score, 0.65, "Ren'Py game", &mut reasons);
    }
    if names.contains("package.nw")
        || (names.contains("nw.dll") && top.iter().any(|e| e.is_dir && e.name == "www"))
    {
        add(&mut score, 0.40, "NW.js/RPG Maker game", &mut reasons);
    }
    if names.contains("gameinfo.txt")
        || names.contains("hl2.exe")
        || names.contains("engine.dll") && names.contains("tier0.dll")
    {
        add(&mut score, 0.40, "Source engine game", &mut reasons);
    }
    if top
        .iter()
        .any(|e| e.name.starts_with("goggame-") && e.name.ends_with(".info"))
    {
        add(&mut score, 0.80, "GOG game info file", &mut reasons);
    }
    if names.contains("steam_appid.txt") {
        add(&mut score, 0.40, "steam_appid.txt present", &mut reasons);
    }
    if names.contains("steam_api64.dll") || names.contains("steam_api.dll") {
        add(&mut score, 0.35, "Steamworks library", &mut reasons);
    }
    if names.contains("galaxy64.dll")
        || names.contains("galaxy.dll")
        || names.contains("eossdk-win64-shipping.dll")
    {
        add(&mut score, 0.30, "GOG/Epic online SDK", &mut reasons);
    }
    for dll in [
        "openvr_api.dll",
        "bink2w64.dll",
        "binkw64.dll",
        "nvngx_dlss.dll",
        "amd_ags_x64.dll",
        "xinput1_3.dll",
        "xinput9_1_0.dll",
        "fmodstudio.dll",
        "fmod.dll",
        "fmodex64.dll",
        "libfmod.dll",
        "wwisesdk.dll",
        "openal32.dll",
        "discord-rpc.dll",
        "physx3_x64.dll",
        "physx3common_x64.dll",
    ] {
        if names.contains(dll) {
            add(&mut score, 0.12, "game middleware library", &mut reasons);
            break;
        }
    }
    if names.contains("d3dcompiler_47.dll") && names.contains("sdl2.dll") {
        add(&mut score, 0.10, "SDL2 + D3D runtime", &mut reasons);
    } else if names.contains("sdl2.dll") || names.contains("sdl3.dll") {
        add(&mut score, 0.08, "SDL runtime", &mut reasons);
    }
    // asset containers and big data files
    let asset_hit = top.iter().chain(sub_entries.iter()).any(|e| {
        !e.is_dir
            && e.name
                .rsplit_once('.')
                .is_some_and(|(_, x)| ASSET_EXTS.contains(&x))
    });
    if asset_hit && !electron {
        add(&mut score, 0.25, "game asset archives", &mut reasons);
    }
    let mut big = top
        .iter()
        .filter(|e| !e.is_dir)
        .map(|e| e.len)
        .max()
        .unwrap_or(0);
    for e in top.iter().filter(|e| {
        e.is_dir
            && matches!(
                e.name.as_str(),
                "data" | "content" | "paks" | "assets" | "movies" | "maps" | "resources"
            )
    }) {
        big = big.max(list(&e.path).iter().map(|x| x.len).max().unwrap_or(0));
    }
    if big > 500 * 1024 * 1024 {
        add(&mut score, 0.25, "very large data file", &mut reasons);
    } else if big > 100 * 1024 * 1024 {
        add(&mut score, 0.12, "large data file", &mut reasons);
    }
    let lp = dir.to_string_lossy().to_lowercase().replace('/', "\\");
    if [
        "\\games\\",
        "\\steamapps\\common\\",
        "\\xboxgames\\",
        "\\epic games\\",
        "\\gog games\\",
        "\\gog galaxy\\games\\",
        "\\ea games\\",
        "\\ubisoft game launcher\\games\\",
        "\\riot games\\",
        "\\roms\\",
        "\\my games\\",
    ]
    .iter()
    .any(|h| lp.contains(h))
    {
        add(&mut score, 0.15, "lives under a games folder", &mut reasons);
    }

    // ----- pick the executable
    let folder_name = dir.file_name().map(lower).unwrap_or_default();
    let fkey: String = folder_name
        .chars()
        .filter(|c| c.is_alphanumeric())
        .collect();
    let mut best: Option<(&Entry, f32)> = None;
    for e in &exes {
        if is_negative_exe(&e.name) {
            continue;
        }
        let ekey: String = e
            .name
            .trim_end_matches(".exe")
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect();
        let mut s = 0.0f32;
        if !fkey.is_empty() && (ekey.contains(&fkey) || fkey.contains(&ekey) && ekey.len() > 2) {
            s += 3.0;
        }
        if weak_negative(&e.name) {
            s -= 2.0;
        }
        if e.name.ends_with("-win64-shipping.exe") {
            s -= 0.5; // prefer the root stub when present, it launches the same game
        }
        let in_root = top.iter().any(|t| std::ptr::eq(t, *e));
        if in_root {
            s += 0.5;
        }
        s += ((e.len as f64).ln_1p() / 25.0) as f32;
        if best.is_none_or(|(_, bs)| s > bs) {
            best = Some((e, s));
        }
    }
    let (exe_entry, _) = best?;
    let exe_path = exe_entry.path.clone();
    let info: ExeInfo = if score > -0.5 {
        exe_info(&exe_path)
    } else {
        ExeInfo::default()
    };

    if let Some(c) = info.company.as_deref().map(str::to_lowercase) {
        if GAME_COMPANIES.iter().any(|g| c.contains(g)) {
            add(
                &mut score,
                0.30,
                "known game publisher in executable",
                &mut reasons,
            );
        }
    }
    if exe_entry.len > 20 * 1024 * 1024 {
        add(&mut score, 0.08, "large executable", &mut reasons);
    }
    if top
        .iter()
        .any(|e| e.name.starts_with("unins") && e.name.ends_with(".exe"))
        && score > 0.0
    {
        add(&mut score, 0.05, "installed via an installer", &mut reasons);
    }

    // title: executable ProductName if specific, else the folder name
    let title = match info.product_name.as_deref().filter(|p| !generic_product(p)) {
        Some(p) => p.trim().to_string(),
        None => {
            let from_folder = pretty_title(dir.file_name()?.to_string_lossy().as_ref());
            if from_folder.is_empty() || from_folder.len() < 2 {
                pretty_title(&exe_entry.name)
            } else {
                from_folder
            }
        }
    };

    Some(Verdict {
        score: score.clamp(0.0, 1.0),
        title,
        exe: Some(exe_path),
        reasons,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;

    fn touch(p: &Path, size: usize) {
        if let Some(d) = p.parent() {
            fs::create_dir_all(d).unwrap();
        }
        fs::write(p, vec![0u8; size]).unwrap();
    }

    #[test]
    fn unity_game_scores_high() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("My Cool Game");
        touch(&g.join("MyCoolGame.exe"), 600_000);
        touch(&g.join("UnityPlayer.dll"), 1000);
        touch(&g.join("MyCoolGame_Data").join("level0"), 100);
        touch(&g.join("UnityCrashHandler64.exe"), 1000);
        let v = classify_dir(&g).unwrap();
        assert!(v.score >= 0.7, "{:?}", v);
        assert_eq!(v.title, "My Cool Game");
        assert!(v.exe.unwrap().ends_with("MyCoolGame.exe"));
    }

    #[test]
    fn installer_only_folder_is_not_a_candidate() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("Setup Files");
        touch(&g.join("setup.exe"), 5000);
        touch(&g.join("unins000.exe"), 5000);
        assert!(classify_dir(&g).is_none());
    }

    #[test]
    fn plain_utility_scores_low() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("SomeTool");
        touch(&g.join("SomeTool.exe"), 5000);
        touch(&g.join("readme.txt"), 10);
        let v = classify_dir(&g).unwrap();
        assert!(v.score < crate::model::REVIEW_THRESHOLD, "{:?}", v);
    }

    #[test]
    fn electron_app_with_pak_is_rejected() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("ChatApp");
        touch(&g.join("ChatApp.exe"), 90_000);
        touch(&g.join("chrome_100_percent.pak"), 100);
        touch(&g.join("resources.pak"), 100);
        touch(&g.join("libcef.dll"), 100);
        let v = classify_dir(&g).unwrap();
        assert!(v.score < crate::model::REVIEW_THRESHOLD, "{:?}", v);
    }

    #[test]
    fn unreal_layout_detected_and_prefers_root_stub() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("Big Shooter");
        touch(&g.join("BigShooter.exe"), 200_000);
        touch(&g.join("Engine").join("x.txt"), 1);
        touch(
            &g.join("BigShooter")
                .join("Binaries")
                .join("Win64")
                .join("BigShooter-Win64-Shipping.exe"),
            500_000,
        );
        let v = classify_dir(&g).unwrap();
        assert!(v.score >= 0.7, "{:?}", v);
        assert!(v.exe.unwrap().ends_with("BigShooter.exe"));
    }

    #[test]
    fn gog_info_file_is_strong() {
        let t = crate::testutil::tmp().unwrap();
        let g = t.path().join("Old Classic");
        touch(&g.join("classic.exe"), 5000);
        touch(&g.join("goggame-1207658.info"), 10);
        assert!(classify_dir(&g).unwrap().score >= 0.7);
    }

    #[test]
    fn blocked_paths() {
        assert!(is_blocked_path(Path::new("C:\\Windows\\System32")));
        assert!(is_blocked_path(Path::new(
            "C:\\Program Files\\Adobe\\Photoshop"
        )));
        assert!(!is_blocked_path(Path::new("D:\\Games\\Hades")));
    }

    #[test]
    fn titles() {
        assert_eq!(pretty_title("DarkSouls"), "Dark Souls");
        assert_eq!(pretty_title("my_game.exe"), "my game");
        assert_eq!(pretty_title("Game Win64 Shipping.exe"), "Game Win64");
    }
}
