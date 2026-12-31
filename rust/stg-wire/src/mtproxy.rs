#![forbid(unsafe_code)]

//! Sans-I/O MTProxy secret and share-link parsing.
//!
//! This module parses the byte-level secret forms and the two share-link forms
//! used by the pinned gotd example. It does not resolve DNS, open sockets, or
//! implement a FakeTLS handshake. Secret key bytes are zeroized on drop and are
//! never included in errors or `Debug` output.

use alloc::{string::String, vec::Vec};
use core::fmt;

use base64::Engine as _;
use base64::engine::general_purpose::{URL_SAFE, URL_SAFE_NO_PAD};
use zeroize::Zeroizing;

pub const MT_PROXY_SECRET_KEY_BYTES: usize = 16;
pub const MAX_CLOAK_HOST_BYTES: usize = 255;
pub const MAX_SECRET_BYTES: usize = 1 + MT_PROXY_SECRET_KEY_BYTES + MAX_CLOAK_HOST_BYTES;
pub const MAX_ENCODED_SECRET_BYTES: usize = 1024;
pub const MAX_MTPROXY_LINK_BYTES: usize = 2048;
pub const MAX_SERVER_BYTES: usize = 255;

const ABRIDGED_TAG: u8 = 0xef;
const INTERMEDIATE_TAG: u8 = 0xee;
const PADDED_INTERMEDIATE_TAG: u8 = 0xdd;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SecretType {
    Simple,
    Secured,
    FakeTls,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MtProxyTransport {
    Abridged,
    Intermediate,
    PaddedIntermediate,
}

impl MtProxyTransport {
    pub const fn client_start(self) -> [u8; 4] {
        match self {
            Self::Abridged => [ABRIDGED_TAG; 4],
            Self::Intermediate => [INTERMEDIATE_TAG; 4],
            Self::PaddedIntermediate => [PADDED_INTERMEDIATE_TAG; 4],
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum MtProxyError {
    InputTooLarge,
    SecretTooLarge,
    InvalidSecretLength,
    UnknownSecretTag,
    InvalidCloakHost,
    InvalidSecretEncoding,
    InvalidQueryEncoding,
    UnsupportedLink,
    MalformedQuery,
    DuplicateQueryParameter,
    UnknownQueryParameter,
    MissingServer,
    MissingPort,
    MissingSecret,
    InvalidServer,
    InvalidPort,
    AllocationFailed,
    FakeTlsUnsupported,
}

impl fmt::Display for MtProxyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let text = match self {
            Self::InputTooLarge => "MTProxy link exceeds the local input bound",
            Self::SecretTooLarge => "MTProxy secret exceeds the local input bound",
            Self::InvalidSecretLength => "MTProxy secret has an invalid length",
            Self::UnknownSecretTag => "MTProxy secret has an unknown transport tag",
            Self::InvalidCloakHost => "MTProxy FakeTLS cloak host is invalid",
            Self::InvalidSecretEncoding => "MTProxy secret is not valid hex or Base64URL",
            Self::InvalidQueryEncoding => "MTProxy link has invalid percent encoding",
            Self::UnsupportedLink => "MTProxy link form is not supported",
            Self::MalformedQuery => "MTProxy link query is malformed",
            Self::DuplicateQueryParameter => "MTProxy link contains a duplicate parameter",
            Self::UnknownQueryParameter => "MTProxy link contains an unknown parameter",
            Self::MissingServer => "MTProxy link is missing server",
            Self::MissingPort => "MTProxy link is missing port",
            Self::MissingSecret => "MTProxy link is missing secret",
            Self::InvalidServer => "MTProxy server is invalid",
            Self::InvalidPort => "MTProxy port must be a decimal number in 1..=65535",
            Self::AllocationFailed => "MTProxy parser allocation failed",
            Self::FakeTlsUnsupported => {
                "FakeTLS requires the separate verified FakeTLS handshake layer"
            }
        };
        f.write_str(text)
    }
}

/// An owned, zeroizing MTProxy secret. The 16-byte key is available only through
/// an explicit slice accessor; the type deliberately has no derived `Debug`.
pub struct MtProxySecret {
    kind: SecretType,
    key: Zeroizing<[u8; MT_PROXY_SECRET_KEY_BYTES]>,
    tag: Option<u8>,
    cloak_host: Option<String>,
    transport: MtProxyTransport,
}

impl MtProxySecret {
    pub fn kind(&self) -> SecretType {
        self.kind
    }

    pub fn key(&self) -> &[u8] {
        &self.key[..]
    }

    pub fn tag(&self) -> Option<u8> {
        self.tag
    }

    pub fn cloak_host(&self) -> Option<&str> {
        self.cloak_host.as_deref()
    }

    /// Returns the codec selected by gotd's MTProxy constructor. Simple secrets
    /// and FakeTLS use its Padded Intermediate default; Secured uses its tag.
    pub fn transport(&self) -> MtProxyTransport {
        self.transport
    }

    pub fn protocol_tag(&self) -> [u8; 4] {
        self.transport.client_start()
    }

    /// Returns the parsed key for the existing Obfuscated2 API. FakeTLS is not
    /// silently treated as ordinary Obfuscated2; its nested handshake is separate.
    pub fn obfuscated2_key(&self) -> Result<&[u8], MtProxyError> {
        match self.kind {
            SecretType::Simple | SecretType::Secured => Ok(self.key()),
            SecretType::FakeTls => Err(MtProxyError::FakeTlsUnsupported),
        }
    }
}

impl fmt::Debug for MtProxySecret {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MtProxySecret")
            .field("kind", &self.kind)
            .field("tag", &self.tag)
            .field("key", &"REDACTED")
            .field("cloak_host", &"REDACTED")
            .finish()
    }
}

pub struct MtProxyLink {
    server: String,
    port: u16,
    secret: MtProxySecret,
}

impl MtProxyLink {
    pub fn server(&self) -> &str {
        &self.server
    }

    pub fn port(&self) -> u16 {
        self.port
    }

    pub fn secret(&self) -> &MtProxySecret {
        &self.secret
    }

    pub fn into_parts(self) -> (String, u16, MtProxySecret) {
        (self.server, self.port, self.secret)
    }
}

impl fmt::Debug for MtProxyLink {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MtProxyLink")
            .field("server", &self.server)
            .field("port", &self.port)
            .field("secret", &"REDACTED")
            .finish()
    }
}

