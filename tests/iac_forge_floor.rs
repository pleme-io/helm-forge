fn floor(req: &str) -> (u64, u64, u64) {
    let mut parts = req
        .trim_start_matches(['^', '=', '~', ' '])
        .split('.')
        .map(|p| p.parse::<u64>().expect("numeric version part"));
    (
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
        parts.next().unwrap_or(0),
    )
}

#[test]
fn iac_forge_floor_admits_only_the_one_sekkei_line() {
    let text = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/Cargo.toml"))
        .expect("read Cargo.toml");
    let manifest: toml::Table = text.parse().expect("parse Cargo.toml");
    let req = manifest["dependencies"]["iac-forge"]["version"]
        .as_str()
        .expect("iac-forge version");
    assert!(
        floor(req) >= (0, 2, 1),
        "iac-forge below 0.2.1 admits pleme-io-takumi 0.1.6 beside iac-forge 0.1, which does not compile"
    );
}
