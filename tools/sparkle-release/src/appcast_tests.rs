use super::*;
use BuildAdvanceError::{InvalidCurrentBuild, InvalidPublishedFeed, NotNewer};
use std::io;

const URL: &str = "https://example.invalid/app.dmg";
const SIGNATURE: &str =
    "kqAJqfDUyrhyDoILX2QlQKKye1QWUD+Ps3YiI+vbadoIWsHkPhWZbkWPNhPQ8R2MOHsurrQwKu6wDSkWErsMAA==";

fn feed(items: &str) -> String {
    format!(r#"<rss xmlns:s="{SPARKLE}"><channel>{items}</channel></rss>"#)
}

fn version(value: &str) -> String {
    feed(&format!("<item><s:version>{value}</s:version></item>"))
}

fn release(build: &str, version: &str, url: &str) -> String {
    format!(
        r#"<item><s:version>{build}</s:version><s:shortVersionString>{version}</s:shortVersionString><enclosure url="{url}" length="1" s:edSignature="{SIGNATURE}"/></item>"#
    )
}

fn check_build(current: &str, bytes: &[u8]) -> Result<(), BuildAdvanceError> {
    verify_build_advance(current, bytes)
}

#[test]
fn build_advance_considers_all_direct_items_in_one_rss_channel() {
    let xml = feed(
        r#"<item><s:version>2</s:version></item>
            <container><item><s:version>999</s:version></item></container>
            <x:item xmlns:x="urn:other"><s:version>999</s:version></x:item>
            <item><enclosure s:version="99"/></item>
            <item><s:version>100.3</s:version><link>https://example.invalid</link></item>"#,
    );
    assert_eq!(
        check_build("100.2", xml.as_bytes()),
        Err(NotNewer {
            published: "100.3".into()
        })
    );
    assert!(check_build("100.4", xml.as_bytes()).is_ok());

    for invalid in [
        xml.replace("<rss ", "<other ")
            .replace("</rss>", "</other>"),
        xml.replace("<rss ", r#"<rss xmlns="urn:other" "#),
        xml.replace("</channel>", "</channel><channel/>"),
        xml.replace("<channel>", r#"<channel xmlns="urn:other">"#),
        feed(""),
    ] {
        assert_eq!(
            check_build("101", invalid.as_bytes()),
            Err(InvalidPublishedFeed)
        );
    }
}

#[test]
fn critical_version_metadata_is_unambiguous() {
    let xml = feed(
        r#"<item><x:version xmlns:x="urn:other">800</x:version>
            <s:version>1<!-- annotated -->2<?annotation note?>3<![CDATA[4]]></s:version>
            <enclosure s:version="1234"/></item>"#,
    );
    assert_eq!(
        check_build("1234", xml.as_bytes()),
        Err(NotNewer {
            published: "1234".into()
        })
    );
    for items in [
        r#"<item><s:version>1</s:version><enclosure s:version="99"/></item>"#,
        r#"<item><s:version>1</s:version><s:version>99</s:version></item>"#,
        r#"<item><s:version>1</s:version><s:version>1</s:version></item>"#,
        r#"<item><s:version/><enclosure s:version="3"/></item>"#,
        r#"<item><enclosure s:version="1"/><enclosure s:version="3"/></item>"#,
        r#"<item><s:version>1<child/>3</s:version></item>"#,
        r#"<item><s:version>1</s:version><enclosure s:version="01"/></item>"#,
    ] {
        let xml = feed(items);
        assert_eq!(
            check_build("100", xml.as_bytes()),
            Err(InvalidPublishedFeed),
            "{xml}"
        );
    }
}

#[test]
fn rejects_invalid_builds_even_after_a_valid_item() {
    for input in [
        "",
        "<html>unavailable</html>",
        "<rss><channel><item></channel>",
        &feed("<item><s:version>99</s:version></item><item/>"),
        &feed("<item><s:version>99</s:version></item><item><s:version>invalid</s:version></item>"),
        &version(" 9"),
        &version("9\n"),
        &version("９"),
        &version("+9"),
        &version("1..2"),
        &version("1.2.3.4"),
        &version("1."),
        &version("1.9223372036854775808"),
    ] {
        assert_eq!(
            check_build("100", input.as_bytes()),
            Err(InvalidPublishedFeed),
            "{input}"
        );
    }
    for invalid in [
        "",
        "+9",
        "-9",
        "1..2",
        "1.2.3.4",
        "1.",
        "9223372036854775808",
    ] {
        assert_eq!(
            check_build(invalid, version("1").as_bytes()),
            Err(InvalidCurrentBuild)
        );
    }
}

#[test]
fn compares_numeric_components_with_implicit_trailing_zeros() {
    for (current, published) in [
        ("1.0", "1.0.0"),
        ("01", "1"),
        ("2.9", "2.10"),
        ("0002", "2.0.1"),
        ("0", "00"),
        ("9223372036854775807", "9223372036854775807"),
    ] {
        assert_eq!(
            check_build(current, version(published).as_bytes()),
            Err(NotNewer {
                published: published.into()
            })
        );
    }
    for (current, published) in [
        ("2.10", "2.9"),
        ("1.0.1", "1"),
        ("10", "0009"),
        ("1", "00"),
        ("9223372036854775807", "9223372036854775806"),
        ("10", "&#x30;0&#57;"),
    ] {
        assert!(check_build(current, version(published).as_bytes()).is_ok());
    }
}

#[test]
fn requires_a_single_item_matching_the_expected_version_and_url() {
    let newest = release("42.1", "1.2.3", URL);
    let older = release("41", "1.2.2", "https://example.invalid/old.dmg");
    let xml = feed(&format!(
        "{older}<item><s:version>43</s:version><link>https://example.invalid</link></item>{newest}"
    ));
    let enclosure = Enclosure::parse(feed(&newest).as_bytes(), "1.2.3", URL).unwrap();
    assert_eq!(enclosure.build(), "42.1");
    assert_eq!(enclosure.length(), 1);
    assert_eq!(enclosure.signature(), SIGNATURE);
    assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_err());
    let single = feed(&newest);
    assert!(Enclosure::parse(single.as_bytes(), "1.2.4", URL).is_err());
    assert!(
        Enclosure::parse(
            single.as_bytes(),
            "1.2.3",
            "https://example.invalid/old.dmg"
        )
        .is_err()
    );
    assert!(Enclosure::parse(feed(&format!("{newest}{newest}")).as_bytes(), "1.2.3", URL).is_err());
}

#[test]
fn accepts_enclosure_attributes_and_defaults_the_display_version_to_build() {
    let xml = feed(&format!(
        r#"<item><enclosure s:version="42.1" url="{URL}" length="1" s:edSignature="{SIGNATURE}"/></item>"#
    ));
    let enclosure = Enclosure::parse(xml.as_bytes(), "42.1", URL).unwrap();
    assert_eq!(enclosure.build(), "42.1");
    assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_err());

    let xml = xml.replace("s:version=", r#"s:shortVersionString="1.2.3" s:version="#);
    assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_ok());

    let xml = feed(&release("42.1", "1.2.3", URL)).replace(
        "<enclosure ",
        r#"<enclosure s:version="42.1" s:shortVersionString="1.2.3" "#,
    );
    assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_ok());
    for changed in [
        xml.replace(r#"s:version="42.1""#, r#"s:version="99""#),
        xml.replace(
            r#"s:shortVersionString="1.2.3""#,
            r#"s:shortVersionString="9.9.9""#,
        ),
    ] {
        assert!(Enclosure::parse(changed.as_bytes(), "1.2.3", URL).is_err());
    }
}

#[test]
fn rejects_invalid_release_metadata() {
    let xml = feed(&release("42", "1.2.3", URL));
    for changed in [
        xml.replace(">42<", "> 42<"),
        xml.replace("<s:version>", "<s:version>8</s:version><s:version>"),
        xml.replace(
            "<s:shortVersionString>",
            "<s:shortVersionString>1.2.3</s:shortVersionString><s:shortVersionString>",
        ),
        xml.replace(">1.2.3<", "><child/>1.2.3<"),
        xml.replace("<enclosure ", "<enclosure/><enclosure "),
        xml.replace("<enclosure ", r#"<enclosure xmlns="urn:other" "#),
        xml.replace(r#"length="1""#, r#"length="0""#),
        xml.replace(r#"length="1""#, r#"length="18446744073709551616""#),
        xml.replace(SIGNATURE, "invalid"),
        xml.replace(SIGNATURE, "cg=="),
        xml.replace(SIGNATURE, &format!(" {SIGNATURE}")),
        xml.replace("s:edSignature", "edSignature"),
    ] {
        assert!(
            Enclosure::parse(changed.as_bytes(), "1.2.3", URL).is_err(),
            "{changed}"
        );
    }
    let zero = feed(&release("0.0.0", "1.2.3", URL));
    assert_eq!(
        Enclosure::parse(zero.as_bytes(), "1.2.3", URL)
            .unwrap()
            .build(),
        "0.0.0"
    );
}

#[test]
fn rejects_misbound_sparkle_prefix_in_critical_fields() {
    let xml = feed(&release("42", "1.2.3", URL));
    let wrong_element_build = xml.replace(
        "<s:version>",
        r#"<sparkle:version xmlns:sparkle="urn:other">99</sparkle:version><s:version>"#,
    );
    let wrong_attribute_build = xml.replace(
        "<enclosure ",
        r#"<enclosure xmlns:sparkle="urn:other" sparkle:version="99" "#,
    );
    let wrong_enclosure = xml.replace(
        "<enclosure ",
        r#"<enclosure xmlns="urn:other" s:version="99"/><enclosure "#,
    );
    for changed in [
        &wrong_element_build,
        &wrong_attribute_build,
        &wrong_enclosure,
    ] {
        assert_eq!(
            check_build("43", changed.as_bytes()),
            Err(InvalidPublishedFeed)
        );
        assert!(Enclosure::parse(changed.as_bytes(), "1.2.3", URL).is_err());
    }
    for changed in [
        xml.replace(
            "<s:shortVersionString>",
            r#"<sparkle:shortVersionString xmlns:sparkle="urn:other">9.9.9</sparkle:shortVersionString><s:shortVersionString>"#,
        ),
        xml.replace(
            "<enclosure ",
            r#"<enclosure xmlns:sparkle="urn:other" sparkle:shortVersionString="9.9.9" "#,
        ),
        xml.replace(
            "<enclosure ",
            r#"<enclosure xmlns:sparkle="urn:other" sparkle:edSignature="cg==" "#,
        ),
        xml.replace(" url=", " s:url="),
        xml.replace(" length=", " s:length="),
    ] {
        assert!(Enclosure::parse(changed.as_bytes(), "1.2.3", URL).is_err(), "{changed}");
    }
    let alias = xml
        .replace("xmlns:s=", "xmlns:sparkle=")
        .replace("<s:", "<sparkle:")
        .replace("</s:", "</sparkle:")
        .replace(" s:", " sparkle:");
    assert!(Enclosure::parse(alias.as_bytes(), "1.2.3", URL).is_ok());
}

#[test]
fn supports_standard_xml_encodings_without_processing_dtds() {
    let input = feed(&release("3", "1.2.3", URL));
    for (encoding, marker, encode) in [
        (
            "UTF-16",
            [0xff, 0xfe],
            u16::to_le_bytes as fn(u16) -> [u8; 2],
        ),
        (
            "UTF-16BE",
            [0xfe, 0xff],
            u16::to_be_bytes as fn(u16) -> [u8; 2],
        ),
    ] {
        let xml = format!(r#"<?xml version="1.0" encoding="{encoding}"?>{input}"#);
        let bytes: Vec<_> = marker
            .into_iter()
            .chain(xml.encode_utf16().flat_map(encode))
            .collect();
        assert!(check_build("4", &bytes).is_ok());
        assert!(Enclosure::parse(&bytes, "1.2.3", URL).is_ok());
        assert_eq!(
            check_build("4", &bytes[..bytes.len() - 1]),
            Err(InvalidPublishedFeed)
        );
    }
    let bom = format!("\u{feff}{input}");
    assert!(check_build("4", bom.as_bytes()).is_ok());
    assert!(Enclosure::parse(bom.as_bytes(), "1.2.3", URL).is_ok());
    for alias in ["US-ASCII", "ASCII", "US_ASCII", "UTF_8"] {
        let xml = format!(r#"<?xml version="1.0" encoding="{alias}"?>{input}"#);
        assert!(check_build("4", xml.as_bytes()).is_ok());
        assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_ok());
    }
    for xml in [
        format!(r#"<?xml version="1.0" encoding="unknown"?>{input}"#),
        format!(r#"<?xml version="1.0" encoding="ISO-8859-1"?>{input}"#),
        format!(
            r#"<!DOCTYPE rss [<!ENTITY version "3">]>{}"#,
            version("&version;")
        ),
        format!(r#"<!DOCTYPE rss SYSTEM "https://example.invalid/appcast.dtd">{input}"#),
    ] {
        assert_eq!(
            check_build("4", xml.as_bytes()),
            Err(InvalidPublishedFeed),
            "{xml}"
        );
        assert!(Enclosure::parse(xml.as_bytes(), "1.2.3", URL).is_err());
    }
    let notes = input.replace(
        "</item>",
        "<description><![CDATA[<!DOCTYPE html><p>Notes</p>]]></description></item>",
    );
    assert!(Enclosure::parse(notes.as_bytes(), "1.2.3", URL).is_ok());
}

#[test]
fn bounds_published_feed_bytes_and_rejects_read_errors() {
    let input = feed(&release("3", "1.2.3", URL));
    let padding = MAXIMUM_APPCAST_BYTES - input.len();
    let bounded = || {
        input
            .as_bytes()
            .chain(io::repeat(b' ').take(padding as u64))
    };
    assert_eq!(verify_build_advance("4", bounded()), Ok(()));
    assert_eq!(
        verify_build_advance("4", bounded().chain(&b" "[..])),
        Err(InvalidPublishedFeed)
    );
    let mut bytes = Vec::new();
    bounded().read_to_end(&mut bytes).unwrap();
    assert!(Enclosure::parse(&bytes, "1.2.3", URL).is_ok());
    bytes.push(b' ');
    assert!(Enclosure::parse(&bytes, "1.2.3", URL).is_err());

    struct Unreadable;
    impl Read for Unreadable {
        fn read(&mut self, _: &mut [u8]) -> io::Result<usize> {
            Err(io::Error::other("read failure"))
        }
    }
    assert_eq!(
        verify_build_advance("4", Unreadable),
        Err(InvalidPublishedFeed)
    );
    assert_eq!(
        verify_build_advance("+4", Unreadable),
        Err(InvalidCurrentBuild)
    );
}
