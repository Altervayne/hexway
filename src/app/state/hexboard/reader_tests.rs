//! Reading a capture: the kind and key each set of formats gives, and what is
//! kept of an image and of files.

use super::copy_reader::{is_colour, read_copy};
use super::test_captures::{NOW, bitmap, html, of, text, wide};
use crate::config::StoredFormat;
use crate::config::scratch::ScratchDirectory;
use crate::hexboard::{Kind, drop_files};
use crate::platform::ClipboardFormat::{Dib, DibV5, Files, Html, Png, Rtf, Text};
use crate::platform::{Capture, ComApartment, ImagePixels, decode_capture_whole, encode_image};

fn kind_and_key(capture: Capture) -> (Kind, [u8; 32]) {
    let copy = read_copy(capture.formats, u64::MAX).expect("kept");
    (copy.kind, copy.key)
}

fn formats(capture: Capture) -> Vec<StoredFormat> {
    read_copy(capture.formats, u64::MAX).expect("kept").into_item(None, NOW).expect("made").formats
}

#[test]
fn every_way_of_writing_a_colour_hexway_reads_is_a_colour_and_words_are_not() {
    for colour in [
        "#fc8",
        "#F28C28",
        "#F28C28FF",
        "rgb(242, 140, 40)",
        "rgba(242 140 40 / 50%)",
        "hsl(30, 88%, 55%)",
        "hsv(30, 83%, 95%)",
        "cmyk(0%, 42%, 83%, 5%)",
    ] {
        assert!(is_colour(colour), "{colour}");
        assert_eq!(kind_and_key(text(&format!(" {colour}\r\n"))).0, Kind::Colour, "{colour}");
    }
    for words in ["#", "#F28C2", "orange", "rgb", "rgb(300, 0, 0)", "#F28C28 and more", "42"] {
        assert_eq!(kind_and_key(text(words)).0, Kind::Text, "{words}");
    }
}

#[test]
fn a_link_from_html_is_the_same_item_as_its_plain_address() {
    let address = "https://a.example/page";
    let markup = html(&format!("<a href=\"{address}\">A page</a>"));
    let linked = || of(&[(Text, &wide(address)), (Html, &markup)]);
    assert_eq!(kind_and_key(linked()), kind_and_key(text(address)));
    assert!(matches!(&formats(linked())[..], [StoredFormat::Text(_), StoredFormat::Html { .. }]));
}

#[test]
fn rich_text_keeps_its_whole_document_and_is_keyed_by_the_copied_part() {
    let markup = html("<b>x</b>");
    let rich = || of(&[(Text, &wide("x")), (Html, &markup), (Rtf, b"{\\rtf1 x}")]);
    let copy = read_copy(rich().formats, u64::MAX).unwrap().into_item(Some(r"C:\Apps\Word.exe"), NOW).unwrap();
    assert_eq!((copy.item.kind, copy.item.head.as_str(), copy.item.source.as_deref()), (Kind::Rich, "x", Some("Word.exe")));
    let [StoredFormat::Text(_), StoredFormat::Html { document, fragment }, StoredFormat::Rtf(rtf)] = &copy.formats[..]
    else {
        panic!("{:?}", copy.formats);
    };
    assert_eq!((&document[fragment.clone()], document.starts_with("<html>")), ("<b>x</b>", true));
    assert_eq!(copy.item.bytes, (1 + document.len() + rtf.len()) as u64);
    let without_rtf = of(&[(Text, &wide("x")), (Html, &markup)]);
    assert_eq!(kind_and_key(rich()), kind_and_key(without_rtf));
    assert_ne!(kind_and_key(rich()).1, kind_and_key(text("x")).1);
}

#[test]
fn markup_that_does_not_read_leaves_the_text_and_an_empty_copy_leaves_nothing() {
    for markup in [&b"no header"[..], &html(" ")] {
        assert_eq!(kind_and_key(of(&[(Text, &wide("x")), (Html, markup)])), kind_and_key(text("x")));
    }
    for empty in
        [text(" \r\n"), of(&[]), of(&[(Rtf, b"{}")]), of(&[(Files, b"short")]), of(&[(Png, b"no png")]), of(&[(Dib, b"no")])]
    {
        assert!(read_copy(empty.formats, u64::MAX).is_none());
    }
}

#[test]
fn one_opaque_picture_is_one_item_whichever_format_brings_it() {
    let _apartment = ComApartment::enter_multithreaded();
    let raw = bitmap(300, 100, [40, 140, 242, 255]);
    let pixels = ImagePixels::new(300, 100, [40, 140, 242, 255].repeat(300 * 100)).unwrap();
    let png = encode_image(&pixels).unwrap();
    let key = kind_and_key(of(&[(Png, &png)]));
    assert_eq!(key.0, Kind::Image);
    assert_eq!(kind_and_key(of(&[(DibV5, &raw)])), key);
    let address = of(&[(Text, &wide("https://a.example/b.png")), (Html, &html("<img src=x>")), (DibV5, &raw)]);
    let copy = read_copy(address.formats, u64::MAX).unwrap().into_item(None, NOW).unwrap();
    assert_eq!((copy.item.key, copy.item.dimensions, copy.item.head.as_str()), (key.1, Some((300, 100)), ""));
    let [StoredFormat::Png(kept)] = &copy.formats[..] else { panic!("the picture alone: {:?}", copy.formats) };
    assert_eq!(copy.item.bytes, kept.len() as u64);
    let small = decode_capture_whole(&copy.thumbnail.expect("made")).unwrap();
    assert_eq!((small.width(), small.height()), (128, 43));
}

#[test]
fn a_see_through_bitmap_is_the_same_item_once_its_png_is_copied_back() {
    let _apartment = ComApartment::enter_multithreaded();
    let raw = bitmap(5, 3, [201, 77, 13, 90]);
    let [StoredFormat::Png(png)] = &formats(of(&[(DibV5, &raw)]))[..] else { panic!("a picture") };
    assert_eq!(kind_and_key(of(&[(Png, png)])), kind_and_key(of(&[(DibV5, &raw)])));
}

#[test]
fn copied_files_keep_their_paths_and_what_they_are_and_a_share_is_not_asked() {
    let scratch = ScratchDirectory::new("reader_files");
    let file = scratch.write("a.txt", b"12345");
    let share = r"\\hexway-no-such-host\share\b.txt";
    let paths = [file.to_str().unwrap(), scratch.path.to_str().unwrap(), share];
    let block = drop_files::build(&paths.map(|path| path.encode_utf16().collect())).unwrap();
    let copy = read_copy(of(&[(Files, &block)]).formats, u64::MAX).unwrap().into_item(None, NOW).unwrap();
    assert_eq!((copy.item.kind, copy.item.names[0].as_str(), copy.item.names[2].as_str()), (Kind::Files, "a.txt", "b.txt"));
    let [StoredFormat::Files(files)] = &copy.formats[..] else { panic!("files") };
    let facts: Vec<(bool, u64)> = files.iter().map(|file| (file.directory, file.bytes)).collect();
    assert_eq!(facts, [(false, 5), (true, 0), (false, 0)]);
    assert!(files.iter().zip(paths).all(|(file, path)| String::from_utf16_lossy(&file.path) == path));
}
