//! DPI strategies: how the first bytes of a connection are reshaped so that
//! equipment inspecting single packets can't read the server name.
//!
//! Everything here is pure byte manipulation. It is shared by every adapter.

use std::ops::Range;

use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Strategy {
    /// Re-frame the TLS ClientHello as two TLS records, cut in the middle of
    /// the server name. The bytes on the wire change, but it is still valid
    /// TLS: Equipment that reassembles TCP segments before looking still
    /// doesn't see the name in one record.
    TlsRecordSplit,
    /// Send the ClientHello unchanged, as two TCP segments cut in the middle
    /// of the server name. Does nothing against equipment that reassembles
    /// TCP.
    SplitSni,
    /// [`Strategy::TlsRecordSplit`] with more cuts: before the server name
    /// and twice inside it, four records in all.
    TlsRecordMulti,
    /// [`Strategy::SplitSni`] with the first piece arriving last: It is sent
    /// so that it dies on the way, and the system sends it again after the
    /// second one. Equipment that expects the pieces in order loses track.
    SplitDisorder,
    /// Two TLS records, as [`Strategy::TlsRecordSplit`] makes them, with the
    /// first arriving last, as in [`Strategy::SplitDisorder`].
    TlsRecordDisorder,
    /// [`Strategy::SplitSni`] with one byte of urgent data between the
    /// pieces. A server leaves such a byte out of what it reads; equipment
    /// that doesn't finds a name that is wrong.
    SplitUrgent,
    /// Each connection goes out unchanged first. One that is cut before the
    /// server says anything is opened again with one strategy after
    /// another, and what worked is remembered for that host. The default.
    #[default]
    Auto,
}

impl Strategy {
    /// The strategies that reshape something, in the order
    /// [`Strategy::Auto`] tries them. On the filtered network where they
    /// were measured, the first and third opened every site, those that
    /// offer only TLS 1.2 included; the second and fourth needed TLS 1.3.
    /// Those that wait for a piece to be sent again are slower, so they come
    /// after their quicker kin.
    pub const ALL: [Strategy; 6] = [
        Strategy::TlsRecordMulti,
        Strategy::TlsRecordSplit,
        Strategy::SplitUrgent,
        Strategy::TlsRecordDisorder,
        Strategy::SplitSni,
        Strategy::SplitDisorder,
    ];

    /// The name the config uses.
    pub fn name(self) -> &'static str {
        match self {
            Strategy::TlsRecordSplit => "tls-record-split",
            Strategy::SplitSni => "split-sni",
            Strategy::TlsRecordMulti => "tls-record-multi",
            Strategy::SplitDisorder => "split-disorder",
            Strategy::TlsRecordDisorder => "tls-record-disorder",
            Strategy::SplitUrgent => "split-urgent",
            Strategy::Auto => "auto",
        }
    }
}

/// How a [`Piece`] is sent.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sent {
    Normally,
    /// With a hop limit so low that it never arrives, so the system sends it
    /// again once what follows is out.
    Late,
    /// With one more byte after it, marked as urgent, which the server
    /// doesn't read as part of the stream.
    WithUrgentByte,
}

/// What is written at once, as a segment of its own.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Piece {
    pub bytes: Vec<u8>,
    pub sent: Sent,
}

impl Piece {
    fn normal(bytes: impl Into<Vec<u8>>) -> Self {
        Piece {
            bytes: bytes.into(),
            sent: Sent::Normally,
        }
    }
}

/// The first byte of a TLS handshake record.
pub(crate) const HANDSHAKE: u8 = 0x16;
const CLIENT_HELLO: u8 = 0x01;
const RECORD_HEADER: usize = 5;
const SERVER_NAME: u16 = 0;

/// Total length of the TLS handshake record `data` starts with, header
/// included, if it starts with one. The record may not be fully in `data` yet.
pub fn record_len(data: &[u8]) -> Option<usize> {
    let header = data.get(..RECORD_HEADER)?;
    (header[0] == HANDSHAKE && header[1] == 0x03)
        .then(|| RECORD_HEADER + usize::from(u16::from_be_bytes([header[3], header[4]])))
}

