use crate::response::content_type;
use prost::Message;
use reqwest::blocking::Client;
use review::DiffVersion;
use std::error::Error;

const DIFF_VERSION_ROUTE: &str = "/api/diff-version";
const PROTOBUF: &str = "application/x-protobuf";

pub fn fetch_diff_version(origin: &str, selector: &str) -> Result<DiffVersion, Box<dyn Error>> {
    let response = Client::new()
        .get(format!("{origin}{DIFF_VERSION_ROUTE}/{selector}"))
        .send()?;
    assert_eq!(response.status().as_u16(), 200, "{selector} answered");
    let answer_type = content_type(&response);
    assert_eq!(
        answer_type, PROTOBUF,
        "{selector} answered as {answer_type}"
    );
    Ok(DiffVersion::decode(response.bytes()?)?)
}
