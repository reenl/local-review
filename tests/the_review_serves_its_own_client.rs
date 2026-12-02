mod common;

use reqwest::blocking::Client;
use reqwest::blocking::Response;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

fn content_type(response: &Response) -> String {
    response
        .headers()
        .get("content-type")
        .and_then(|value| value.to_str().ok())
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn the_review_serves_its_own_page_and_assets() -> TestResult {
    let temporary = tempfile::tempdir()?;
    let mut review = common::start(&["--no-open"], temporary.path())?;
    let client = Client::new();

    let page = client.get(format!("{}/", review.origin)).send()?;
    let page_status = page.status().as_u16();
    let page_type = content_type(&page);
    let body = page.text()?;
    assert_eq!(page_status, 200);
    assert_eq!(page_type, "text/html");
    assert!(body.contains("./assets/index.js"), "{body}");

    let script = client
        .get(format!("{}/assets/index.js", review.origin))
        .send()?;
    assert_eq!(script.status().as_u16(), 200);
    assert_eq!(content_type(&script), "text/javascript");

    let stylesheet = client
        .get(format!("{}/assets/style.css", review.origin))
        .send()?;
    assert_eq!(stylesheet.status().as_u16(), 200);
    assert_eq!(content_type(&stylesheet), "text/css");

    for path in ["/not_an_asset", "/assets/index.js.map"] {
        let answer = client.get(format!("{}{path}", review.origin)).send()?;
        assert_eq!(answer.status().as_u16(), 404, "{path} answered");
    }

    review.interrupt()?;
    assert!(review.wait()?.success());
    Ok(())
}