pub fn is_client_hello(data: &[u8]) -> bool {
    record_len(data).is_some() && data.get(RECORD_HEADER) == Some(&CLIENT_HELLO)
}

const SUPPORTED_VERSIONS: u16 = 43;

/// The body of the ClientHello extension numbered `kind`, if present.
fn extension(data: &[u8], kind: u16) -> Option<Range<usize>> {
    if !is_client_hello(data) {
        return None;
    }
    let mut at = Cursor { data, pos: 0 };
    at.skip(RECORD_HEADER + 4)?; // record header, handshake type and length
    at.skip(2 + 32)?; // client version, random
    let session_id = at.u8()?;
    at.skip(session_id.into())?;
    let cipher_suites = at.u16()?;
    at.skip(cipher_suites.into())?;
    let compression = at.u8()?;
    at.skip(compression.into())?;
    let extensions_end = usize::from(at.u16()?) + at.pos;

    while at.pos < extensions_end {
        let found = at.u16()?;
        let len = usize::from(at.u16()?);
        let body = at.pos..at.pos + len;
        if found == kind {
            return (body.end <= data.len()).then_some(body);
        }
        at.skip(len)?;
    }
    None
}

/// Where the server name's bytes sit inside a ClientHello, if it has one.
pub fn sni_range(data: &[u8]) -> Option<Range<usize>> {
    let body = extension(data, SERVER_NAME)?;
    let mut at = Cursor {
        data,
        pos: body.start,
    };
    at.skip(2)?; // server name list length
    let name_type = at.u8()?;
    let name_len = usize::from(at.u16()?);
    let range = at.pos..at.pos + name_len;
    (name_type == 0 && name_len > 0 && range.end <= body.end).then_some(range)
}

/// Whether a ClientHello offers TLS 1.3. From 1.3 on the server's certificate
/// travels encrypted; before that, anyone on the path can read it.
pub fn offers_tls13(data: &[u8]) -> bool {
    extension(data, SUPPORTED_VERSIONS).is_some_and(|body| {
        // One length byte, then two bytes per version.
        let versions = data[body].get(1..).unwrap_or_default();
        versions.as_chunks::<2>().0.contains(&[0x03, 0x04])
    })
}

/// Splits `data`, the first bytes a client sends, into the pieces to write
/// one at a time. Anything that isn't a ClientHello comes back untouched,
/// and so does everything under [`Strategy::Auto`], which only decides which
/// of the others to use.
pub fn pieces(strategy: Strategy, data: &[u8]) -> Vec<Piece> {
    if !is_client_hello(data) || strategy == Strategy::Auto {
        return vec![Piece::normal(data)];
    }
    // Without a readable server name, cutting the hello in half still keeps
    // it out of a single packet.
    let name = sni_range(data).unwrap_or(data.len() / 2..data.len() / 2);
    let middle = name.start + name.len() / 2;
    let in_two = || vec![data[..middle].to_vec(), data[middle..].to_vec()];

    let parts = match strategy {
        Strategy::TlsRecordSplit | Strategy::TlsRecordDisorder => {
            split_record(data, &[middle]).unwrap_or_else(in_two)
        }
        Strategy::TlsRecordMulti => {
            let third = name.len() / 3;
            let mut cuts = vec![name.start, name.start + third, name.end - third];
            cuts.dedup();
            split_record(data, &cuts).unwrap_or_else(in_two)
        }
        _ => in_two(),
    };
    let mut pieces: Vec<Piece> = parts.into_iter().map(Piece::normal).collect();
    pieces[0].sent = match strategy {
        Strategy::SplitDisorder | Strategy::TlsRecordDisorder => Sent::Late,
        Strategy::SplitUrgent => Sent::WithUrgentByte,
        _ => Sent::Normally,
    };
    pieces
}

