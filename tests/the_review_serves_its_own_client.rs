#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;
#[path = "common/response.rs"]
mod response;

use reqwest::blocking::Client;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const MISSING_ASSETS: [&str; 2] = ["/not_an_asset", "/assets/index.js.map"];

#[test]
fn the_review_serves_its_own_page_and_assets() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::new();

    let page = client.get(format!("{}/", review.origin)).send()?;
    assert_eq!(page.status().as_u16(), 200);
    assert_eq!(response::content_type(&page), "text/html");
    let body = page.text()?;
    assert!(body.contains("./assets/index.js"), "{body}");

    let script = client
        .get(format!("{}/assets/index.js", review.origin))
        .send()?;
    assert_eq!(script.status().as_u16(), 200);
    assert_eq!(response::content_type(&script), "text/javascript");
    let _ = script.bytes()?;

    let stylesheet = client
        .get(format!("{}/assets/style.css", review.origin))
        .send()?;
    assert_eq!(stylesheet.status().as_u16(), 200);
    assert_eq!(response::content_type(&stylesheet), "text/css");
    let _ = stylesheet.bytes()?;

    for path in MISSING_ASSETS {
        let answer = client.get(format!("{}{path}", review.origin)).send()?;
        assert_eq!(answer.status().as_u16(), 404, "{path} answered");
    }

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
