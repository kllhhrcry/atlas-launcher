use launcher_domain::ThemeManifest;
use std::env;
use std::fs;
use std::process;

fn main() {
    let args: Vec<String> = env::args().collect();
    if args.len() < 2 {
        eprintln!(
            "Atlas Package CLI\nUsage:\n  launcher-pkg-cli pack-theme <theme.json> <theme.css> <out.ltheme>\n  launcher-pkg-cli verify-theme <bundle.ltheme> [bundle.sig.json]"
        );
        process::exit(1);
    }

    match args[1].as_str() {
        "pack-theme" if args.len() == 5 => {
            let m_raw = fs::read_to_string(&args[2]).expect("read theme.json");
            let manifest: ThemeManifest = serde_json::from_str(&m_raw).expect("parse theme.json");
            let css = fs::read_to_string(&args[3]).expect("read theme.css");
            let packed = launcher_themes::pack_ltheme_bytes(&manifest, &css).expect("pack .ltheme");
            fs::write(&args[4], &packed).expect("write .ltheme");
            println!("Packed {} ({} bytes)", args[4], packed.len());
        }
        "verify-theme" if args.len() >= 3 => {
            let bytes = fs::read(&args[2]).expect("read .ltheme");
            let loaded = launcher_themes::unpack_ltheme_bytes(&bytes).expect("verify .ltheme");
            if let Some(sig_path) = args.get(3) {
                let sig_raw = fs::read_to_string(sig_path).expect("read sig.json");
                let sig: launcher_pkg_cli::BundleSignature =
                    serde_json::from_str(&sig_raw).expect("parse sig.json");
                launcher_pkg_cli::verify_bundle_bytes(&bytes, &sig).expect("signature valid");
                println!("Ed25519 signature verified for {}", loaded.manifest.id);
            }
            println!(
                "Verified theme '{}' v{} (clean_css={})",
                loaded.manifest.id, loaded.manifest.version, loaded.sanitized_css.clean
            );
        }
        _ => {
            eprintln!("Unknown command or wrong arguments.");
            process::exit(2);
        }
    }
}
