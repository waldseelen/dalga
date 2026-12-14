//! Header/cookie text formats people actually paste into the importer. All values are synthetic.

use ytm_core::{CoreError, decode_text_bytes, netscape_cookies_to_header_at, parse_auth_input};

const COOKIE: &str = "SID=fake_sid; __Secure-3PAPISID=fake3p; SAPISID=fakesap; PREF=tz=UTC";

fn assert_signs_in(raw: &str) {
    let creds = parse_auth_input(raw).unwrap_or_else(|e| panic!("parse failed: {e}\n---\n{raw}"));
    assert!(
        creds.cookie.contains("__Secure-3PAPISID=fake3p"),
        "{}",
        creds.cookie
    );
}

#[test]
fn bare_cookie_string_with_colon_in_a_value_is_accepted() {
    let raw = "__Secure-3PAPISID=fake3p; __Secure-ENID=12.SE=ab:cd; VISITOR=x";
    assert_signs_in(raw);
    let creds = parse_auth_input(raw).expect("parse");
    assert!(
        creds.cookie.contains("ENID=12.SE=ab:cd"),
        "{}",
        creds.cookie
    );
}

#[test]
fn raw_cookie_line_bom_crlf_quotes_and_trailing_space_are_tolerated() {
    assert_signs_in(&format!("\u{feff}Cookie: {COOKIE}   \r\n"));
    assert_signs_in(&format!("\"Cookie: {COOKIE}\""));
    assert_signs_in(&format!("'{COOKIE}'"));
    assert_signs_in(&format!(
        "\r\n  cookie: {COOKIE};\r\nuser-agent: UA/1.0\r\n"
    ));
}

#[test]
fn utf16_pipe_output_is_decoded_with_and_without_bom() {
    let text = format!("Cookie: {COOKIE}\r\n");
    let mut le_bom = vec![0xFF, 0xFE];
    le_bom.extend(text.encode_utf16().flat_map(u16::to_le_bytes));
    assert_signs_in(&decode_text_bytes(&le_bom));

    let le: Vec<u8> = text.encode_utf16().flat_map(u16::to_le_bytes).collect();
    assert_signs_in(&decode_text_bytes(&le));

    let be: Vec<u8> = text.encode_utf16().flat_map(u16::to_be_bytes).collect();
    assert_signs_in(&decode_text_bytes(&be));

    let mut utf8_bom = vec![0xEF, 0xBB, 0xBF];
    utf8_bom.extend(text.as_bytes());
    assert_signs_in(&decode_text_bytes(&utf8_bom));
}

#[test]
fn devtools_headers_with_colon_pseudo_headers_parse() {
    let raw = format!(
        ":authority: music.youtube.com\n:method: POST\n:path: /youtubei/v1/browse?prettyPrint=false\n\
         :scheme: https\naccept: */*\ncookie: {COOKIE}\nuser-agent: UA/9.9\nx-goog-authuser: 2\n"
    );
    assert_signs_in(&raw);
    let creds = parse_auth_input(&raw).expect("parse");
    assert_eq!(creds.user_agent, "UA/9.9");
    assert_eq!(creds.x_goog_authuser.as_deref(), Some("2"));
}

#[test]
fn devtools_alternating_format_with_pseudo_headers_stays_aligned() {
    let raw = format!(
        ":authority\nmusic.youtube.com\n:method\nPOST\n:path\n/youtubei/v1/browse\n:scheme\nhttps\n\
         accept\n*/*\ncookie\n{COOKIE}\nuser-agent\nUA/9.9\nx-goog-authuser\n3\n"
    );
    let creds = parse_auth_input(&raw).expect("parse");
    assert_eq!(creds.user_agent, "UA/9.9");
    assert_eq!(creds.x_goog_authuser.as_deref(), Some("3"));
    assert!(creds.cookie.contains("fake3p"));
}

#[test]
fn copy_as_curl_bash_cmd_and_powershell_all_import() {
    let bash = format!(
        "curl 'https://music.youtube.com/youtubei/v1/browse?prettyPrint=false' \\\n  \
         -H 'accept: */*' \\\n  -H 'cookie: {COOKIE}' \\\n  -H 'user-agent: UA/1.0' \\\n  \
         -H 'x-goog-authuser: 1' \\\n  --data-raw '{{\"context\":{{}}}}'"
    );
    assert_signs_in(&bash);
    assert_eq!(parse_auth_input(&bash).expect("bash").user_agent, "UA/1.0");

    let bash_b = format!("curl 'https://music.youtube.com/' -b '{COOKIE}' -H 'user-agent: UA/2'");
    assert_signs_in(&bash_b);

    let cmd = format!(
        "curl ^\"https://music.youtube.com/youtubei/v1/browse^\" ^\r\n  \
         -H ^\"accept: */*^\" ^\r\n  -H ^\"cookie: {COOKIE}^\" ^\r\n  \
         -H ^\"user-agent: UA/3^\" ^\r\n  --data-raw ^\"^{{^\\^\"context^\\^\":^{{^}}^}}^\""
    );
    assert_signs_in(&cmd);
    assert_eq!(parse_auth_input(&cmd).expect("cmd").user_agent, "UA/3");

    let ps_cmd = format!(
        "Invoke-WebRequest -UseBasicParsing -Uri \"https://music.youtube.com/x\" `\n-WebSession $session `\n\
         -Headers @{{\n\"cookie\"=\"{COOKIE}\"\n\"user-agent\"=\"UA/4\"\n}}"
    );
    assert_signs_in(&ps_cmd);
    assert_eq!(parse_auth_input(&ps_cmd).expect("ps").user_agent, "UA/4");
}

