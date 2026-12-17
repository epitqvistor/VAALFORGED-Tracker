//! `http://art.localhost/<key>`: pictures and fonts from the player's own client.

use crate::Shared;
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{Manager, UriSchemeContext, UriSchemeResponder, Wry};

pub fn answer(ctx: UriSchemeContext<'_, Wry>, request: Request<Vec<u8>>, responder: UriSchemeResponder) {
    let app = ctx.app_handle().clone();
    let key = decode(request.uri().path().trim_start_matches('/'));
    // Making a picture takes a moment, and the window must not wait for it.
    std::thread::spawn(move || {
        let art = app.state::<Shared>().art();
        let response = match art.and_then(|a| a.get(&key)) {
            Some((bytes, mime)) => Response::builder()
                .header(header::CONTENT_TYPE, mime)
                .header(header::ACCESS_CONTROL_ALLOW_ORIGIN, "*") // fonts are refused without it
                .header(header::CACHE_CONTROL, "max-age=86400")
                .body(bytes),
            None => Response::builder().status(StatusCode::NOT_FOUND).header(header::CACHE_CONTROL, "no-store").body(Vec::new()),
        };
        if let Ok(response) = response {
            responder.respond(response);
        }
    });
}

/// Undoes `%20` and its like.
fn decode(path: &str) -> String {
    let mut out = Vec::with_capacity(path.len());
    let mut bytes = path.as_bytes().iter();
    while let Some(&b) = bytes.next() {
        let rest = bytes.as_slice();
        match rest
            .get(..2)
            .filter(|_| b == b'%')
            .and_then(|h| std::str::from_utf8(h).ok())
            .and_then(|h| u8::from_str_radix(h, 16).ok())
        {
            Some(code) => {
                out.push(code);
                bytes.nth(1);
            }
            None => out.push(b),
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

#[cfg(test)]
mod tests {
    use super::decode;

    #[test]
    fn percent_signs() {
        assert_eq!(decode("icon/Art/Maven%27s%20Orb.dds"), "icon/Art/Maven's Orb.dds");
        assert_eq!(decode("100%"), "100%");
        assert_eq!(decode("%zz%C5%81"), "%zzŁ");
    }
}
