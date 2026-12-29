use super::*;
use ed25519_dalek::{Signer, SigningKey};
use std::io::Cursor;

// RFC 8032 §7.1 test 2 signs the one-byte message "r".
const PUBLIC_KEY: &str = "PUAXw+hDiVqStwqnTRt+vJyYLM8uxJaMwM1V8Sr0Zgw=";
const SIGNATURE: &str =
    "kqAJqfDUyrhyDoILX2QlQKKye1QWUD+Ps3YiI+vbadoIWsHkPhWZbkWPNhPQ8R2MOHsurrQwKu6wDSkWErsMAA==";
const WRONG_DIGEST: &str = "d380130e372cd3c980076117a5f81044950bb72e73bfcc42144a02a45d6951d8";

fn enclosure(signature: &str, length: u64) -> Enclosure {
    let url = "https://example.com/release.zip";
    let xml = format!(
        r#"<rss xmlns:s="http://www.andymatuschak.org/xml-namespaces/sparkle">
            <channel><item>
                <s:version>42</s:version>
                <s:shortVersionString>1.0</s:shortVersionString>
                <enclosure url="{url}" length="{length}" s:edSignature="{signature}"/>
            </item></channel>
        </rss>"#
    );
    Enclosure::parse(xml.as_bytes(), "1.0", url).unwrap()
}

#[test]
fn original_artifact_api_checks_each_supplied_constraint() {
    let release = enclosure(SIGNATURE, 1);
    let digest = Sha256::digest(b"r").into();
    let checksum = format_sha256(&digest);
    assert_eq!(
        release
            .verify_artifact(&b"r"[..], Some(&checksum), Some(PUBLIC_KEY))
            .unwrap(),
        digest
    );
    assert!(matches!(
        release.verify_artifact(&b"r"[..], Some(WRONG_DIGEST), Some(PUBLIC_KEY)),
        Err(ArtifactError::Checksum)
    ));
    assert!(matches!(
        release.verify_artifact(&b"s"[..], None, Some(PUBLIC_KEY)),
        Err(ArtifactError::SignatureMismatch)
    ));
    assert!(matches!(
        release.verify_artifact(&b""[..], None, None),
        Err(ArtifactError::Length)
    ));
}

#[test]
fn signed_artifact_checks_changed_bytes_and_invalid_metadata() {
    let release = enclosure(SIGNATURE, 1);
    let digest: [u8; 32] = Sha256::digest(b"r").into();
    let encoded = format_sha256(&digest);
    assert_eq!(
        release
            .verify_signed_artifact(&b"r"[..], PUBLIC_KEY, None)
            .unwrap(),
        digest
    );
    assert_eq!(
        release
            .verify_signed_artifact(&b"r"[..], &format!(" \n{PUBLIC_KEY}\t"), Some(&encoded))
            .unwrap(),
        digest
    );
    assert!(matches!(
        release.verify_signed_artifact(&b"r"[..], PUBLIC_KEY, Some(WRONG_DIGEST)),
        Err(ArtifactError::Checksum)
    ));
    for key in ["not base64", "cg=="] {
        assert!(matches!(
            release.verify_signed_artifact(&b"r"[..], key, Some(&encoded)),
            Err(ArtifactError::PublicKey)
        ));
    }
    for signature in ["not base64", "cg=="] {
        assert!(matches!(
            signature_verifier(PUBLIC_KEY, signature),
            Err(ArtifactError::SignatureEncoding)
        ));
    }
    assert!(matches!(
        release.verify_signed_artifact(&b"s"[..], PUBLIC_KEY, None),
        Err(ArtifactError::SignatureMismatch)
    ));
}

#[test]
fn checksum_verification_requires_exact_lowercase_hex_and_length() {
    let release = enclosure(SIGNATURE, 1);
    let digest: [u8; 32] = Sha256::digest(b"s").into();
    let encoded = format_sha256(&digest);
    // The checksum-only method accepts bytes with an independently trusted
    // checksum even when the Ed25519 signature would fail verification.
    assert_eq!(
        release.verify_checksum(&b"s"[..], &encoded).unwrap(),
        digest
    );
    for invalid in ["", "not hex", WRONG_DIGEST, &encoded.to_ascii_uppercase()] {
        assert!(matches!(
            release.verify_checksum(&b"s"[..], invalid),
            Err(ArtifactError::Checksum)
        ));
    }
    assert!(matches!(
        release.verify_checksum(&b""[..], &encoded),
        Err(ArtifactError::Length)
    ));
}

