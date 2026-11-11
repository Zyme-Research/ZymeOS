use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::PathBuf;
use std::time::Instant;

use image::{GrayImage, Luma, Rgba, RgbaImage};
use sha2::{Digest, Sha256};

use crate::model::hex;
use crate::{Error, FLOOR, Matte, Model, Weights, bounds, bounds_at, cut, cut_at, edged, fetch};

fn scratch(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("zyme-matte-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("scratch folder");
    dir
}

/// Serves `body` once, over plain HTTP on localhost, and returns its URL.
fn serve_once(body: Vec<u8>) -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let port = listener.local_addr().expect("its address").port();
    std::thread::spawn(move || {
        let Ok((mut stream, _)) = listener.accept() else { return };
        let mut request = [0; 1024];
        let _ = stream.read(&mut request);
        let head = format!("HTTP/1.1 200 OK\r\nContent-Length: {}\r\nConnection: close\r\n\r\n", body.len());
        let _ = stream.write_all(head.as_bytes());
        let _ = stream.write_all(&body);
    });
    format!("http://127.0.0.1:{port}/weights.onnx")
}

fn weights_for(body: &[u8], url: String) -> Weights {
    Weights { name: "test".to_owned(), url, sha256: hex(&Sha256::digest(body)), bytes: body.len() as u64 }
}

/// A port nothing listens on: offline, as far as the fetch can tell.
fn nowhere() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").expect("a local port");
    let port = listener.local_addr().expect("its address").port();
    drop(listener);
    format!("http://127.0.0.1:{port}/weights.onnx")
}

#[test]
fn downloads_once_with_a_notice_then_reuses_the_cache_offline() {
    let dir = scratch("once");
    let body = b"pretend weights".to_vec();
    let weights = weights_for(&body, serve_once(body.clone()));
    let mut noticed = None;
    let path = fetch(&weights, &dir, |line| noticed = Some(line.to_owned())).expect("downloaded");
    assert_eq!(std::fs::read(&path).expect("the weights"), body);
    assert!(noticed.expect("a notice").contains("Downloading the test cutout model"));
    // Offline now: the cached, verified file is used, with no notice.
    let offline = Weights { url: nowhere(), ..weights };
    let again = fetch(&offline, &dir, |_| panic!("no second download")).expect("from the cache");
    assert_eq!(again, path);
    // Nothing else left in the folder: no part-file.
    assert_eq!(std::fs::read_dir(&dir).expect("the cache").count(), 1);
}

#[test]
fn offline_with_no_cache_is_a_readable_error() {
    let dir = scratch("offline");
    let weights = Weights { name: "test".to_owned(), url: nowhere(), sha256: "00".repeat(32), bytes: 10 };
    let error = fetch(&weights, &dir, |_| {}).expect_err("nothing to fetch from");
    assert!(matches!(error, Error::Download { .. }), "{error:?}");
    let message = error.to_string();
    assert!(message.contains("isn't downloaded yet") && message.contains("Connect to the internet"), "{message}");
}

#[test]
fn a_download_that_doesnt_match_its_checksum_is_not_kept() {
    let dir = scratch("checksum");
    let mut weights = weights_for(b"the real weights", String::new());
    weights.url = serve_once(b"something else!!".to_vec());
    let error = fetch(&weights, &dir, |_| {}).expect_err("the wrong file");
    assert!(matches!(error, Error::Checksum { .. }), "{error:?}");
    assert_eq!(std::fs::read_dir(&dir).expect("the cache").count(), 0, "nothing kept");
}

#[test]
fn a_damaged_cache_is_downloaded_again() {
    let dir = scratch("damaged");
    let body = b"pretend weights".to_vec();
    let weights = weights_for(&body, serve_once(body.clone()));
    std::fs::write(dir.join("test.onnx"), b"truncat").expect("a damaged file");
    let path = fetch(&weights, &dir, |_| {}).expect("downloaded again");
    assert_eq!(std::fs::read(path).expect("the weights"), body);
}

#[test]
fn the_mask_becomes_alpha_and_the_cutout_is_trimmed_to_it() {
    let mut image = RgbaImage::from_pixel(10, 8, Rgba([200, 100, 50, 255]));
    image.put_pixel(4, 3, Rgba([1, 2, 3, 128]));
    let mut mask = GrayImage::new(10, 8);
    for (x, y) in [(3, 2), (4, 3), (6, 5)] {
        mask.put_pixel(x, y, Luma([255]));
    }
    // Haze under the floor doesn't widen the trim, but keeps its alpha.
    mask.put_pixel(0, 0, Luma([FLOOR - 1]));
    mask.put_pixel(5, 4, Luma([FLOOR - 1]));
    assert_eq!(bounds(&mask), Some((3, 2, 4, 4)));

    let full = cut(&image, &mask, false).expect("a cut-out");
    assert_eq!(full.dimensions(), (10, 8));
    assert_eq!(full.get_pixel(0, 0).0, [200, 100, 50, FLOOR - 1]);
    assert_eq!(full.get_pixel(1, 1).0[3], 0);
    assert_eq!(full.get_pixel(4, 3).0, [1, 2, 3, 128], "its own alpha times the mask's");

    let trimmed = cut(&image, &mask, true).expect("a cut-out");
    assert_eq!(trimmed.dimensions(), (4, 4));
    assert_eq!(trimmed.get_pixel(0, 0).0, [200, 100, 50, 255]);
    assert_eq!(trimmed.get_pixel(2, 2).0[3], FLOOR - 1);
}