fn transport_for_tag(tag: u8) -> Result<MtProxyTransport, MtProxyError> {
    match tag {
        ABRIDGED_TAG => Ok(MtProxyTransport::Abridged),
        INTERMEDIATE_TAG => Ok(MtProxyTransport::Intermediate),
        PADDED_INTERMEDIATE_TAG => Ok(MtProxyTransport::PaddedIntermediate),
        _ => Err(MtProxyError::UnknownSecretTag),
    }
}

fn validate_tag(tag: u8) -> Result<(), MtProxyError> {
    transport_for_tag(tag).map(|_| ())
}

fn copy_key(input: &[u8]) -> Zeroizing<[u8; MT_PROXY_SECRET_KEY_BYTES]> {
    let mut key = Zeroizing::new([0_u8; MT_PROXY_SECRET_KEY_BYTES]);
    key[..].copy_from_slice(input);
    key
}

fn copy_string(input: &str) -> Result<String, MtProxyError> {
    let mut output = String::new();
    output
        .try_reserve_exact(input.len())
        .map_err(|_| MtProxyError::AllocationFailed)?;
    output.push_str(input);
    Ok(output)
}

/// Parses the raw secret byte string using the gotd pin's length/tag rules.
/// Longer inputs are FakeTLS candidates with a cloak host; callers must still
/// select and verify the separate FakeTLS implementation before using them.
pub fn parse_secret(input: &[u8]) -> Result<MtProxySecret, MtProxyError> {
    if input.len() > MAX_SECRET_BYTES {
        return Err(MtProxyError::SecretTooLarge);
    }

    let (kind, tag, key, cloak_host, transport) = match input.len() {
        MT_PROXY_SECRET_KEY_BYTES => (
            SecretType::Simple,
            None,
            copy_key(input),
            None,
            MtProxyTransport::PaddedIntermediate,
        ),
        17 => {
            let tag = input[0];
            let transport = transport_for_tag(tag)?;
            (
                SecretType::Secured,
                Some(tag),
                copy_key(&input[1..]),
                None,
                transport,
            )
        }
        len if len > 17 => {
            let tag = input[0];
            validate_tag(tag)?;
            let host = core::str::from_utf8(&input[17..])
                .map_err(|_| MtProxyError::InvalidCloakHost)?;
            if host.is_empty()
                || host.len() > MAX_CLOAK_HOST_BYTES
                || host
                    .bytes()
                    .any(|byte| byte == 0 || byte.is_ascii_control() || byte.is_ascii_whitespace())
            {
                return Err(MtProxyError::InvalidCloakHost);
            }
            (
                SecretType::FakeTls,
                Some(tag),
                copy_key(&input[1..17]),
                Some(copy_string(host)?),
                MtProxyTransport::PaddedIntermediate,
            )
        }
        _ => return Err(MtProxyError::InvalidSecretLength),
    };
    Ok(MtProxySecret {
        kind,
        key,
        tag,
        cloak_host,
        transport,
    })
}