#[test]
fn oversized_artifact_consumes_at_most_declared_length_plus_one() {
    let bytes = vec![0x73; 3 * 64 * 1024];
    let digest = format_sha256(&Sha256::digest(&bytes).into());
    let release = enclosure(SIGNATURE, 64 * 1024);
    let mut artifact = Cursor::new(&bytes);
    assert!(matches!(
        release.verify_signed_artifact(&mut artifact, PUBLIC_KEY, Some(&digest)),
        Err(ArtifactError::Length)
    ));
    assert_eq!(artifact.position(), release.length() + 1);

    artifact.set_position(0);
    assert!(matches!(
        release.verify_checksum(&mut artifact, WRONG_DIGEST),
        Err(ArtifactError::Length)
    ));
    assert_eq!(artifact.position(), release.length() + 1);

    let release = enclosure(SIGNATURE, u64::MAX);
    assert!(matches!(
        release.verify_signed_artifact(&b"r"[..], PUBLIC_KEY, None),
        Err(ArtifactError::Length)
    ));
}

#[test]
fn read_retries_interruption_and_checks_eof() {
    struct InterruptedOnce {
        interrupted: bool,
        bytes: &'static [u8],
    }

    impl Read for InterruptedOnce {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if !self.interrupted {
                self.interrupted = true;
                return Err(io::ErrorKind::Interrupted.into());
            }
            self.bytes.read(buffer)
        }
    }

    struct FailureAfterData(&'static [u8]);

    impl Read for FailureAfterData {
        fn read(&mut self, buffer: &mut [u8]) -> io::Result<usize> {
            if self.0.is_empty() {
                return Err(io::Error::other("read failure"));
            }
            self.0.read(buffer)
        }
    }

    let release = enclosure(SIGNATURE, 1);
    assert!(
        release
            .verify_signed_artifact(
                InterruptedOnce {
                    interrupted: false,
                    bytes: b"r",
                },
                PUBLIC_KEY,
                None
            )
            .is_ok()
    );
    assert!(matches!(
        release.verify_signed_artifact(FailureAfterData(b"r"), PUBLIC_KEY, None),
        Err(ArtifactError::Read(_))
    ));
}

#[test]
fn streamed_artifact_keeps_strict_signature_checks_and_checksum_error_order() {
    let bytes = vec![0x73; 3 * 64 * 1024 + 1];
    let digest: [u8; 32] = Sha256::digest(&bytes).into();
    let encoded = format_sha256(&digest);
    let signing_key = SigningKey::from_bytes(&[7; 32]);
    let key = signing_key.verifying_key();
    let signature = signing_key.sign(&bytes);
    let weak_key = VerifyingKey::from_bytes(&[0; 32]).unwrap();
    for (candidate, signature, admitted) in [
        (key, signature, true),
        (weak_key, signature, false),
        (
            key,
            Signature::from_components([0; 32], *signature.s_bytes()),
            false,
        ),
        (
            key,
            Signature::from_components(*signature.r_bytes(), [0xff; 32]),
            false,
        ),
    ] {
        let release = enclosure(&STANDARD.encode(signature.to_bytes()), bytes.len() as u64);
        let encoded_key = STANDARD.encode(candidate.to_bytes());
        assert_eq!(strict_verifier(&candidate, &signature).is_some(), admitted);
        let result = release.verify_signed_artifact(bytes.as_slice(), &encoded_key, Some(&encoded));
        assert_eq!(
            result.is_ok(),
            candidate.verify_strict(&bytes, &signature).is_ok()
        );
        if admitted {
            assert_eq!(result.unwrap(), digest);
        } else {
            assert!(matches!(result, Err(ArtifactError::SignatureMismatch)));
        }
        assert!(matches!(
            release.verify_signed_artifact(bytes.as_slice(), &encoded_key, Some(WRONG_DIGEST)),
            Err(ArtifactError::Checksum)
        ));
    }
}
