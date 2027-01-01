#![doc = include_str!("../README.md")]
#![forbid(unsafe_code)]
#![warn(missing_docs)]

use base64::{Engine, engine::general_purpose::STANDARD};
use ed25519_dalek::{Signature, StreamVerifier, VerifyingKey};
use roxmltree::{Document, Node};
use sha2::{Digest, Sha256};
use std::{
    borrow::Cow,
    fmt::{self, Write as _},
    io::{self, Read},
};

/// The largest appcast that is read, in bytes.
pub const MAXIMUM_APPCAST_BYTES: usize = 1024 * 1024;

const SPARKLE: &str = "http://www.andymatuschak.org/xml-namespaces/sparkle";
const INVALID_BUILD: &str = "Appcast must contain one numeric Sparkle build number";
const INVALID_VERSION: &str = "Appcast contains invalid or conflicting marketing version metadata";
const INVALID_URL: &str = "Appcast enclosure must match the expected artifact URL";
const INVALID_SIGNATURE: &str = "Appcast must include valid Sparkle signature metadata";

/// The release in an appcast, with the metadata that authenticates its artifact.
#[derive(Debug)]
pub struct Enclosure {
    build: String,
    length: u64,
    signature: String,
}

impl Enclosure {
    /// Read one release from an appcast and bind it to the expected version and URL.
    pub fn parse(bytes: &[u8], version: &str, artifact_url: &str) -> Result<Self, String> {
        if version.is_empty() {
            return Err("Expected a nonempty marketing version".into());
        }
        if artifact_url.is_empty() {
            return Err(INVALID_URL.into());
        }
        let xml = decode_appcast(bytes)?;
        let document = Document::parse(&xml).map_err(|_| "Malformed appcast XML")?;
        let channel = appcast_channel(&document)?;
        const INVALID_ITEM: &str = "Appcast must contain one release item";
        let item = unique_plain_child(channel, "item", INVALID_ITEM)?.ok_or(INVALID_ITEM)?;
        let enclosure = item_enclosure(item)?;
        let display = release_value(item, enclosure, "shortVersionString", INVALID_VERSION)?;
        let (build, _) = release_build(item, enclosure)?;
        if display.as_deref().unwrap_or(&build) != version {
            return Err(format!("Appcast marketing version must match {version}"));
        }
        let enclosure = enclosure
            .filter(|node| plain_attribute(*node, "url") == Some(artifact_url))
            .ok_or(INVALID_URL)?;
        let length = plain_attribute(enclosure, "length")
            .filter(|text| decimal(text) && !text.starts_with('0'))
            .and_then(|text| text.parse().ok())
            .ok_or("Appcast must declare a positive artifact length")?;
        let signature = sparkle_attribute(enclosure, "edSignature", INVALID_SIGNATURE)?
            .filter(|text| STANDARD.decode(text).is_ok_and(|bytes| bytes.len() == 64))
            .ok_or(INVALID_SIGNATURE)?
            .to_owned();
        Ok(Self {
            build,
            length,
            signature,
        })
    }

    /// The Sparkle build number.
    pub fn build(&self) -> &str {
        &self.build
    }

    /// The declared artifact length in bytes.
    pub fn length(&self) -> u64 {
        self.length
    }

    /// The base64-encoded Ed25519 signature.
    pub fn signature(&self) -> &str {
        &self.signature
    }
}

/// Why a build cannot follow the published releases.
#[derive(Debug, PartialEq, Eq)]
pub enum BuildAdvanceError {
    /// The candidate is not a build number.
    InvalidCurrentBuild,
    /// The published feed cannot be read or has an invalid build.
    InvalidPublishedFeed,
    /// The candidate does not exceed the highest published build.
    NotNewer {
        /// The highest published build.
        published: String,
    },
}

impl fmt::Display for BuildAdvanceError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidCurrentBuild => f.write_str("Invalid current Sparkle build number"),
            Self::InvalidPublishedFeed => f.write_str("Could not read published Sparkle builds"),
            Self::NotNewer { published } => write!(f, "Build must be newer than {published}"),
        }
    }
}

