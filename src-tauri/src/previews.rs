//! Serves pictures of designs to the interface, as `preview:` addresses.
//!
//! The address is the design's path, percent-encoded. The query says how
//! big to draw it, or "small" for the thumbnail. It changes with the file, so a
//! picture can be kept until then.

use std::path::Path;

use percent_encoding::percent_decode_str;
use shew_library::{Library, picture};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

pub const SCHEME: &str = "preview";

/// Sharp enough for a wide details pane on a high-resolution screen.
const MAX_SIDE: u32 = 2000;

pub fn respond<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    // Drawing takes too long for the thread this is called on.
    tauri::async_runtime::spawn_blocking(move || {
        let address = request.uri().path().trim_start_matches('/');
        let side = request.uri().query().and_then(side);
        let png = percent_decode_str(address)
            .decode_utf8()
            .ok()
            .and_then(|path| {
                let library = app.state::<Library>();
                let path = Path::new(path.as_ref());
                let png = match side {
                    Some(side) => picture(path, side),
                    None => library.thumbnail(path),
                };
                png.ok().flatten()
            });
        responder.respond(response(png));
    });
}

/// How big a picture to draw, or `None` for the thumbnail.
fn side(query: &str) -> Option<u32> {
    let size = query
        .split('&')
        .find_map(|part| part.strip_prefix("size="))?;
    Some(size.parse::<u32>().ok()?.min(MAX_SIDE))
}

fn response(picture: Option<Vec<u8>>) -> Response<Vec<u8>> {
    let (status, body) = match picture {
        Some(png) => (StatusCode::OK, png),
        None => (StatusCode::NOT_FOUND, Vec::new()),
    };
    let mut response = Response::new(body);
    *response.status_mut() = status;
    if status == StatusCode::OK {
        let headers = response.headers_mut();
        let png = header::HeaderValue::from_static("image/png");
        let keep = header::HeaderValue::from_static("max-age=31536000, immutable");
        headers.insert(header::CONTENT_TYPE, png);
        headers.insert(header::CACHE_CONTROL, keep);
    }
    response
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_the_size_from_the_address() {
        assert_eq!(side("size=900&v=1-2-"), Some(900));
        assert_eq!(side("v=size&size=99999"), Some(MAX_SIDE));
        for thumbnail in ["size=small&v=1", "size=-1", "v=1", ""] {
            assert_eq!(side(thumbnail), None, "{thumbnail}");
        }
    }
}