#[test]
fn powershell_session_cookies_are_collected() {
    let raw = "Invoke-WebRequest -UseBasicParsing -Uri \"https://music.youtube.com/x\" `\n\
        -WebSession $session -Headers @{\"accept\"=\"*/*\"}\n\
        $session.Cookies.Add((New-Object System.Net.Cookie(\"SID\", \"fake_sid\", \"/\", \".youtube.com\")))\n\
        $session.Cookies.Add((New-Object System.Net.Cookie(\"__Secure-3PAPISID\", \"fake3p\", \"/\", \".youtube.com\")))";
    assert_signs_in(raw);
}

#[test]
fn missing_cookie_error_names_what_is_missing_and_never_leaks_values() {
    let err = parse_auth_input("Cookie: SID=topsecretvalue; HSID=anothersecret").unwrap_err();
    let msg = err.to_string();
    assert!(matches!(err, CoreError::InvalidAuthInput(_)), "{msg}");
    assert!(
        msg.contains("__Secure-3PAPISID") && msg.contains("SAPISID"),
        "{msg}"
    );
    assert!(msg.contains("SID") && msg.contains("HSID"), "{msg}");
    assert!(
        !msg.contains("topsecretvalue") && !msg.contains("anothersecret"),
        "{msg}"
    );

    let err = parse_auth_input("accept: */*\nuser-agent: UA/1\n")
        .unwrap_err()
        .to_string();
    assert!(
        err.contains("Cookie header") && err.contains("accept"),
        "{err}"
    );
}

const JAR: &str = "# Netscape HTTP Cookie File\n\
.youtube.com\tTRUE\t/\tTRUE\t4102444800\tSAPISID\tfakesap\n\
#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t4102444800\t__Secure-3PAPISID\tfake3p\n\
#HttpOnly_.youtube.com\tTRUE\t/\tTRUE\t0\tSID\tfake_sid\n\
.google.com\tTRUE\t/\tTRUE\t4102444800\tNID\tshould_not_be_here\n";

#[test]
fn cookies_txt_is_accepted_by_the_generic_importer_with_crlf_and_bom() {
    let crlf = format!("\u{feff}{}", JAR.replace('\n', "\r\n"));
    let creds = parse_auth_input(&crlf).expect("cookies.txt");
    assert!(
        creds.cookie.contains("__Secure-3PAPISID=fake3p"),
        "{}",
        creds.cookie
    );
    assert!(creds.cookie.contains("SID=fake_sid"), "{}", creds.cookie);
    assert!(!creds.cookie.contains("NID"), "{}", creds.cookie);
}

#[test]
fn cookies_txt_with_spaces_instead_of_tabs_is_accepted() {
    let spaced = JAR.replace('\t', "   ");
    assert_signs_in(&spaced);
}

#[test]
fn cookies_txt_expired_auth_cookie_gets_a_specific_message() {
    let jar = "# Netscape HTTP Cookie File\n\
        .youtube.com\tTRUE\t/\tTRUE\t1000\tSAPISID\told\n\
        .youtube.com\tTRUE\t/\tTRUE\t1000\t__Secure-3PAPISID\told\n\
        .youtube.com\tTRUE\t/\tTRUE\t4102444800\tSID\tfake_sid\n";
    let msg = netscape_cookies_to_header_at(jar, 2_000_000_000)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("expired"), "{msg}");
    assert!(!msg.contains("fake_sid") && !msg.contains("old"), "{msg}");
}

#[test]
fn cookies_txt_google_com_fallback_supplies_missing_auth_cookie() {
    let jar = "# Netscape HTTP Cookie File\n\
        .youtube.com\tTRUE\t/\tTRUE\t4102444800\tSID\tfake_sid\n\
        .google.com\tTRUE\t/\tTRUE\t4102444800\t__Secure-3PAPISID\tfake3p\n\
        .google.com\tTRUE\t/\tTRUE\t4102444800\tNID\tnoise\n";
    let header = netscape_cookies_to_header_at(jar, 1_700_000_000).expect("fallback");
    assert!(
        header.contains("__Secure-3PAPISID=fake3p") && !header.contains("NID"),
        "{header}"
    );
}

#[test]
fn cookies_txt_with_no_youtube_cookies_is_rejected_clearly() {
    let jar = "# Netscape HTTP Cookie File\n.example.com\tTRUE\t/\tFALSE\t0\tfoo\tbar\n";
    let msg = netscape_cookies_to_header_at(jar, 1)
        .unwrap_err()
        .to_string();
    assert!(msg.contains("youtube.com"), "{msg}");
}
