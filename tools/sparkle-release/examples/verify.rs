use sparkle_release::{
    ArtifactError, BuildAdvanceError, Enclosure, format_sha256, verify_build_advance,
};

// RFC 8032 §7.1 test 2 signs the one-byte message "r".
const PUBLIC_KEY: &str = "PUAXw+hDiVqStwqnTRt+vJyYLM8uxJaMwM1V8Sr0Zgw=";
const SHA256: &str = "454349e422f05297191ead13e21d3db520e5abef52055e4964b82fb213f593a1";
const APPCAST: &[u8] = br#"
<rss xmlns:sparkle="http://www.andymatuschak.org/xml-namespaces/sparkle">
  <channel>
    <item>
      <sparkle:shortVersionString>1.2.3</sparkle:shortVersionString>
      <sparkle:version>42</sparkle:version>
      <enclosure url="https://example.invalid/Kiseki.dmg" length="1"
                 sparkle:edSignature="kqAJqfDUyrhyDoILX2QlQKKye1QWUD+Ps3YiI+vbadoIWsHkPhWZbkWPNhPQ8R2MOHsurrQwKu6wDSkWErsMAA==" />
    </item>
  </channel>
</rss>
"#;

fn main() {
    let enclosure = Enclosure::parse(APPCAST, "1.2.3", "https://example.invalid/Kiseki.dmg")
        .expect("read the fixture appcast");
    assert_eq!(enclosure.build(), "42");
    assert_eq!(enclosure.length(), 1);
    verify_build_advance("43", APPCAST).expect("accept a newer build");
    assert!(matches!(
        verify_build_advance("42", APPCAST),
        Err(BuildAdvanceError::NotNewer { published }) if published == "42"
    ));

    let digest = enclosure
        .verify_signed_artifact(&b"r"[..], PUBLIC_KEY, Some(SHA256))
        .expect("verify the signed fixture artifact");
    assert_eq!(format_sha256(&digest), SHA256);
    assert!(matches!(
        enclosure.verify_signed_artifact(&b"s"[..], PUBLIC_KEY, None),
        Err(ArtifactError::SignatureMismatch)
    ));
    assert_eq!(
        enclosure.verify_checksum(&b"r"[..], SHA256).unwrap(),
        digest
    );
}
