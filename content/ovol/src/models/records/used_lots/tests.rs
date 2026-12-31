use super::*;

#[test]
fn the_lot_turns_every_ten_days_and_comes_around() {
    let u = UsedLots { days_per_lot: 10, cars: Vec::new(), lots: vec![Vec::new(); 60] };
    assert_eq!([0, 9, 10, 599, 600].map(|d| u.lot_of(d)), [0, 0, 1, 59, 0].map(Some));
    assert_eq!([0, 1, 9, 10].map(|d| u.days_left(d)), [10, 9, 1, 10]);
    assert_eq!(UsedLots::default().lot_of(5), None);
}