fn nibble(byte: u8) -> Option<u8> {
    match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        b'A'..=b'F' => Some(byte - b'A' + 10),
        _ => None,
    }
}

fn is_hex(input: &[u8]) -> bool {
    input.len() % 2 == 0 && input.iter().all(|byte| nibble(*byte).is_some())
}

fn decode_hex(input: &[u8]) -> Result<Zeroizing<Vec<u8>>, MtProxyError> {
    let mut output = Vec::new();
    output
        .try_reserve_exact(input.len() / 2)
        .map_err(|_| MtProxyError::AllocationFailed)?;
    for pair in input.chunks_exact(2) {
        let high = nibble(pair[0]).ok_or(MtProxyError::InvalidSecretEncoding)?;
        let low = nibble(pair[1]).ok_or(MtProxyError::InvalidSecretEncoding)?;
        output.push((high << 4) | low);
    }
    Ok(Zeroizing::new(output))
}

fn decode_base64url(input: &[u8]) -> Result<Zeroizing<Vec<u8>>, MtProxyError> {
    let decoded = URL_SAFE_NO_PAD
        .decode(input)
        .or_else(|_| URL_SAFE.decode(input))
        .map_err(|_| MtProxyError::InvalidSecretEncoding)?;
    Ok(Zeroizing::new(decoded))
}

fn parse_encoded_secret_bytes(input: &[u8]) -> Result<MtProxySecret, MtProxyError> {
    if input.len() > MAX_ENCODED_SECRET_BYTES {
        return Err(MtProxyError::SecretTooLarge);
    }
    if is_hex(input) {
        let decoded = decode_hex(input)?;
        return parse_secret(decoded.as_slice());
    }
    let decoded = decode_base64url(input)?;
    parse_secret(decoded.as_slice())
}

/// Decodes a hex, unpadded Base64URL, or padded Base64URL secret and applies
/// the raw secret parser. No encoded value is included in an error.
pub fn parse_encoded_secret(input: &str) -> Result<MtProxySecret, MtProxyError> {
    parse_encoded_secret_bytes(input.as_bytes())
}

fn decode_component(input: &str) -> Result<Zeroizing<Vec<u8>>, MtProxyError> {
    let bytes = input.as_bytes();
    let mut output = Vec::new();
    output
        .try_reserve_exact(bytes.len())
        .map_err(|_| MtProxyError::AllocationFailed)?;
    let mut index = 0;
    while index < bytes.len() {
        match bytes[index] {
            b'%' => {
                if index + 2 >= bytes.len() {
                    return Err(MtProxyError::InvalidQueryEncoding);
                }
                let high = nibble(bytes[index + 1]).ok_or(MtProxyError::InvalidQueryEncoding)?;
                let low = nibble(bytes[index + 2]).ok_or(MtProxyError::InvalidQueryEncoding)?;
                output.push((high << 4) | low);
                index += 3;
            }
            b'+' => {
                output.push(b' ');
                index += 1;
            }
            byte => {
                output.push(byte);
                index += 1;
            }
        }
    }
    Ok(Zeroizing::new(output))
}

