//! Game codes: six Crockford base32 characters carrying the host's last two IPv4 octets and a secret.

use std::fmt;
use std::net::Ipv4Addr;

const ALPHABET: &[u8; 32] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const SECRET_MASK: u16 = 0x3FFF;

/// A game code, as shared by the host with the guest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct GameCode {
    octets: [u8; 2],
    secret: u16,
}

impl GameCode {
    /// Builds the code of a host at `ip`; only the low 14 bits of `secret` are kept.
    pub fn new(ip: Ipv4Addr, secret: u16) -> GameCode {
        let [_, _, third, fourth] = ip.octets();
        GameCode {
            octets: [third, fourth],
            secret: secret & SECRET_MASK,
        }
    }

    /// Builds the code of a host at `ip` with a random secret.
    pub fn random(ip: Ipv4Addr) -> GameCode {
        GameCode::new(ip, rand::random())
    }

    /// Parses a code typed by a user. Case, spaces and dashes are ignored;
    /// `O` reads as `0` and `I`/`L` as `1`, as in Crockford base32.
    ///
    /// # Returns
    /// `None` unless the input holds exactly six valid characters.
    pub fn parse(input: &str) -> Option<GameCode> {
        let digits: Vec<u32> = input
            .chars()
            .filter(|c| !c.is_whitespace() && *c != '-')
            .map(decode_char)
            .collect::<Option<_>>()?;
        if digits.len() != 6 {
            return None;
        }
        let value = digits.iter().fold(0u32, |acc, digit| (acc << 5) | digit);
        Some(GameCode {
            octets: [(value >> 22) as u8, (value >> 14) as u8],
            secret: value as u16 & SECRET_MASK,
        })
    }

    /// Guesses the host's address: the guest's first two octets followed by the code's two.
    pub fn guess_ip(&self, own: Ipv4Addr) -> Ipv4Addr {
        let [first, second, _, _] = own.octets();
        Ipv4Addr::new(first, second, self.octets[0], self.octets[1])
    }

    /// Returns the six characters without separator, as sent over the network.
    pub fn compact(&self) -> String {
        let value = (u32::from(self.octets[0]) << 22)
            | (u32::from(self.octets[1]) << 14)
            | u32::from(self.secret);
        (0..6)
            .rev()
            .map(|i| ALPHABET[((value >> (5 * i)) & 31) as usize] as char)
            .collect()
    }
}

impl fmt::Display for GameCode {
    /// Formats the code as `K7Q-M2P`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let compact = self.compact();
        write!(f, "{}-{}", &compact[..3], &compact[3..])
    }
}

fn decode_char(c: char) -> Option<u32> {
    let c = match c.to_ascii_uppercase() {
        'O' => '0',
        'I' | 'L' => '1',
        other => other,
    };
    ALPHABET
        .iter()
        .position(|&a| char::from(a) == c)
        .map(|i| i as u32)
}

#[cfg(test)]
#[path = "code_tests.rs"]
mod tests;
