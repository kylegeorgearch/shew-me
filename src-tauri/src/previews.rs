//! Serves pictures of designs to the interface, as `preview:` addresses.
//!
//! The address is the design's path, percent-encoded. The query says which size
//! to draw, and changes with the file, so a picture can be kept until then.

use std::path::Path;

use percent_encoding::percent_decode_str;
use shew_library::{Library, picture};
use tauri::http::{Request, Response, StatusCode, header};
use tauri::{Manager, Runtime, UriSchemeContext, UriSchemeResponder};

pub const SCHEME: &str = "preview";

/// Sharp enough for the details pane on a high-resolution screen.
const LARGE_SIDE: u32 = 900;

pub fn respond<R: Runtime>(
    context: UriSchemeContext<'_, R>,
    request: Request<Vec<u8>>,
    responder: UriSchemeResponder,
) {
    let app = context.app_handle().clone();
    // Drawing takes too long for the thread this is called on.
    tauri::async_runtime::spawn_blocking(move || {
        let address = request.uri().path().trim_start_matches('/');
        let is_large = request
            .uri()
            .query()
            .is_some_and(|query| query.split('&').any(|part| part == "size=large"));
        let png = percent_decode_str(address)
            .decode_utf8()
            .ok()
            .and_then(|path| {
                let library = app.state::<Library>();
                let path = Path::new(path.as_ref());
                let png = if is_large {
                    picture(path, LARGE_SIDE)
                } else {
                    library.thumbnail(path)
                };
                png.ok().flatten()
            });
        responder.respond(response(png));
    });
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