fn set_component(
    slot: &mut Option<Zeroizing<Vec<u8>>>,
    value: Zeroizing<Vec<u8>>,
) -> Result<(), MtProxyError> {
    if slot.is_some() {
        return Err(MtProxyError::DuplicateQueryParameter);
    }
    *slot = Some(value);
    Ok(())
}

fn parse_port(component: &Zeroizing<Vec<u8>>) -> Result<u16, MtProxyError> {
    let text = core::str::from_utf8(component.as_slice()).map_err(|_| MtProxyError::InvalidPort)?;
    if text.is_empty()
        || text.len() > 5
        || !text.bytes().all(|byte| byte.is_ascii_digit())
    {
        return Err(MtProxyError::InvalidPort);
    }
    let mut value = 0_u32;
    for byte in text.bytes() {
        value = value
            .checked_mul(10)
            .and_then(|current| current.checked_add(u32::from(byte - b'0')))
            .ok_or(MtProxyError::InvalidPort)?;
    }
    if value == 0 || value > u32::from(u16::MAX) {
        return Err(MtProxyError::InvalidPort);
    }
    u16::try_from(value).map_err(|_| MtProxyError::InvalidPort)
}

/// Parses `tg://proxy?...` and `https://t.me/proxy?...` share links. Query
/// parameters are deliberately unique and limited to `server`, `port`, and
/// `secret`; unknown or ambiguous parameters fail closed.
pub fn parse_link(link: &str) -> Result<MtProxyLink, MtProxyError> {
    if link.len() > MAX_MTPROXY_LINK_BYTES {
        return Err(MtProxyError::InputTooLarge);
    }
    if link.as_bytes().iter().any(|byte| byte.is_ascii_control()) {
        return Err(MtProxyError::UnsupportedLink);
    }
    let query = if let Some(query) = link.strip_prefix("tg://proxy?") {
        query
    } else if let Some(query) = link.strip_prefix("https://t.me/proxy?") {
        query
    } else {
        return Err(MtProxyError::UnsupportedLink);
    };
    if query.is_empty() || query.contains('#') {
        return Err(MtProxyError::MalformedQuery);
    }

    let mut server = None;
    let mut port = None;
    let mut secret = None;
    for parameter in query.split('&') {
        let (name, value) = parameter
            .split_once('=')
            .ok_or(MtProxyError::MalformedQuery)?;
        let value = decode_component(value)?;
        match name {
            "server" => set_component(&mut server, value)?,
            "port" => set_component(&mut port, value)?,
            "secret" => set_component(&mut secret, value)?,
            _ => return Err(MtProxyError::UnknownQueryParameter),
        }
    }

    let server = server.ok_or(MtProxyError::MissingServer)?;
    let port = port.ok_or(MtProxyError::MissingPort)?;
    let secret = secret.ok_or(MtProxyError::MissingSecret)?;
    let server_text =
        core::str::from_utf8(server.as_slice()).map_err(|_| MtProxyError::InvalidServer)?;
    if server_text.is_empty()
        || server_text.len() > MAX_SERVER_BYTES
        || server_text.bytes().any(|byte| {
            byte.is_ascii_control()
                || byte.is_ascii_whitespace()
                || matches!(byte, b'/' | b'?' | b'#' | b'&' | b'=')
        })
    {
        return Err(MtProxyError::InvalidServer);
    }
    let port = parse_port(&port)?;
    let secret = parse_encoded_secret_bytes(secret.as_slice())?;
    Ok(MtProxyLink {
        server: copy_string(server_text)?,
        port,
        secret,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn hex(input: &str) -> Vec<u8> {
        assert_eq!(input.len() % 2, 0);
        input
            .as_bytes()
            .chunks_exact(2)
            .map(|pair| {
                let high = nibble(pair[0]).expect("valid test hex");
                let low = nibble(pair[1]).expect("valid test hex");
                (high << 4) | low
            })
            .collect()
    }

    const SIMPLE: &str = "52a493bdfb90eea55739eabff2d92a14";
    const SECURED: &str = "ddf05fb7acb549be047a7c585116581418";
    const FAKE_TLS: &str = "ee852380f362a09343efb4690c4e17862e676f6f676c652e636f6d";

    #[test]
    fn gotd_secret_vectors_and_codec_mapping() -> Result<(), MtProxyError> {
        let simple = parse_secret(&hex(SIMPLE))?;
        assert_eq!(simple.kind(), SecretType::Simple);
        assert_eq!(simple.key(), &hex(SIMPLE)[..]);
        assert_eq!(simple.transport(), MtProxyTransport::PaddedIntermediate);
        assert_eq!(simple.protocol_tag(), [0xdd; 4]);
        assert_eq!(simple.obfuscated2_key()?, &hex(SIMPLE)[..]);

        let secured = parse_secret(&hex(SECURED))?;
        assert_eq!(secured.kind(), SecretType::Secured);
        assert_eq!(secured.tag(), Some(0xdd));
        assert_eq!(secured.transport(), MtProxyTransport::PaddedIntermediate);
        assert_eq!(secured.key(), &hex(SECURED)[1..]);

        let intermediate = parse_secret(&hex("eef05fb7acb549be047a7c585116581418"))?;
        assert_eq!(intermediate.kind(), SecretType::Secured);
        assert_eq!(intermediate.transport(), MtProxyTransport::Intermediate);
        assert_eq!(intermediate.protocol_tag(), [0xee; 4]);

        let bing = parse_secret(&hex("eedf71035a8ed48a623d8e83e66aec4d0562696e672e636f6d"))?;
        assert_eq!(bing.kind(), SecretType::FakeTls);
        assert_eq!(bing.cloak_host(), Some("bing.com"));
        let yandex = parse_secret(&hex("ee7cea5c13d65f12fd808de70ddcc8d3a979616e6465782e7275"))?;
        assert_eq!(yandex.kind(), SecretType::FakeTls);
        assert_eq!(yandex.cloak_host(), Some("yandex.ru"));
        Ok(())
    }

    #[test]
    fn fake_tls_secret_separates_key_tag_and_cloak_host() -> Result<(), MtProxyError> {
        let secret = parse_secret(&hex(FAKE_TLS))?;
        assert_eq!(secret.kind(), SecretType::FakeTls);
        assert_eq!(secret.tag(), Some(0xee));
        assert_eq!(secret.cloak_host(), Some("google.com"));
        assert_eq!(secret.key(), &hex(FAKE_TLS)[1..17]);
        assert_eq!(secret.transport(), MtProxyTransport::PaddedIntermediate);
        assert_eq!(
            secret.obfuscated2_key().err(),
            Some(MtProxyError::FakeTlsUnsupported)
        );
        Ok(())
    }

    #[test]
    fn encoded_secret_accepts_hex_and_both_base64url_forms() -> Result<(), MtProxyError> {
        let from_hex = parse_encoded_secret(SIMPLE)?;
        let from_raw = parse_encoded_secret("UqSTvfuQ7qVXOeq_8tkqFA")?;
        let from_padded = parse_encoded_secret("UqSTvfuQ7qVXOeq_8tkqFA==")?;
        assert_eq!(from_hex.key(), from_raw.key());
        assert_eq!(from_hex.key(), from_padded.key());

        let secured_raw = parse_encoded_secret("3fBft6y1Sb4EenxYURZYFBg")?;
        let secured_padded = parse_encoded_secret("3fBft6y1Sb4EenxYURZYFBg=")?;
        assert_eq!(secured_raw.kind(), SecretType::Secured);
        assert_eq!(secured_raw.key(), secured_padded.key());
        assert_eq!(secured_raw.key(), &hex(SECURED)[1..]);

        let fake_tls = parse_encoded_secret("7oUjgPNioJND77RpDE4Xhi5nb29nbGUuY29t")?;
        assert_eq!(fake_tls.kind(), SecretType::FakeTls);
        assert_eq!(fake_tls.cloak_host(), Some("google.com"));
        assert_eq!(fake_tls.key(), &hex(FAKE_TLS)[1..17]);
        Ok(())
    }

    #[test]
    fn link_parser_accepts_reference_forms() -> Result<(), MtProxyError> {
        let link = parse_link(&alloc::format!(
            "tg://proxy?server=1.2.3.4&port=443&secret={SIMPLE}"
        ))?;
        assert_eq!(link.server(), "1.2.3.4");
        assert_eq!(link.port(), 443);
        assert_eq!(link.secret().kind(), SecretType::Simple);

        let link = parse_link(&alloc::format!(
            "https://t.me/proxy?server=proxy.example.com&port=8443&secret={}",
            "UqSTvfuQ7qVXOeq_8tkqFA=="
        ))?;
        assert_eq!(link.server(), "proxy.example.com");
        assert_eq!(link.port(), 8443);
        assert_eq!(link.secret().key(), &hex(SIMPLE)[..]);
        Ok(())
    }

    #[test]
    fn debug_output_redacts_secret_material() -> Result<(), MtProxyError> {
        let secret = parse_secret(b"0123456789abcdef")?;
        let rendered = alloc::format!("{secret:?}");
        assert!(rendered.contains("REDACTED"));
        assert!(!rendered.contains("0123456789abcdef"));
        Ok(())
    }

    #[test]
    fn invalid_secrets_and_links_fail_closed() {
        assert_eq!(
            parse_secret(&[0_u8; 15]).err(),
            Some(MtProxyError::InvalidSecretLength)
        );
        assert_eq!(
            parse_secret(&[0_u8; 0]).err(),
            Some(MtProxyError::InvalidSecretLength)
        );
        assert_eq!(
            parse_secret(&[0_u8; MAX_SECRET_BYTES + 1]).err(),
            Some(MtProxyError::SecretTooLarge)
        );
        let mut unknown_tag = hex(SECURED);
        unknown_tag[0] = 0;
        assert_eq!(
            parse_secret(&unknown_tag).err(),
            Some(MtProxyError::UnknownSecretTag)
        );
        assert_eq!(
            parse_encoded_secret("not-a-secret!").err(),
            Some(MtProxyError::InvalidSecretEncoding)
        );
        assert!(parse_secret(&hex("52a493bdfb90eea55739eabff2d92a")).is_err());
        assert!(parse_secret(&hex("52a493bdfb90eea55739eabff2d92a1422")).is_err());

        let valid = alloc::format!("tg://proxy?server=1.2.3.4&port=443&secret={SIMPLE}");
        assert_eq!(
            parse_link("https://example.com/proxy?server=x").err(),
            Some(MtProxyError::UnsupportedLink)
        );
        assert_eq!(
            parse_link(&valid.replace("port=443", "port=0")).err(),
            Some(MtProxyError::InvalidPort)
        );
        assert_eq!(
            parse_link(&valid.replace("port=443", "port=65536")).err(),
            Some(MtProxyError::InvalidPort)
        );
        assert_eq!(
            parse_link(&valid.replace("port=443", "port=443&port=444")).err(),
            Some(MtProxyError::DuplicateQueryParameter)
        );
        assert_eq!(
            parse_link(&valid.replace("port=443", "port=443&extra=x")).err(),
            Some(MtProxyError::UnknownQueryParameter)
        );
        assert_eq!(
            parse_link(&valid.replace("secret=", "secret=%ZZ")).err(),
            Some(MtProxyError::InvalidQueryEncoding)
        );
        assert_eq!(
            parse_link(&valid.replace("server=1.2.3.4", "server=")).err(),
            Some(MtProxyError::InvalidServer)
        );
    }
}
