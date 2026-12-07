#[path = "common/review.rs"]
mod harness;
#[path = "common/repository.rs"]
mod repository;

use reqwest::blocking::Client;
use std::error::Error;

type TestResult = Result<(), Box<dyn Error>>;

const API_PATHS: [&str; 4] = [
    "/api",
    "/api/diff-version",
    "/api/diff-version/0",
    "/api/diff-version/nope",
];

fn header_names(client: &Client, origin: &str, path: &str) -> Result<Vec<String>, Box<dyn Error>> {
    let response = client.get(format!("{origin}{path}")).send()?;
    Ok(response
        .headers()
        .keys()
        .map(|name| name.as_str().to_owned())
        .collect())
}

#[test]
fn the_api_serves_nothing_but_a_diff_version() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::new();

    let refused = client
        .post(format!("{}/api/diff-version/latest", review.origin))
        .header("content-type", "application/x-www-form-urlencoded")
        .body("number=1")
        .send()?;
    assert_eq!(refused.status().as_u16(), 405);

    for path in API_PATHS {
        let response = client.get(format!("{}{path}", review.origin)).send()?;
        assert_eq!(response.status().as_u16(), 404, "{path} answered");
    }

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}

#[test]
fn no_response_is_readable_from_a_page_that_is_not_the_reviews_own() -> TestResult {
    let temporary = tempfile::tempdir()?;
    repository::review_repository(temporary.path())?;
    let (mut review, _) = harness::start(&["--no-open"], temporary.path(), None)?;
    let client = Client::new();

    for path in ["/", "/api/diff-version/latest"] {
        let names = header_names(&client, &review.origin, path)?;
        assert!(
            !names
                .iter()
                .any(|name| name == "access-control-allow-origin"),
            "{path} answered with CORS headers: {names:?}"
        );
    }

    review.interrupt()?;
    assert_eq!(review.wait()?.code(), Some(130));
    Ok(())
}
