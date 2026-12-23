#![expect(clippy::expect_used, reason = "tests fail by panicking")]

use std::time::Duration;

use bytes::Bytes;
use tokio::io::{AsyncReadExt as _, AsyncWriteExt as _};
use tokio::net::TcpListener;
use tokio::task::JoinHandle;
use wordperch_net::service::ServiceError;
use wordperch_net::service::storage::{Asked, Place, Signs, Storage, Told, Verb, Waits, valid_name};

const SECRET: &str = "synthetic-secret-0001";
const NAME: &str = "wordperch-backups/a1/books/b2";

fn place(address: &str) -> Place<'_> {
    Place {
        address,
        bucket: "my-backups",
        region: "eu-west-1",
        key_id: "SYNTHETICID",
        secret: SECRET,
        ca: None,
        signs: Signs::S3,
    }
}

fn asked(verb: Verb) -> Asked<'static> {
    Asked {
        verb,
        name: NAME,
        query: &[],
        content_type: None,
        range: None,
        body: Bytes::new(),
    }
}

async fn answering(reply: String) -> (String, JoinHandle<String>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let served = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.expect("a connection");
        let mut read = Vec::new();
        let mut byte = [0_u8; 1];
        while !read.ends_with(b"\r\n\r\n") && stream.read(&mut byte).await.expect("a request") > 0 {
            read.extend(byte);
        }
        let head = String::from_utf8(read).expect("text");
        let sent = head
            .to_lowercase()
            .split("content-length: ")
            .nth(1)
            .and_then(|rest| rest.split("\r\n").next()?.parse().ok())
            .unwrap_or(0_usize);
        let mut body = vec![0; sent];
        stream.read_exact(&mut body).await.expect("the body");
        stream.write_all(reply.as_bytes()).await.expect("sent");
        head
    });
    (address, served)
}

async fn answered(reply: &str, ask: Asked<'_>) -> (Result<Told, ServiceError>, String) {
    let (address, served) = answering(reply.to_owned()).await;
    let storage = Storage::new(&place(&address), Waits::default()).expect("storage");
    let told = storage.send(ask).await;
    (told, served.await.expect("served"))
}