impl std::error::Error for BuildAdvanceError {}

/// Require a candidate build to exceed every release in a bounded published feed.
/// Build numbers have one to three nonnegative decimal components in the i64 range.
pub fn verify_build_advance(current: &str, feed: impl Read) -> Result<(), BuildAdvanceError> {
    use BuildAdvanceError::{InvalidCurrentBuild, InvalidPublishedFeed, NotNewer};

    let current = numeric_build(current).ok_or(InvalidCurrentBuild)?;
    let mut bytes = Vec::new();
    feed.take(MAXIMUM_APPCAST_BYTES as u64 + 1)
        .read_to_end(&mut bytes)
        .map_err(|_| InvalidPublishedFeed)?;
    let xml = decode_appcast(&bytes).map_err(|_| InvalidPublishedFeed)?;
    let document = Document::parse(&xml).map_err(|_| InvalidPublishedFeed)?;
    let channel = appcast_channel(&document).map_err(|_| InvalidPublishedFeed)?;
    let mut highest: Option<(String, [i64; 3])> = None;
    for item in channel.children().filter(|node| plain_tag(node, "item")) {
        let enclosure = item_enclosure(item).map_err(|_| InvalidPublishedFeed)?;
        let (build, number) = release_build(item, enclosure).map_err(|_| InvalidPublishedFeed)?;
        if highest
            .as_ref()
            .is_none_or(|(_, previous)| number > *previous)
        {
            highest = Some((build, number));
        }
    }
    let (published, highest) = highest.ok_or(InvalidPublishedFeed)?;
    if current > highest {
        Ok(())
    } else {
        Err(NotNewer { published })
    }
}

fn appcast_channel<'a, 'input>(
    document: &'a Document<'input>,
) -> Result<Node<'a, 'input>, &'static str> {
    const INVALID_CHANNEL: &str = "Appcast must contain one RSS channel";
    let rss = document.root_element();
    if !plain_tag(&rss, "rss") {
        return Err(INVALID_CHANNEL);
    }
    unique_plain_child(rss, "channel", INVALID_CHANNEL)?.ok_or(INVALID_CHANNEL)
}

fn item_enclosure<'a, 'input>(
    item: Node<'a, 'input>,
) -> Result<Option<Node<'a, 'input>>, &'static str> {
    if item.children().any(|node| {
        node.has_tag_name("enclosure")
            && !plain_tag(&node, "enclosure")
            && node.document().input_text()[node.range()]
                .strip_prefix("<enclosure")
                .is_some_and(|tail| tail.starts_with([' ', '\t', '\r', '\n', '/', '>']))
    }) {
        return Err(INVALID_URL);
    }
    unique_plain_child(item, "enclosure", INVALID_URL)
}

fn release_build(
    item: Node<'_, '_>,
    enclosure: Option<Node<'_, '_>>,
) -> Result<(String, [i64; 3]), &'static str> {
    let value = release_value(item, enclosure, "version", INVALID_BUILD)?.ok_or(INVALID_BUILD)?;
    let number = numeric_build(&value).ok_or(INVALID_BUILD)?;
    Ok((value, number))
}

fn release_value(
    item: Node<'_, '_>,
    enclosure: Option<Node<'_, '_>>,
    name: &str,
    error: &'static str,
) -> Result<Option<String>, &'static str> {
    // Sparkle can also recognize the literal "sparkle:" prefix. Reject that
    // spelling when a different namespace binds it, even if valid metadata exists.
    let mut element = None;
    for child in item.children().filter(|node| node.has_tag_name(name)) {
        if child.tag_name().namespace() == Some(SPARKLE) {
            if element.replace(child).is_some() {
                return Err(error);
            }
        } else if child.document().input_text()[child.range()].starts_with("<sparkle:") {
            return Err(error);
        }
    }
    let attribute = match enclosure {
        Some(node) => sparkle_attribute(node, name, error)?,
        None => None,
    };
    let value = if let Some(element) = element {
        // Comments, processing instructions and CDATA can split the version text.
        let mut text = String::new();
        for child in element.children() {
            if child.is_element() {
                return Err(error);
            }
            if child.is_text() {
                text.push_str(child.text().unwrap_or_default());
            }
        }
        if attribute.is_some_and(|value| value != text) {
            return Err(error);
        }
        text
    } else if let Some(attribute) = attribute {
        attribute.to_owned()
    } else {
        return Ok(None);
    };
    if value.is_empty() || value.trim() != value {
        return Err(error);
    }
    Ok(Some(value))
}

