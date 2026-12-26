//! What the panel asks the store's worker to read: previews and thumbnails,
//! one at a time.

use super::content_reader::{Look, LookAsk, LookRead};
use super::look_worker::Looks;
use super::store_worker::StoreWorker;
use super::test_captures::{NOW, bitmap, folder, items, of, recording, take, text};
use super::watch_host::HexboardSide;
use crate::config::scratch::ScratchDirectory;
use crate::platform::{ClipboardFormat, ComApartment};
use crate::ui::BoardPreview;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[test]
fn the_panel_s_reads_come_one_at_a_time_and_use_no_item() {
    let _apartment = ComApartment::enter_multithreaded();
    let scratch = ScratchDirectory::new("store_looks");
    let folder = folder(&scratch);
    let mut keeper = recording(&folder);
    take(&mut keeper, text("a\nb"), NOW);
    take(&mut keeper, of(&[(ClipboardFormat::DibV5, &bitmap(90, 30, [10, 20, 30, 255]))]), NOW + 1);
    let ids: Vec<u64> = items(&keeper).iter().map(|item| item.id).collect();
    let [image, copied] = ids[..] else { panic!("two are kept") };
    let (notify, signals) = channel();
    let mut side = HexboardSide::default();
    assert!(side.open_store(Instant::now(), || StoreWorker::spawn(move || keeper, move || {
        let _ = notify.send(());
    })));
    // Until `count` looks came: the reading and the making each signal.
    let answered = |side: &mut HexboardSide, count: usize| {
        while side.board.looks.len() < count {
            signals.recv_timeout(Duration::from_secs(30)).expect("the workers answer");
            side.take_news(Instant::now());
        }
        std::mem::take(&mut side.board.looks)
    };

    let store = side.store.as_mut().expect("runs");
    store.look(LookAsk::Preview { id: copied, well: (30, 30) });
    store.look(LookAsk::Preview { id: image, well: (30, 30) });
    store.look(LookAsk::Thumbs { epoch: 4, ids: vec![image, copied], sides: (38, 22) });
    assert!(store.looks.awaits_thumbs());
    let looks = answered(&mut side, 2);
    let [Look::Preview { id, preview, image: None }, Look::Thumbs { epoch: 4, thumbs }] = &looks[..] else { panic!("the first of each asked for") };
    assert_eq!((*id, preview), (copied, &BoardPreview::Text { start: "a\nb".to_owned(), lines: 2 }));
    let sizes: Vec<_> = thumbs.iter().map(|(id, image)| (*id, image.as_ref().map(|image| (image.width(), image.height())))).collect();
    assert_eq!(sizes, [(image, Some((38, 22))), (copied, None)]);

    let store = side.store.as_mut().expect("runs");
    assert!(!store.looks.awaits_thumbs());
    store.look(LookAsk::Preview { id: image, well: (30, 30) });
    let looks = answered(&mut side, 1);
    let [Look::Preview { preview: BoardPreview::Image, image: Some(shown), .. }] = &looks[..] else { panic!("the image") };
    assert_eq!((shown.width(), shown.height()), (30, 10));
    let model = side.model.as_ref().expect("read");
    assert_eq!(model.listed.items().iter().map(|item| item.id).collect::<Vec<_>>(), [image, copied], "a look is no use");
}

#[test]
fn a_pick_waits_for_no_picture_being_made() {
    let _apartment = ComApartment::enter_multithreaded();
    let scratch = ScratchDirectory::new("store_pick_past_look");
    let mut keeper = recording(&folder(&scratch));
    take(&mut keeper, text("a"), NOW);
    let id = items(&keeper)[0].id;
    let (notify, signals) = channel();
    let mut store = StoreWorker::spawn(move || keeper, move || {
        let _ = notify.send(());
    })
    .expect("starts");
    let (gate, held) = channel::<()>();
    let held = Mutex::new(held);
    let making = move |read: LookRead| {
        let _ = held.lock().unwrap().recv();
        read.made()
    };
    store.looks = Looks::new(Arc::new(|| {}), Arc::new(making));
    store.look(LookAsk::Preview { id, well: (30, 30) });
    store.look(LookAsk::Thumbs { epoch: 1, ids: vec![id], sides: (38, 22) });
    assert!(store.unseal(7, id, false, Instant::now() + Duration::from_secs(60)));
    let unsealed = loop {
        signals.recv_timeout(Duration::from_secs(30)).expect("the worker answers");
        let news = store.news();
        assert!(news.looks.is_empty(), "the picture is still being made");
        if let Some(unsealed) = news.unsealed {
            break unsealed;
        }
    };
    assert!(unsealed.0 == 7 && unsealed.1.is_ok());
    drop(gate);
}
