//! What GitHub is asked over HTTP, with a server that gives prepared answers.

use super::*;
use crate::github::api::{Holds, Waiting};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

/// Gives the answers in turn and hands out what was asked.
async fn server(
    answers: Vec<(&'static str, String)>,
) -> (String, tokio::task::JoinHandle<Vec<String>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let address = format!("http://{}", listener.local_addr().unwrap());
    let asked = tokio::spawn(async move {
        let mut asked = Vec::new();
        for (status, body) in answers {
            let (mut stream, _) = listener.accept().await.unwrap();
            let mut request = String::new();
            loop {
                let mut part = [0; 4096];
                let n = stream.read(&mut part).await.unwrap();
                request.push_str(&String::from_utf8_lossy(&part[..n]));
                let Some((head, content)) = request.split_once("\r\n\r\n") else {
                    continue;
                };
                let length = head.lines().find_map(|l| {
                    l.to_lowercase()
                        .strip_prefix("content-length: ")?
                        .parse()
                        .ok()
                });
                if n == 0 || content.len() >= length.unwrap_or(0) {
                    break;
                }
            }
            asked.push(request);
            let answer = format!("HTTP/1.1 {status}\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}", body.len());
            stream.write_all(answer.as_bytes()).await.unwrap();
        }
        asked
    });
    (address, asked)
}

fn body(value: Value) -> String {
    value.to_string()
}

#[tokio::test]
async fn a_token_counts_only_when_github_knows_it() {
    let place = Place::new();
    let who = json!({"id": 7, "login": "ola", "name": "Ola", "email": "not kept"});
    let (address, asked) = server(vec![
        ("401 Unauthorized", "{}".into()),
        ("200 OK", body(who)),
    ])
    .await;
    let github = GitHub::with(&place.0, &address, &address, false).unwrap();
    assert_eq!(github.sign_in("ghp_wrong").await, Err(Problem::BadToken));
    assert_eq!(github.keys.token(), Err(Problem::SignedOut));
    assert_eq!(github.sign_in("ghp_right").await.unwrap().login, "ola");
    assert_eq!(
        github.keys.token().as_deref().map(String::as_str),
        Ok("ghp_right")
    );
    let asked = asked.await.unwrap();
    assert!(asked[1].starts_with("GET /user "));
    assert!(asked[1]
        .to_lowercase()
        .contains("authorization: bearer ghp_right"));

    // The token is in no file.
    let kept = std::fs::read_to_string(github.folder.join("account.json")).unwrap();
    assert!(kept.contains("ola") && !kept.contains("ghp_"));
    github.sign_out().unwrap();
    assert_eq!(github.me(), Err(Problem::SignedOut));
    assert_eq!(github.keys.token(), Err(Problem::SignedOut));
}

#[tokio::test]
async fn a_new_repository_is_private_when_asked_and_linked_to_the_project() {
    let place = Place::new();
    let made = json!({"full_name": "ola/pompa", "private": true});
    let taken = json!({"message": "Repository creation failed.", "errors": [{"message": "name already exists on this account"}]});
    let (address, asked) = server(vec![
        ("422 Unprocessable Entity", body(taken)),
        ("201 Created", body(made)),
    ])
    .await;
    let github = GitHub::with(&place.0, HOST, &address, false).unwrap();
    github.keys.keep("ghp_right");
    let project = first().to_string();
    assert_eq!(
        github.create(&project, "a/b", "", true).await,
        Err(Problem::BadName)
    );
    assert_eq!(
        github.create(&project, "pompa", "", true).await,
        Err(Problem::NameTaken)
    );
    assert_eq!(
        github.create(&project, "pompa", "Opis", true).await,
        Ok("ola/pompa".into())
    );
    let asked = asked.await.unwrap();
    assert!(asked[1].starts_with("POST /user/repos "));
    assert!(asked[1].contains(r#""private":true"#) && asked[1].contains(r#""auto_init":false"#));
    assert_eq!(
        github.page("p1", None).unwrap(),
        "https://github.com/ola/pompa"
    );
    assert_eq!(
        github.create(&project, "pompa", "", true).await,
        Err(Problem::AlreadyLinked)
    );
}

#[tokio::test]
async fn signing_in_through_the_browser_waits_for_the_user() {
    let answers = [
        json!({"device_code": "d", "user_code": "AB-CD", "expires_in": 900, "interval": 5}),
        json!({"error": "authorization_pending"}),
        json!({"error": "slow_down"}),
        json!({"access_token": "gho_x"}),
        json!({"error": "access_denied"}),
        json!({"error": "expired_token"}),
        json!({"error": "unauthorized_client"}),
    ];
    let (address, asked) = server(answers.map(|a| ("200 OK", body(a))).into()).await;
    let api = Api::new(&address, &address).unwrap();
    assert_eq!(api.device("client").await.unwrap().user_code, "AB-CD");
    assert!(matches!(
        api.device_token("client", "d").await,
        Ok(Waiting::Pending)
    ));
    assert!(matches!(
        api.device_token("client", "d").await,
        Ok(Waiting::Slower)
    ));
    assert!(matches!(api.device_token("client", "d").await, Ok(Waiting::Token(t)) if t == "gho_x"));
    assert!(matches!(
        api.device_token("client", "d").await,
        Err(Problem::Denied)
    ));
    assert!(matches!(
        api.device_token("client", "d").await,
        Err(Problem::Expired)
    ));
    assert!(
        matches!(api.device("client").await, Err(Problem::Other(e)) if e == "unauthorized_client")
    );
    let asked = asked.await.unwrap();
    assert!(
        asked[0].starts_with("POST /login/device/code ") && asked[0].contains(r#""scope":"repo""#)
    );
    assert!(asked[1].contains("urn:ietf:params:oauth:grant-type:device_code"));
}

#[tokio::test]
async fn the_list_goes_on_to_the_last_page_and_problems_have_names() {
    let some = |n: usize| {
        let one =
            |i| json!({"full_name": format!("ola/r{i}"), "private": false, "archived": i == 0});
        body(Value::Array((0..n).map(one).collect()))
    };
    let (address, _asked) = server(vec![
        ("200 OK", some(100)),
        ("200 OK", some(3)),
        ("403 Forbidden", "{}".into()),
        ("404 Not Found", "<html>".into()),
    ])
    .await;
    let api = Api::new(&address, &address).unwrap();
    assert_eq!(api.repositories("t").await.unwrap().len(), 101);
    assert!(matches!(
        api.repositories("t").await,
        Err(Problem::Forbidden)
    ));
    assert!(matches!(
        api.repositories("t").await,
        Err(Problem::NotFound)
    ));
    // The server is gone now.
    assert!(matches!(api.repositories("t").await, Err(Problem::Offline)));
}

#[tokio::test]
async fn the_list_knows_which_repositories_have_a_project() {
    let entries = |names: &[&str]| {
        let entries: Vec<Value> = names.iter().map(|n| json!({"name": n})).collect();
        json!({"isEmpty": false, "object": {"entries": entries}})
    };
    let told = json!({"data": {
        "r0": entries(&["README.md", "Linia.PLCPROJ"]),
        "r1": entries(&["src"]),
        "r2": {"isEmpty": true, "object": null},
        "r3": null,
    }, "errors": [{"type": "FORBIDDEN"}]});
    let (address, asked) = server(vec![("200 OK", body(told))]).await;
    let place = Place::new();
    let github = GitHub::with(&place.0, HOST, &address, false).unwrap();
    github.keys.keep("ghp_right");
    let names = ["ola/a", "ola/b", "ola/c", "firma/d"].map(String::from);
    let found = github.contents(&names).await.unwrap();
    let wanted = [
        ("ola/a", Holds::Project),
        ("ola/b", Holds::Other),
        ("ola/c", Holds::Empty),
    ];
    assert_eq!(found, wanted.map(|(n, h)| (n.to_string(), h)).into());
    // A name goes into the text of the question, so nothing else than a name is taken.
    let bad = [r#"ola/a") { id } x: repository(owner: "b"#.to_string()];
    assert_eq!(github.contents(&bad).await, Err(Problem::BadName));
    let asked = asked.await.unwrap();
    assert!(asked[0].starts_with("POST /graphql "));
    assert!(asked[0].contains(r#"owner: \"firma\", name: \"d\""#));
}
