//! Figures for the storage page, and giving space back.

mod common;

use common::*;
use md_store::*;

#[test]
fn an_empty_store_holds_nothing() {
    let f = Fixture::new();
    assert_eq!(f.store.holdings().unwrap(), Holdings::default());
    let (free, total) = f.store.disk_space().unwrap();
    assert!(free > 0 && free < total);
}

#[test]
fn deleted_pages_go_back_to_the_disk_and_the_rest_stays() {
    let f = Fixture::new();
    let (kept, _) = f.meeting(1);
    let (gone, _) = f.meeting(1);
    let size = || f.store.sizes().unwrap().database;
    let picture = png(8, 8, &vec![7; 3 << 20]);
    f.store.add_note_picture(&gone.id, &picture).unwrap();
    f.store.delete_meeting(&gone.id).unwrap();
    let before = size();
    assert!(before > 3 << 20);

    f.store.compact().unwrap();
    let after = size();
    assert!(after < before - (2 << 20), "{before} {after}");
    let f = f.reopen();
    assert_eq!(f.store.meeting(&kept.id).unwrap().title, kept.title);
    assert_eq!(f.count("SELECT count(*) FROM meetings"), 1);
}
