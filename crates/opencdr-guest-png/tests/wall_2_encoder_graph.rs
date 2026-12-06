//! WALL-2 (the encoder artefact carries no decoder): the encoder role of `opencdr-guest-png` links no PNG reader and no
//! decompressor. The decoder role links the reader; the graph of each role is read with `cargo tree`, a query that builds
//! nothing. A positive control checks the probe itself: the encoder role must link `opencdr-zlib`, or the probe is blind.

/// The normal-dependency graph of `opencdr-guest-png` with exactly `features`, as `cargo tree` prints it.
fn graph(features: &str) -> Result<String, String> {
    let mut args = vec![
        "tree",
        "-p",
        "opencdr-guest-png",
        "--no-default-features",
        "-e",
        "normal",
        "--locked",
    ];
    if !features.is_empty() {
        args.extend(["--features", features]);
    }
    opencdr_testkit::cargo(&args)
}

/// Whether the crate `name` appears in a `cargo tree` listing as a node (its name is a whole word of the line).
fn links(tree: &str, name: &str) -> bool {
    tree.lines()
        .any(|line| line.split_whitespace().any(|word| word == name))
}

#[test]
fn wall_2_encoder_artefact_links_no_decoder() -> Result<(), String> {
    let encoder = graph("encoder")?;
    if !links(&encoder, "opencdr-zlib") {
        return Err(format!(
            "the probe is blind: the encoder role does not link opencdr-zlib. Graph:\n{encoder}"
        ));
    }
    for banned in ["png", "fdeflate"] {
        if links(&encoder, banned) {
            return Err(format!(
                "the encoder artefact links `{banned}`, a decoder. Graph:\n{encoder}"
            ));
        }
    }
    let decoder = graph("decoder")?;
    if links(&decoder, "opencdr-zlib") {
        return Err(format!(
            "the decoder feature set links opencdr-zlib, an encoder crate. Graph:\n{decoder}"
        ));
    }
    Ok(())
}