fn plain_tag(node: &Node<'_, '_>, name: &str) -> bool {
    node.has_tag_name(name) && node.tag_name().namespace().is_none_or(str::is_empty)
}

fn plain_attribute<'a>(node: Node<'a, '_>, name: &str) -> Option<&'a str> {
    node.attributes()
        .find(|attribute| attribute.namespace().is_none() && attribute.name() == name)
        .map(|attribute| attribute.value())
}

fn sparkle_attribute<'a>(
    node: Node<'a, '_>,
    name: &str,
    error: &'static str,
) -> Result<Option<&'a str>, &'static str> {
    let mut value = None;
    for attribute in node
        .attributes()
        .filter(|attribute| attribute.name() == name)
    {
        if attribute.namespace() == Some(SPARKLE) {
            value = Some(attribute.value());
        } else if node.document().input_text()[attribute.range_qname()].starts_with("sparkle:") {
            return Err(error);
        }
    }
    Ok(value)
}

fn unique_plain_child<'a, 'input>(
    node: Node<'a, 'input>,
    name: &str,
    error: &'static str,
) -> Result<Option<Node<'a, 'input>>, &'static str> {
    let mut children = node.children().filter(|node| plain_tag(node, name));
    let first = children.next();
    if children.next().is_some() {
        return Err(error);
    }
    Ok(first)
}

fn decimal(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|byte| byte.is_ascii_digit())
}

fn numeric_build(text: &str) -> Option<[i64; 3]> {
    let mut number = [0; 3];
    for (index, component) in text.split('.').enumerate() {
        if !decimal(component) {
            return None;
        }
        *number.get_mut(index)? = component.parse().ok()?;
    }
    Some(number)
}

fn decode_appcast(bytes: &[u8]) -> Result<Cow<'_, str>, &'static str> {
    if bytes.len() > MAXIMUM_APPCAST_BYTES {
        return Err("Appcast exceeds the size limit");
    }
    decode_xml(bytes).ok_or("Malformed appcast XML")
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Encoding {
    Utf8,
    Utf16Le,
    Utf16Be,
}

fn decode_xml(bytes: &[u8]) -> Option<Cow<'_, str>> {
    use Encoding::*;

    let (encoding, bytes) = match bytes {
        [0xff, 0xfe, data @ ..] => (Utf16Le, data),
        [0xfe, 0xff, data @ ..] => (Utf16Be, data),
        [b'<' | b' ' | b'\t' | b'\r' | b'\n', 0, ..] => (Utf16Le, bytes),
        [0, b'<' | b' ' | b'\t' | b'\r' | b'\n', ..] => (Utf16Be, bytes),
        _ => (Utf8, bytes),
    };
    let xml = if encoding == Utf8 {
        Cow::Borrowed(str::from_utf8(bytes).ok()?)
    } else {
        let (pairs, remainder) = bytes.as_chunks::<2>();
        if !remainder.is_empty() {
            return None;
        }
        let read = if encoding == Utf16Le {
            u16::from_le_bytes
        } else {
            u16::from_be_bytes
        };
        Cow::Owned(
            char::decode_utf16(pairs.iter().copied().map(read))
                .collect::<Result<String, _>>()
                .ok()?,
        )
    };
    let text = xml.strip_prefix('\u{feff}').unwrap_or(&xml);
    // roxmltree validates declaration syntax but trusts its caller to decode the bytes.
    if let Some((header, _)) = text
        .strip_prefix("<?xml")
        .filter(|header| header.starts_with([' ', '\t', '\r', '\n']))
        .and_then(|header| header.split_once("?>"))
        && let Some((_, attribute)) = header.split_once("encoding")
    {
        let quoted = attribute
            .trim_ascii_start()
            .strip_prefix('=')?
            .trim_ascii_start();
        let quote = quoted
            .chars()
            .next()
            .filter(|ch| matches!(ch, '\'' | '"'))?;
        let (name, _) = quoted[1..].split_once(quote)?;
        let matches_encoding = match encoding {
            Utf8 => {
                let utf8 = ["UTF-8", "UTF8", "UTF_8"];
                let ascii = ["US-ASCII", "ASCII", "US_ASCII"];
                utf8.iter().any(|alias| name.eq_ignore_ascii_case(alias))
                    || (text.is_ascii()
                        && ascii.iter().any(|alias| name.eq_ignore_ascii_case(alias)))
            }
            Utf16Le => name.eq_ignore_ascii_case("UTF-16") || name.eq_ignore_ascii_case("UTF-16LE"),
            Utf16Be => name.eq_ignore_ascii_case("UTF-16") || name.eq_ignore_ascii_case("UTF-16BE"),
        };
        if !matches_encoding {
            return None;
        }
    }
    Some(xml)
}

