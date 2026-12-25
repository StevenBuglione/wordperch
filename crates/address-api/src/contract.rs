use std::path::Path;

use crate::{Addresses, Phase, Place, Reach, Refusal};

fn place(folder: &Path, own: Option<&str>) -> Place {
    Place {
        folder: folder.join("address"),
        key_file: folder.join("key.tink"),
        own_address: own.map(str::to_owned),
    }
}

pub fn without_a_place_there_is_nothing_to_turn_on<T: Addresses>() {
    let address = T::open(None);
    assert!(!address.status().available);
    assert_eq!(address.turn(Some(Reach::Private)), Err(Refusal::Unavailable));
}

pub fn an_address_the_person_already_has_is_never_replaced<T: Addresses>(folder: &Path) {
    let own = "https://books.example.com";
    let address = T::open(Some(place(folder, Some(own))));
    for reach in [Some(Reach::Private), Some(Reach::Public)] {
        assert_eq!(address.turn(reach), Err(Refusal::AddressExists));
    }
    let status = address.status();
    assert_eq!(status.own_address.as_deref(), Some(own));
    assert_eq!((status.reach, status.phase), (None, Phase::Off));
    assert!(!folder.join("address").join(crate::KEPT_FILE).exists());
}

pub fn a_choice_outlives_the_server<T: Addresses>(folder: &Path) -> Result<(), Refusal> {
    let wanted = folder.join("address").join(crate::WANTED_FILE);
    let on = T::open(Some(place(folder, None)));
    assert_eq!(on.status().reach, None);
    let status = on.turn(Some(Reach::Private))?;
    assert_eq!((status.reach, status.phase), (Some(Reach::Private), Phase::Starting));
    assert!(wanted.exists());
    let again = T::open(Some(place(folder, None)));
    assert_eq!(again.status().reach, Some(Reach::Private));
    let off = again.turn(None)?;
    assert_eq!((off.reach, off.phase, off.origin), (None, Phase::Off, None));
    assert!(!wanted.exists());
    assert_eq!(T::open(Some(place(folder, None))).status().reach, None);
    Ok(())
}

#[macro_export]
macro_rules! address_contract {
    ($address:ty, $folder:expr) => {
        #[test]
        fn without_a_place_there_is_nothing_to_turn_on() {
            $crate::contract::without_a_place_there_is_nothing_to_turn_on::<$address>();
        }

        #[test]
        fn an_address_the_person_already_has_is_never_replaced() {
            let folder = $folder;
            $crate::contract::an_address_the_person_already_has_is_never_replaced::<$address>(folder.path());
        }

        #[test]
        fn a_choice_outlives_the_server() {
            let folder = $folder;
            $crate::contract::a_choice_outlives_the_server::<$address>(folder.path()).unwrap();
        }
    };
}