/// Re-frames the first record of `data` as several, cut at `cuts`, which
/// go up.
fn split_record(data: &[u8], cuts: &[usize]) -> Option<Vec<Vec<u8>>> {
    let end = record_len(data)?;
    if end > data.len() || *cuts.first()? <= RECORD_HEADER || *cuts.last()? >= end {
        return None;
    }
    let record = |payload: &[u8]| {
        let len = u16::try_from(payload.len()).expect("a piece of a record fits in a record");
        let mut out = data[..3].to_vec();
        out.extend_from_slice(&len.to_be_bytes());
        out.extend_from_slice(payload);
        out
    };
    let mut records = Vec::new();
    let mut start = RECORD_HEADER;
    for cut in cuts.iter().copied().chain([end]) {
        records.push(record(&data[start..cut]));
        start = cut;
    }
    records.last_mut()?.extend_from_slice(&data[end..]);
    Some(records)
}

struct Cursor<'a> {
    data: &'a [u8],
    pos: usize,
}

impl Cursor<'_> {
    fn skip(&mut self, count: usize) -> Option<()> {
        self.pos = self.pos.checked_add(count)?;
        (self.pos <= self.data.len()).then_some(())
    }

    fn u8(&mut self) -> Option<u8> {
        let value = *self.data.get(self.pos)?;
        self.pos += 1;
        Some(value)
    }

    fn u16(&mut self) -> Option<u16> {
        let bytes = self.data.get(self.pos..self.pos + 2)?;
        self.pos += 2;
        Some(u16::from_be_bytes([bytes[0], bytes[1]]))
    }
}

/// A minimal but well-formed ClientHello for `server_name`.
#[cfg(test)]
pub(crate) fn sample_client_hello(server_name: &str) -> Vec<u8> {
    let name = server_name.as_bytes();
    let be16 = |value: usize| u16::try_from(value).unwrap().to_be_bytes();

    let mut sni = Vec::new();
    sni.extend_from_slice(&be16(name.len() + 3)); // server name list
    sni.push(0); // host_name
    sni.extend_from_slice(&be16(name.len()));
    sni.extend_from_slice(name);

    let mut extensions = Vec::new();
    extensions.extend_from_slice(&[0x00, 0x0b, 0x00, 0x02, 0x01, 0x00]); // ec_point_formats
    extensions.extend_from_slice(&SERVER_NAME.to_be_bytes());
    extensions.extend_from_slice(&be16(sni.len()));
    extensions.extend_from_slice(&sni);

    let mut body = vec![0x03, 0x03]; // client version
    body.extend_from_slice(&[7; 32]); // random
    body.push(4); // session id
    body.extend_from_slice(&[9; 4]);
    body.extend_from_slice(&[0x00, 0x02, 0x13, 0x01]); // one cipher suite
    body.extend_from_slice(&[0x01, 0x00]); // no compression
    body.extend_from_slice(&be16(extensions.len()));
    body.extend_from_slice(&extensions);

    let mut hello = vec![HANDSHAKE, 0x03, 0x01];
    hello.extend_from_slice(&be16(body.len() + 4));
    hello.push(CLIENT_HELLO);
    hello.extend_from_slice(&[0, be16(body.len())[0], be16(body.len())[1]]);
    hello.extend_from_slice(&body);
    hello
}

#[cfg(test)]
mod tests {
    use super::*;

    const NAME: &str = "blocked.example.com";

    fn segments(strategy: Strategy, data: &[u8]) -> Vec<Vec<u8>> {
        pieces(strategy, data)
            .into_iter()
            .map(|piece| piece.bytes)
            .collect()
    }

    fn contains(haystack: &[u8], needle: &[u8]) -> bool {
        haystack
            .windows(needle.len())
            .any(|window| window == needle)
    }

    #[test]
    fn finds_the_server_name() {
        let hello = sample_client_hello(NAME);
        let range = sni_range(&hello).unwrap();
        assert_eq!(&hello[range], NAME.as_bytes());
    }

    #[test]
    fn tells_tls13_offers_apart() {
        let hello = sample_client_hello(NAME);
        assert!(!offers_tls13(&hello));
        assert!(!offers_tls13(b"GET / HTTP/1.1\r\n\r\n"));
    }

