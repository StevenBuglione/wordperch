mod collecting;
mod covers;
mod facts;
mod fetched_covers;
mod filing;
mod finding;
mod groups;
mod letters;
pub(in crate::api) mod linked;
mod older;
mod printed;
mod refused;
mod signed_out;
pub(in crate::api) mod stocked;
mod whole_covers;

use super::rank::{first_max, most};
use super::*;

#[test]
fn finds_the_missing_volumes() {
    let owned = |n: &[f64]| n.iter().map(|n| Some(*n)).collect::<Vec<_>>();
    assert_eq!(missing(&owned(&[1.0, 2.0, 4.0, 5.0]), Some(6)), [3, 6]);
    assert_eq!(missing(&owned(&[1.0, 2.5, 4.0]), None), [2, 3]);
    assert_eq!(missing(&owned(&[0.0, 1.0]), None), Vec::<i64>::new());
    assert_eq!(missing(&owned(&[1.0, 1999.0]), None), Vec::<i64>::new());
    assert_eq!(missing(&owned(&[1.0, 200.0]), None), Vec::<i64>::new());
    assert_eq!(missing(&[None], Some(3)), Vec::<i64>::new());
    assert_eq!(missing(&owned(&[2.0]), Some(1001)), [1]);
}

#[test]
fn ties_keep_the_first_order() {
    assert_eq!(most(["b", "a", "a", "b"]), Some("b"));
    assert_eq!(first_max([(1, 3), (2, 5), (3, 5)], |p| p.1), Some((2, 5)));
    assert_eq!(int("+42"), Some(42));
    assert_eq!(int("2147483648"), None);
    assert_eq!(int("4 2"), None);
    assert_eq!(int("٤٢"), Some(42));
    assert!(provider_id("2"));
    assert!(!provider_id("a\u{1}b"));
    assert!(!provider_id(&"x".repeat(276)));
}
