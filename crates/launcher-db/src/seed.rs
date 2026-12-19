use launcher_domain::{Game, GamePalette, SourceFeed};

fn steam_art(app_id: u32) -> (String, String, String, String) {
    let base = format!("https://shared.fastly.steamstatic.com/store_item_assets/steam/apps/{app_id}");
    (
        format!("{base}/library_600x900.jpg"),
        format!("{base}/library_hero.jpg"),
        format!("{base}/logo.png"),
        format!("{base}/header.jpg"),
    )
}

#[allow(clippy::too_many_arguments)]
fn game_row(
    id: &str,
    app_id: u32,
    title: &str,
    dev: &str,
    year: u16,
    genres: &[&str],
    origin: &str,
    installed: bool,
    favorite: bool,
    hours: f64,
    last_played: &str,
    size_bytes: u64,
    size_label: &str,
    ach_u: u32,
    ach_t: u32,
    proton: &str,
    hltb: (&str, &str, &str),
    summary: &str,
    gd: (&str, &str, &str, &str),
) -> Game {
    let (cover_url, hero_url, logo_url, header_url) = steam_art(app_id);
    Game {
        id: id.into(),
        dedup_key: format!("steam:{app_id}"),
        title: title.into(),
        steam_app_id: Some(app_id),
        developer: dev.into(),
        release_year: Some(year),
        summary: summary.into(),
        genres: genres.iter().map(|s| (*s).to_string()).collect(),
        origin: origin.into(),
        installed,
        favorite,
        hidden: false,
        playtime_seconds: (hours * 3600.0).round() as u64,
        last_played_label: last_played.into(),
        size_bytes,
        size_label: size_label.into(),
        achievements_unlocked: ach_u,
        achievements_total: ach_t,
        proton_tier: proton.into(),
        hltb_main: hltb.0.into(),
        hltb_extras: hltb.1.into(),
        hltb_complete: hltb.2.into(),
        cover_url,
        hero_url,
        logo_url,
        header_url,
        palette: GamePalette {
            accent: gd.0.into(),
            accent_secondary: gd.1.into(),
            accent_ink: gd.2.into(),
            ambient_rgb: gd.3.into(),
        },
    }
}

