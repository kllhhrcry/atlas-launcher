pub mod artwork;
pub mod providers;

use launcher_domain::Game;
use providers::MetadataPatch;

pub use artwork::{extract_palette_from_image_bytes, ArtworkCache, ThumbnailCache, COVER_THUMB_WIDTH};
pub use providers::{
    fetch_protondb_tier, fetch_steam_appdetails, fetch_steamgriddb_cover,
    parse_protondb_summary_json, parse_steam_appdetails_json, parse_steam_storesearch_json,
    pick_best_steam_match, search_steam_store_catalog, MetadataPatch as Patch, OptionalApiKeys,
};

/// Merges metadata patches onto a `Game` in strict waterfall order:
/// `user_overrides` (highest) > ordered `provider_patches` (e.g. Steam, ProtonDB, PCGW, IGDB) > existing game values.
pub fn merge_metadata_waterfall(
    base: &Game,
    provider_patches: &[MetadataPatch],
    user_overrides: Option<&MetadataPatch>,
) -> Game {
    let mut out = base.clone();

    let apply = |target: &mut Game, p: &MetadataPatch| {
        if let Some(t) = &p.title {
            if !t.trim().is_empty() {
                target.title = t.clone();
            }
        }
        if let Some(d) = &p.developer {
            if !d.trim().is_empty() {
                target.developer = d.clone();
            }
        }
        if let Some(y) = p.release_year {
            target.release_year = Some(y);
        }
        if let Some(s) = &p.summary {
            if !s.trim().is_empty() {
                target.summary = s.clone();
            }
        }
        if let Some(g) = &p.genres {
            if !g.is_empty() {
                target.genres = g.clone();
            }
        }
        if let Some(tier) = &p.proton_tier {
            if !tier.trim().is_empty() {
                target.proton_tier = tier.clone();
            }
        }
        if let Some(h) = &p.header_url {
            if !h.trim().is_empty() {
                target.header_url = h.clone();
            }
        }
    };

    // Apply lower-priority patches first, then higher-priority patches, then user overrides last.
    for patch in provider_patches.iter().rev() {
        apply(&mut out, patch);
    }
    if let Some(ov) = user_overrides {
        apply(&mut out, ov);
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use image::{ImageBuffer, ImageFormat, Rgb};
    use launcher_domain::GamePalette;
    use std::io::Cursor;

    fn sample_game() -> Game {
        Game {
            id: "hk".into(),
            dedup_key: "steam:367520".into(),
            title: "Hollow Knight".into(),
            steam_app_id: Some(367520),
            developer: "Unknown".into(),
            release_year: None,
            summary: String::new(),
            genres: vec![],
            origin: "Steam".into(),
            installed: true,
            favorite: false,
            hidden: false,
            playtime_seconds: 0,
            last_played_label: "Never".into(),
            size_bytes: 0,
            size_label: "0 GB".into(),
            achievements_unlocked: 0,
            achievements_total: 0,
            proton_tier: "Unknown".into(),
            hltb_main: "-".into(),
            hltb_extras: "-".into(),
            hltb_complete: "-".into(),
            cover_url: String::new(),
            hero_url: String::new(),
            logo_url: String::new(),
            header_url: String::new(),
            palette: GamePalette::default(),
        }
    }

    #[test]
    fn parses_steam_and_protondb_and_respects_user_override_priority() {
        let steam_json = r#"{
            "367520": {
                "success": true,
                "data": {
                    "name": "Hollow Knight",
                    "short_description": "A hand-drawn 2D adventure.",
                    "developers": ["Team Cherry"],
                    "genres": [{"description": "Action"}, {"description": "Indie"}],
                    "release_date": {"date": "Feb 24, 2017"}
                }
            }
        }"#;
        let steam_patch = parse_steam_appdetails_json(367520, steam_json).expect("steam parsed");
        let tier = parse_protondb_summary_json(r#"{"tier":"platinum"}"#).expect("proton parsed");
        let proton_patch = MetadataPatch {
            proton_tier: Some(tier),
            ..Default::default()
        };
        let user_override = MetadataPatch {
            title: Some("Hollow Knight: Voidheart".into()),
            ..Default::default()
        };

        let merged = merge_metadata_waterfall(
            &sample_game(),
            &[steam_patch, proton_patch],
            Some(&user_override),
        );
        assert_eq!(merged.title, "Hollow Knight: Voidheart");
        assert_eq!(merged.developer, "Team Cherry");
        assert_eq!(merged.release_year, Some(2017));
        assert_eq!(merged.proton_tier, "ProtonDB Platinum");
        assert_eq!(merged.genres, vec!["Action", "Indie"]);
    }

    #[test]
    fn decodes_real_png_artwork_into_two_tone_glass_dusk_palette() {
        let img = ImageBuffer::from_fn(32, 32, |x, _| {
            if x < 24 {
                Rgb([238u8, 218u8, 42u8]) // Cyberpunk yellow
            } else {
                Rgb([80u8, 215u8, 190u8]) // Secondary cyan
            }
        });
        let mut png_bytes = Cursor::new(Vec::new());
        img.write_to(&mut png_bytes, ImageFormat::Png).expect("encode png");

        let pal = extract_palette_from_image_bytes(png_bytes.get_ref()).expect("palette");
        assert_eq!(pal.accent_ink, "#0c0e14");
        assert_ne!(pal.accent, pal.accent_secondary);

        let dir = std::env::temp_dir().join(format!("atlas-thumb-test-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let cache = artwork::ThumbnailCache::new(&dir);
        let big = ImageBuffer::from_fn(600, 900, |_, _| Rgb([100u8, 150u8, 220u8]));
        let mut big_png = Cursor::new(Vec::new());
        big.write_to(&mut big_png, ImageFormat::Png).expect("encode big");
        let thumb_path = cache
            .get_or_generate_jpeg("hollow-knight", big_png.get_ref(), artwork::COVER_THUMB_WIDTH)
            .expect("thumb generated");
        let (tw, _) = image::image_dimensions(&thumb_path).expect("thumb dims");
        assert_eq!(tw, artwork::COVER_THUMB_WIDTH);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn parses_steam_storesearch_results() {
        let raw = r#"{
            "total": 2,
            "items": [
                {
                    "id": 367520,
                    "name": "Hollow Knight",
                    "tiny_image": "https://cdn.example/tiny.jpg",
                    "metascore": "87",
                    "price": { "final": 1499 }
                },
                {
                    "id": 440,
                    "name": "Team Fortress 2",
                    "tiny_image": "https://cdn.example/tf2.jpg",
                    "metascore": "",
                    "price": { "final": 0 }
                }
            ]
        }"#;
        let hits = parse_steam_storesearch_json(raw).expect("storesearch parsed");
        assert_eq!(hits.len(), 2);
        assert_eq!(hits[0].app_id, 367520);
        assert_eq!(hits[0].metascore.as_deref(), Some("87"));
        assert_eq!(hits[0].price_label.as_deref(), Some("$14.99"));
        assert_eq!(hits[1].price_label.as_deref(), Some("Free"));
        assert!(hits[0].cover_url.contains("367520/library_600x900.jpg"));

        // Ensure best-match prefers exact base game over soundtracks/demos
        let candidates = vec![
            launcher_domain::SteamCatalogMatch {
                app_id: 999,
                title: "Hollow Knight - Official Soundtrack".into(),
                tiny_image: String::new(),
                cover_url: String::new(),
                hero_url: String::new(),
                header_url: String::new(),
                logo_url: String::new(),
                metascore: None,
                price_label: None,
            },
            hits[0].clone(),
        ];
        let best = pick_best_steam_match("Hollow Knight", &candidates).expect("best");
        assert_eq!(best.app_id, 367520);
    }
}
