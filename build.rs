use std::io::Error;
use std::io::ErrorKind;
use std::path::Path;

const CLIENT_ASSETS: &str = "frontend/dist";
const CLIENT_PAGE: &str = "frontend/dist/index.html";
const CLIENT_BUILD_COMMAND: &str = "mise run build";

fn main() -> Result<(), Error> {
    println!("cargo::rerun-if-changed=proto");
    std::fs::create_dir_all(Path::new(CLIENT_ASSETS))?;
    if std::env::var("PROFILE").is_ok_and(|profile| profile == "release") {
        println!("cargo::rerun-if-changed={CLIENT_ASSETS}");
        if !Path::new(CLIENT_PAGE).exists() {
            return Err(Error::new(
                ErrorKind::NotFound,
                format!(
                    "a release binary carries the client: {CLIENT_BUILD_COMMAND} before cargo build --release, so {CLIENT_PAGE} exists"
                ),
            ));
        }
    }
    prost_build::compile_protos(&[Path::new("proto/review.v1.proto")], &[Path::new("proto")])
}
