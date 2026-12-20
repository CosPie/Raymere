use std::{collections::BTreeMap, env, fmt::Write, fs, path::PathBuf};

fn dictionary(name: &str) -> BTreeMap<String, String> {
    let path = format!("../src/i18n/{name}.json");
    println!("cargo:rerun-if-changed={path}");
    serde_json::from_slice(&fs::read(&path).expect("read language pack"))
        .expect("invalid language pack")
}

// Compile only the strings used by Windows surfaces. No catalog parsing or
// WebView is needed when starting silently in the system tray.
fn main() {
    let native = ["quick/layout", "quick/interaction", "shell", "cli"]
        .map(|name| {
            let path = format!("src/{name}.rs");
            println!("cargo:rerun-if-changed={path}");
            fs::read_to_string(path).unwrap()
        })
        .join("\n");
    let languages = dictionary("languages").into_keys().collect::<Vec<_>>();
    let mut code = format!("pub const LANGUAGES: &[&str] = &{languages:?};\n");
    code.push_str("pub fn tr<'a>(lang:&str, zh:&'a str, en:&'a str) -> &'a str { match lang { \"zh\" => zh,\n");
    for lang in languages {
        if lang == "zh" || lang == "en" {
            continue;
        }
        writeln!(code, "{lang:?} => match en {{").unwrap();
        for (key, value) in dictionary(&lang) {
            if native.contains(&format!("{key:?}")) {
                writeln!(code, "{key:?} => {value:?},").unwrap();
            }
        }
        code.push_str("_ => en, },\n");
    }
    code.push_str("_ => en, } }");
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    fs::write(out.join("locale.rs"), code).unwrap();
    tauri_build::build()
}
