use std::io::Error;
use std::path::Path;

const CLIENT_ASSETS: &str = "frontend/dist";

fn main() -> Result<(), Error> {
    println!("cargo::rerun-if-changed=proto");
    std::fs::create_dir_all(Path::new(CLIENT_ASSETS))?;
    if std::env::var("PROFILE").is_ok_and(|profile| profile == "release") {
        println!("cargo::rerun-if-changed={CLIENT_ASSETS}");
    }
    prost_build::compile_protos(&[Path::new("proto/review.v1.proto")], &[Path::new("proto")])
}