    #[test]
    fn truncated_or_foreign_data_has_no_server_name() {
        let hello = sample_client_hello(NAME);
        for len in 0..hello.len() - NAME.len() {
            assert_eq!(sni_range(&hello[..len]), None, "at length {len}");
        }
        assert_eq!(sni_range(b"GET / HTTP/1.1\r\n\r\n"), None);
    }

    #[test]
    fn split_sni_keeps_the_bytes_and_hides_the_name() {
        let hello = sample_client_hello(NAME);
        let pieces = segments(Strategy::SplitSni, &hello);
        assert_eq!(pieces.len(), 2);
        assert_eq!(pieces.concat(), hello);
        for piece in &pieces {
            assert!(!contains(piece, NAME.as_bytes()));
        }
    }

    #[test]
    fn record_split_makes_two_valid_records_with_the_same_payload() {
        let mut data = sample_client_hello(NAME);
        data.extend_from_slice(b"early data");
        let end = record_len(&data).unwrap();
        let pieces = segments(Strategy::TlsRecordSplit, &data);
        assert_eq!(pieces.len(), 2);

        let first = &pieces[0];
        assert_eq!(record_len(first), Some(first.len()));
        let second_len = record_len(&pieces[1]).unwrap();
        let payload = [
            &first[RECORD_HEADER..],
            &pieces[1][RECORD_HEADER..second_len],
        ]
        .concat();
        assert_eq!(payload, &data[RECORD_HEADER..end]);
        assert_eq!(&pieces[1][second_len..], b"early data");
        for piece in &pieces {
            assert!(!contains(piece, NAME.as_bytes()));
        }
    }

    #[test]
    fn record_split_falls_back_when_the_record_is_incomplete() {
        let hello = sample_client_hello(NAME);
        let partial = &hello[..hello.len() - 1];
        let pieces = segments(Strategy::TlsRecordSplit, partial);
        assert_eq!(pieces.concat(), partial);
    }

    #[test]
    fn other_traffic_is_left_alone() {
        for strategy in Strategy::ALL.into_iter().chain([Strategy::Auto]) {
            let data = b"GET / HTTP/1.1\r\nHost: example.com\r\n\r\n";
            assert_eq!(segments(strategy, data), vec![data.to_vec()]);
            assert_eq!(segments(strategy, b""), vec![Vec::<u8>::new()]);
        }
    }

    /// What every strategy promises: The server reads the same handshake,
    /// and no piece carries the whole name.
    #[test]
    fn every_strategy_keeps_the_handshake_and_hides_the_name() {
        let hello = sample_client_hello(NAME);
        for strategy in Strategy::ALL {
            let sent = segments(strategy, &hello).concat();
            let mut payload = Vec::new();
            let mut rest = &sent[..];
            while !rest.is_empty() {
                let len = record_len(rest).unwrap();
                payload.extend_from_slice(&rest[RECORD_HEADER..len]);
                rest = &rest[len..];
            }
            assert_eq!(payload, &hello[RECORD_HEADER..], "{strategy:?}");
            for piece in pieces(strategy, &hello) {
                assert!(!contains(&piece.bytes, NAME.as_bytes()), "{strategy:?}");
            }
        }
        assert_eq!(segments(Strategy::TlsRecordMulti, &hello).len(), 4);
        assert_eq!(segments(Strategy::Auto, &hello), vec![hello]);
    }

    #[test]
    fn a_very_short_name_is_split_too() {
        for name in ["a", "ab", "t.co"] {
            let hello = sample_client_hello(name);
            for strategy in Strategy::ALL {
                assert!(segments(strategy, &hello).len() >= 2, "{strategy:?} {name}");
            }
        }
    }

    #[test]
    fn names_are_the_ones_the_config_uses() {
        for strategy in Strategy::ALL.into_iter().chain([Strategy::Auto]) {
            let written = serde_json::to_value(strategy).unwrap();
            assert_eq!(written, strategy.name());
        }
    }
}