impl Enclosure {
    /// Check the length and each supplied integrity or authenticity constraint.
    ///
    /// Prefer [Self::verify_signed_artifact] or [Self::verify_checksum] for new callers.
    /// With neither argument supplied, this only checks the length and computes
    /// the digest. That result alone cannot authenticate a release.
    pub fn verify_artifact(
        &self,
        artifact: impl Read,
        expected_sha256: Option<&str>,
        trusted_public_key: Option<&str>,
    ) -> Result<[u8; 32], ArtifactError> {
        match trusted_public_key {
            Some(key) => self.verify_signed_artifact(artifact, key, expected_sha256),
            None => check_artifact(artifact, expected_sha256, self.length(), |_| {}),
        }
    }

    /// Verify the artifact's length, Ed25519 signature, and optional SHA-256.
    ///
    /// Supply a trusted base64-encoded public key and, if present, a lowercase
    /// hexadecimal SHA-256. Returns the computed SHA-256. Reads at most the
    /// declared artifact length plus one byte to detect an oversized artifact.
    pub fn verify_signed_artifact(
        &self,
        artifact: impl Read,
        trusted_public_key: &str,
        expected_sha256: Option<&str>,
    ) -> Result<[u8; 32], ArtifactError> {
        let mut verifier = signature_verifier(trusted_public_key, self.signature())?;
        let digest = check_artifact(artifact, expected_sha256, self.length(), |chunk| {
            if let Some(verifier) = &mut verifier {
                verifier.update(chunk);
            }
        })?;
        verifier
            .ok_or(ArtifactError::SignatureMismatch)?
            .finalize_and_verify()
            .map_err(|_| ArtifactError::SignatureMismatch)?;
        Ok(digest)
    }

    /// Verify the artifact's length and expected lowercase hexadecimal SHA-256.
    ///
    /// Returns the computed SHA-256. This method performs no signature
    /// verification. Reads at most the declared artifact length plus one byte.
    pub fn verify_checksum(
        &self,
        artifact: impl Read,
        expected_sha256: &str,
    ) -> Result<[u8; 32], ArtifactError> {
        self.verify_artifact(artifact, Some(expected_sha256), None)
    }
}

/// An error while verifying a release artifact.
#[derive(Debug)]
pub enum ArtifactError {
    /// The artifact could not be read.
    Read(io::Error),
    /// The SHA-256 differs from the expected digest.
    Checksum,
    /// The artifact length differs from the declaration.
    Length,
    /// The supplied public key is invalid.
    PublicKey,
    /// The signature encoding is invalid.
    SignatureEncoding,
    /// The signature failed cryptographic verification.
    SignatureMismatch,
}