fn reply(status: &str, headers: &str, body: &str) -> String {
    format!(
        "HTTP/1.1 {status}\r\n{headers}Content-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    )
}

#[tokio::test]
async fn a_part_is_signed_and_stays_in_the_owners_bucket() {
    let query = [
        ("uploadId".to_owned(), "a/b+c".to_owned()),
        ("partNumber".to_owned(), "2".to_owned()),
    ];
    let ask = Asked {
        query: &query,
        body: Bytes::from_static(b"sealed"),
        ..asked(Verb::Put)
    };
    let (told, head) = answered(&reply("200 OK", "ETag: \"tag-2\"\r\n", ""), ask).await;
    assert_eq!(told.expect("stored").tag.as_deref(), Some("\"tag-2\""));
    assert!(
        head.starts_with(&format!(
            "PUT /my-backups/{NAME}?partNumber=2&uploadId=a%2Fb%2Bc HTTP/1.1\r\n"
        )),
        "{head}"
    );
    let lower = head.to_lowercase();
    assert!(lower.contains("authorization: aws4-hmac-sha256 credential=syntheticid/"));
    assert!(lower.contains("/eu-west-1/s3/aws4_request,signedheaders=host;x-amz-content-sha256;x-amz-date,"));
    assert!(!head.contains(SECRET));
}

#[tokio::test]
async fn a_refusal_gives_its_code_and_never_what_was_signed() {
    let body = "<Error><Code>SignatureDoesNotMatch</Code><AWSAccessKeyId>SYNTHETICID</AWSAccessKeyId>\
                <StringToSign>AWS4-HMAC-SHA256 20261223</StringToSign></Error>";
    let refusal = reply("403 Forbidden", "Retry-After: 7\r\n", body);
    let (told, _) = answered(&refusal, asked(Verb::Get)).await;
    assert_eq!(
        told.expect("an answer"),
        Told {
            status: 403,
            tag: None,
            code: Some("SignatureDoesNotMatch".to_owned()),
            retry_after: Some(7),
            body: Vec::new(),
        }
    );
    let strange = reply("500 Oops", "", "<Code>SYNTHETIC ID and more</Code>");
    let (told, _) = answered(&strange, asked(Verb::Get)).await;
    assert_eq!(told.expect("an answer").code, None);
}

#[tokio::test]
async fn a_range_is_asked_for_exactly() {
    let ask = Asked {
        range: Some((100, 50)),
        ..asked(Verb::Get)
    };
    let (told, head) = answered(&reply("206 Partial Content", "", "part"), ask).await;
    assert_eq!(told.expect("a part").body, b"part");
    let lower = head.to_lowercase();
    assert!(lower.contains("range: bytes=100-149\r\n"));
    assert!(lower.contains("signedheaders=host;range;x-amz-content-sha256;x-amz-date"));
}

#[tokio::test]
async fn a_name_or_a_signature_of_its_own_is_refused_before_anything_is_sent() {
    let storage = Storage::new(&place("http://127.0.0.1:9"), Waits::default()).expect("storage");
    for name in [
        "/etc",
        "a//b",
        "a/../b",
        "..",
        "a/./b",
        "a b",
        "a%2f",
        "a?x",
        "a#x",
        "a\\b",
        "wordperch-backups/",
    ] {
        assert!(!valid_name(name), "{name}");
        let told = storage
            .send(Asked {
                name,
                ..asked(Verb::Delete)
            })
            .await;
        assert!(matches!(told, Err(ServiceError::Refused(_))), "{name}: {told:?}");
    }
    for own in ["X-Amz-Signature", "x-amz-credential", "Signature", "AWSAccessKeyId"] {
        let query = [(own.to_owned(), "1".to_owned())];
        let told = storage
            .send(Asked {
                query: &query,
                ..asked(Verb::Get)
            })
            .await;
        assert!(matches!(told, Err(ServiceError::Refused(_))), "{own}: {told:?}");
    }
}

#[tokio::test]
async fn a_service_that_never_answers_is_given_up() {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("a port");
    let address = format!("http://{}", listener.local_addr().expect("an address"));
    let short = Waits {
        answer: Duration::from_millis(50),
        content: Duration::from_millis(50),
    };
    let storage = Storage::new(&place(&address), short).expect("storage");
    assert_eq!(storage.send(asked(Verb::Get)).await, Err(ServiceError::Timeout));
    let ask = Asked {
        body: Bytes::from_static(b"sealed"),
        ..asked(Verb::Put)
    };
    assert_eq!(storage.send(ask).await, Err(ServiceError::Timeout));
    let elsewhere = reply("307 Temporary Redirect", "Location: http://127.0.0.1:9/\r\n", "");
    let (told, _) = answered(&elsewhere, asked(Verb::Get)).await;
    assert!(matches!(told, Err(ServiceError::Failed(_))), "{told:?}");
}

#[test]
fn what_the_owner_enters_is_checked_in_plain_words() {
    let refused = |place: Place<'_>| match Storage::new(&place, Waits::default()) {
        Err(ServiceError::Refused(reason)) => reason,
        other => panic!("{other:?}"),
    };
    let good = place("https://s3.example.com");
    assert!(Storage::new(&good, Waits::default()).is_ok());
    assert!(refused(place("s3.example.com")).contains("with https://"));
    assert!(refused(place("http://8.8.8.8")).contains("Use https://"));
    assert!(refused(place("https://a:b@s3.example.com")).contains("without a name"));
    for bucket in ["", "a/b", "..", "a b", "a?b"] {
        let reason = refused(Place { bucket, ..good.clone() });
        assert!(reason.contains("bucket"), "{bucket}: {reason}");
    }
    for region in ["", "eu west", "eu/west"] {
        let reason = refused(Place { region, ..good.clone() });
        assert!(reason.contains("region"), "{region}: {reason}");
    }
    for (key_id, secret) in [("", SECRET), ("ID", ""), ("I/D", SECRET), ("ID", "a b")] {
        let reason = refused(Place {
            key_id,
            secret,
            ..good.clone()
        });
        assert!(reason.contains("key"), "{reason}");
    }
    assert!(!format!("{good:?}").contains(SECRET));
}
