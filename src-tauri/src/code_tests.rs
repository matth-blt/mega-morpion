use super::*;

#[test]
fn known_code_is_stable() {
    let code = GameCode::new(Ipv4Addr::new(192, 168, 1, 42), 0);
    assert_eq!(code.compact(), "04N000");
    assert_eq!(code.to_string(), "04N-000");
}

#[test]
fn parse_reverses_compact_and_display() {
    let cases = [
        (Ipv4Addr::new(10, 0, 0, 1), 1),
        (Ipv4Addr::new(192, 168, 255, 254), 0x3FFF),
        (Ipv4Addr::new(172, 16, 7, 99), 4242),
    ];
    for (ip, secret) in cases {
        let code = GameCode::new(ip, secret);
        assert_eq!(GameCode::parse(&code.compact()), Some(code));
        assert_eq!(GameCode::parse(&code.to_string()), Some(code));
    }
}

#[test]
fn parse_ignores_case_spaces_and_dashes() {
    let code = GameCode::new(Ipv4Addr::new(192, 168, 1, 42), 0);
    assert_eq!(GameCode::parse(" 04n - 000 "), Some(code));
}

#[test]
fn parse_reads_ambiguous_letters_as_digits() {
    assert_eq!(GameCode::parse("O4NOOO"), GameCode::parse("04N000"));
    assert_eq!(GameCode::parse("IL0000"), GameCode::parse("110000"));
}

#[test]
fn parse_refuses_bad_input() {
    assert_eq!(GameCode::parse("04N00"), None);
    assert_eq!(GameCode::parse("04N0000"), None);
    assert_eq!(GameCode::parse("04U000"), None);
    assert_eq!(GameCode::parse("04N00!"), None);
}

#[test]
fn secret_is_limited_to_14_bits() {
    let ip = Ipv4Addr::new(192, 168, 1, 42);
    assert_eq!(GameCode::new(ip, 0xFFFF), GameCode::new(ip, 0x3FFF));
}

#[test]
fn guess_ip_keeps_own_prefix() {
    let code = GameCode::new(Ipv4Addr::new(192, 168, 1, 42), 7);
    assert_eq!(
        code.guess_ip(Ipv4Addr::new(192, 168, 1, 10)),
        Ipv4Addr::new(192, 168, 1, 42)
    );
    assert_eq!(
        code.guess_ip(Ipv4Addr::new(10, 3, 9, 9)),
        Ipv4Addr::new(10, 3, 1, 42)
    );
}