impl fmt::Display for ArtifactError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Read(error) => write!(f, "Could not read the artifact: {error}"),
            Self::Checksum => f.write_str("Artifact checksum differs from the expected SHA-256"),
            Self::Length => f.write_str("Artifact length differs from the appcast enclosure"),
            Self::PublicKey => f.write_str("Expected a valid Ed25519 public key"),
            Self::SignatureEncoding => f.write_str("Expected a valid Ed25519 signature"),
            Self::SignatureMismatch => {
                f.write_str("The Sparkle signature does not match the artifact and public key")
            }
        }
    }
}

impl std::error::Error for ArtifactError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Read(error) => Some(error),
            _ => None,
        }
    }
}

fn check_artifact(
    mut artifact: impl Read,
    expected_sha256: Option<&str>,
    length: u64,
    mut signed_chunk: impl FnMut(&[u8]),
) -> Result<[u8; 32], ArtifactError> {
    let mut sha = Sha256::new();
    let mut buffer = [0; 64 * 1024];
    let mut remaining = length;
    loop {
        // Read one extra byte to distinguish exact length from an oversized artifact.
        let limit = remaining.saturating_add(1).min(buffer.len() as u64) as usize;
        let count = match artifact.read(&mut buffer[..limit]) {
            Err(error) if error.kind() == io::ErrorKind::Interrupted => continue,
            result => result.map_err(ArtifactError::Read)?,
        };
        if count == 0 {
            break;
        }
        remaining = remaining
            .checked_sub(count as u64)
            .ok_or(ArtifactError::Length)?;
        let chunk = &buffer[..count];
        sha.update(chunk);
        signed_chunk(chunk);
    }
    if remaining != 0 {
        return Err(ArtifactError::Length);
    }
    let digest = sha.finalize().into();
    if expected_sha256.is_some_and(|expected| expected != format_sha256(&digest)) {
        return Err(ArtifactError::Checksum);
    }
    Ok(digest)
}

fn signature_verifier(key: &str, signature: &str) -> Result<Option<StreamVerifier>, ArtifactError> {
    let key = STANDARD
        .decode(key.trim())
        .ok()
        .and_then(|bytes| VerifyingKey::try_from(bytes.as_slice()).ok())
        .ok_or(ArtifactError::PublicKey)?;
    let signature = STANDARD
        .decode(signature)
        .ok()
        .and_then(|bytes| Signature::from_slice(&bytes).ok())
        .ok_or(ArtifactError::SignatureEncoding)?;
    Ok(strict_verifier(&key, &signature))
}

fn strict_verifier(key: &VerifyingKey, signature: &Signature) -> Option<StreamVerifier> {
    // Match verify_strict's additional checks on the public key and signature point.
    if key.is_weak()
        || VerifyingKey::from_bytes(signature.r_bytes())
            .ok()?
            .is_weak()
    {
        return None;
    }
    key.verify_stream(signature).ok()
}

/// Encode a digest as 64 lowercase hexadecimal digits.
pub fn format_sha256(digest: &[u8; 32]) -> String {
    let mut text = String::with_capacity(64);
    for byte in digest {
        write!(text, "{byte:02x}").expect("writing to a String succeeds");
    }
    text
}

/// Decode exactly 64 lowercase ASCII hexadecimal digits.
pub fn parse_sha256(text: &str) -> Option<[u8; 32]> {
    fn nibble(byte: u8) -> Option<u8> {
        match byte {
            b'0'..=b'9' => Some(byte - b'0'),
            b'a'..=b'f' => Some(byte - b'a' + 10),
            _ => None,
        }
    }

    let text: &[u8; 64] = text.as_bytes().try_into().ok()?;
    let mut digest = [0; 32];
    for (byte, &[high, low]) in digest.iter_mut().zip(text.as_chunks::<2>().0) {
        *byte = (nibble(high)? << 4) | nibble(low)?;
    }
    Some(digest)
}

/// Parse a manifest line without its line ending, preserving the filename.
pub fn parse_sha256sum_line(line: &str) -> Option<([u8; 32], &str)> {
    let (digest, filename) = line.split_once("  ")?;
    if filename.is_empty() {
        return None;
    }
    Some((parse_sha256(digest)?, filename))
}

#[cfg(test)]
mod tests;