#[test]
fn a_cutout_at_an_edge_drops_what_is_under_it() {
    let image = RgbaImage::from_pixel(10, 8, Rgba([200, 100, 50, 255]));
    let mut mask = GrayImage::new(10, 8);
    for (x, y) in [(3, 2), (6, 5)] {
        mask.put_pixel(x, y, Luma([255]));
    }
    mask.put_pixel(4, 3, Luma([100]));
    mask.put_pixel(0, 0, Luma([FLOOR - 1]));
    mask.put_pixel(8, 7, Luma([FLOOR]));

    // Edge 0 is `cut` exactly, trimmed or not: the haze kept faint.
    for trim in [false, true] {
        assert_eq!(cut_at(&image, &mask, trim, 0), cut(&image, &mask, trim));
    }
    assert_eq!(cut_at(&image, &mask, false, 0).expect("a cut-out").get_pixel(0, 0).0[3], FLOOR - 1);
    // Under the floor, the haze under the edge goes but the trim stays at the floor.
    assert_eq!(cut_at(&image, &mask, true, 4).map(|out| out.dimensions()), Some((6, 6)));
    // At the floor: the haze is dropped, the trim `cut`'s.
    let at_floor = cut_at(&image, &mask, false, FLOOR).expect("a cut-out");
    assert_eq!(at_floor.get_pixel(0, 0).0[3], 0);
    assert_eq!(at_floor.get_pixel(8, 7).0[3], FLOOR);
    assert_eq!(cut_at(&image, &mask, true, FLOOR).map(|out| out.dimensions()), Some((6, 6)));
    // Higher: the 100 is dropped and the trim tightens to the two 255s.
    let tight = cut_at(&image, &mask, true, 101).expect("a cut-out");
    assert_eq!(tight.dimensions(), (4, 4));
    assert_eq!(tight.get_pixel(0, 0).0, [200, 100, 50, 255]);
    assert_eq!(tight.get_pixel(1, 1).0[3], 0, "the 100 under the edge");
    assert_eq!(cut_at(&image, &mask, true, 100).expect("a cut-out").get_pixel(1, 1).0[3], 100);
    assert_eq!(edged(&mask, 101).get_pixel(4, 3).0[0], 0);
    assert_eq!(bounds_at(&mask, 101), Some((3, 2, 4, 4)));
    // Over everything: no subject.
    assert_eq!(cut_at(&image, &GrayImage::from_pixel(10, 8, Luma([200])), true, 201), None);
    assert_eq!(cut_at(&image, &GrayImage::new(3, 3), false, FLOOR), None, "sizes must match");
}

#[test]
fn no_subject_trims_to_nothing() {
    let image = RgbaImage::new(4, 4);
    let mask = GrayImage::from_pixel(4, 4, Luma([FLOOR - 1]));
    assert_eq!(bounds(&mask), None);
    assert_eq!(cut(&image, &mask, true), None);
    assert_eq!(cut(&image, &mask, false).map(|out| out.dimensions()), Some((4, 4)));
    assert_eq!(cut(&image, &GrayImage::new(3, 4), false), None, "sizes must match");
}

/// A dark disc on a light ground, `width` × `height`, the disc in the
/// middle third.
fn disc(width: u32, height: u32) -> RgbaImage {
    let (cx, cy, r) = (width as f32 / 2.0, height as f32 / 2.0, width.min(height) as f32 / 4.0);
    RgbaImage::from_fn(width, height, |x, y| {
        let inside = (x as f32 - cx).hypot(y as f32 - cy) < r;
        if inside { Rgba([170, 30, 30, 255]) } else { Rgba([235, 235, 230, 255]) }
    })
}

// Downloads the real weights into the platform cache the first time (4.6 MB),
// so it needs the network once: run with `cargo test -p zyme-matte -- --ignored`.
#[test]
#[ignore = "downloads the model weights on first run"]
fn the_library_masks_a_picture_at_its_own_size() {
    let mut noticed = false;
    let matte = Matte::open(Model::default(), |line| {
        eprintln!("{line}");
        noticed = true;
    })
    .expect("the model");
    eprintln!("downloaded this time: {noticed}");
    let image = disc(480, 360);
    let started = Instant::now();
    let mask = matte.mask(&image).expect("a mask");
    eprintln!("masked 480 × 360 in {:?}", started.elapsed());
    assert_eq!(mask.dimensions(), (480, 360));
    let centre = mask.get_pixel(240, 180).0[0];
    let corner = mask.get_pixel(5, 5).0[0];
    assert!(centre > 200 && corner < 50, "centre {centre}, corner {corner}");
    // A second open reuses the cache: no notice.
    Matte::open(Model::default(), |_| panic!("downloaded twice")).expect("from the cache");
}