pub fn default_demo_games() -> Vec<Game> {
    vec![
        game_row(
            "hollow-knight", 367520, "Hollow Knight", "Team Cherry", 2017,
            &["Metroidvania", "Action", "Indie"], "Steam", true, true, 38.4, "Today",
            9_770_000_000, "9.1 GB", 42, 63, "Linux Native", ("27h", "42h", "64h"),
            "Forge your own path through a vast ruined kingdom of insects and heroes in a classic hand-drawn 2D action adventure.",
            ("#7ea6f2", "#9b8ef0", "#0c0e14", "92, 134, 212"),
        ),
        game_row(
            "cyberpunk", 1091500, "Cyberpunk 2077", "CD PROJEKT RED", 2020,
            &["RPG", "Open World", "Sci-Fi"], "GOG", true, true, 94.2, "Yesterday",
            84_180_000_000, "78.4 GB", 39, 57, "ProtonDB Gold", ("26h", "62h", "105h"),
            "An open-world action-adventure RPG set in Night City, where power, glamour, and body modification define every street.",
            ("#e6f046", "#b9f257", "#0c0e14", "228, 198, 42"),
        ),
        game_row(
            "elden-ring", 1245620, "ELDEN RING", "FromSoftware", 2022,
            &["Action RPG", "Souls-like", "Dark Fantasy"], "Steam", true, true, 142.6, "2 days ago",
            71_720_000_000, "66.8 GB", 36, 42, "ProtonDB Gold", ("60h", "101h", "134h"),
            "Rise, Tarnished, and be guided by grace to brandish the power of the Elden Ring across the Lands Between.",
            ("#e6b35a", "#d98c4a", "#0c0e14", "212, 160, 74"),
        ),
        game_row(
            "hades", 1145360, "Hades", "Supergiant Games", 2020,
            &["Roguelike", "Action", "Indie"], "Steam", true, true, 64.5, "3 days ago",
            12_020_000_000, "11.2 GB", 44, 49, "ProtonDB Platinum", ("23h", "48h", "95h"),
            "Defy the god of the dead as you hack and slash out of the Underworld in this fast-paced rogue-like dungeon crawler.",
            ("#f06c59", "#f29a5e", "#0c0e14", "220, 76, 56"),
        ),
        game_row(
            "celeste", 504230, "Celeste", "Maddy Makes Games", 2018,
            &["Platformer", "Precision", "Indie"], "Managed", true, false, 18.2, "Oct 20",
            1_500_000_000, "1.4 GB", 24, 32, "Linux Native", ("8h", "14h", "39h"),
            "Help Madeline survive her inner demons on her journey to the top of Celeste Mountain across hundreds of hand-crafted screens.",
            ("#e082c8", "#9c85eb", "#0c0e14", "178, 92, 184"),
        ),
        game_row(
            "balatro", 2379780, "Balatro", "LocalThunk", 2024,
            &["Deckbuilder", "Roguelike", "Strategy"], "Steam", true, true, 51.0, "Oct 19",
            215_000_000, "0.2 GB", 19, 31, "ProtonDB Platinum", ("7h", "42h", "160h"),
            "The poker roguelike. Build illegal hands, stack synergistic Jokers, and trigger outrageous score combos.",
            ("#62b6f0", "#68d8c8", "#0c0e14", "70, 152, 224"),
        ),
        game_row(
            "stardew", 413150, "Stardew Valley", "ConcernedApe", 2016,
            &["Farming Sim", "RPG", "Co-op"], "GOG", true, false, 118.0, "Oct 05",
            750_000_000, "0.7 GB", 31, 49, "Linux Native", ("53h", "98h", "168h"),
            "You've inherited your grandfather's old farm plot in Stardew Valley. Armed with hand-me-down tools, start your new life.",
            ("#95e06c", "#5cc98f", "#0c0e14", "86, 178, 114"),
        ),
        game_row(
            "terraria", 105600, "Terraria", "Re-Logic", 2011,
            &["Sandbox", "Survival", "2D"], "Steam", true, false, 82.7, "Sep 22",
            640_000_000, "0.6 GB", 89, 115, "Linux Native", ("51h", "96h", "190h"),
            "Dig, fight, explore, build. Nothing is impossible in this action-packed 2D sandbox adventure.",
            ("#69d4a6", "#5eb5de", "#0c0e14", "76, 174, 146"),
        ),
        game_row(
            "rdr2", 1174180, "Red Dead Redemption 2", "Rockstar Games", 2019,
            &["Open World", "Action", "Story"], "Steam", true, false, 76.4, "Sep 14",
            127_770_000_000, "119.0 GB", 28, 51, "ProtonDB Gold", ("50h", "83h", "185h"),
            "America, 1899. Arthur Morgan and the Van der Linde gang are outlaws on the run across the rugged heartland.",
            ("#eb6a54", "#e69955", "#0c0e14", "204, 62, 54"),
        ),
        game_row(
            "sekiro", 814380, "Sekiro: Shadows Die Twice", "FromSoftware", 2019,
            &["Action", "Stealth", "Souls-like"], "Steam", false, false, 29.1, "Jun 11",
            15_560_000_000, "14.5 GB", 21, 34, "ProtonDB Platinum", ("30h", "43h", "70h"),
            "Carve your own clever path to vengeance as the one-armed wolf in late 1500s Sengoku Japan.",
            ("#e69b5c", "#db7258", "#0c0e14", "212, 134, 72"),
        ),
        game_row(
            "outer-wilds", 753640, "Outer Wilds", "Mobius Digital", 2020,
            &["Exploration", "Mystery", "Sci-Fi"], "Epic", false, false, 16.8, "May 18",
            9_010_000_000, "8.4 GB", 18, 31, "ProtonDB Platinum", ("17h", "23h", "27h"),
            "An open-world mystery about a solar system trapped in an endless 22-minute time loop.",
            ("#f0a354", "#e6cf67", "#0c0e14", "234, 146, 68"),
        ),
        game_row(
            "disco", 632470, "Disco Elysium", "ZA/UM", 2019,
            &["CRPG", "Detective", "Story"], "GOG", false, false, 14.3, "Mar 02",
            11_380_000_000, "10.6 GB", 15, 45, "ProtonDB Platinum", ("23h", "33h", "46h"),
            "A groundbreaking role-playing game where you are a detective with a unique skill system and a whole city block to explore.",
            ("#d49c6e", "#9db3c7", "#0c0e14", "178, 128, 88"),
        ),
    ]
}

pub fn default_demo_sources() -> Vec<SourceFeed> {
    vec![
        SourceFeed {
            id: "nas-feed".into(),
            name: "Personal NAS Feed".into(),
            manifest_url: "https://nas.local/atlas-manifest.json".into(),
            enabled: true,
            item_count: 12,
        },
        SourceFeed {
            id: "indie-oss".into(),
            name: "Indie Open-Source Catalog".into(),
            manifest_url: "https://catalog.example.org/open-games.json".into(),
            enabled: true,
            item_count: 48,
        },
        SourceFeed {
            id: "community-mirror".into(),
            name: "Verified Archive Mirror".into(),
            manifest_url: "https://mirrors.example.org/atlas-v1.json".into(),
            enabled: true,
            item_count: 24,
        },
    ]
}
