#[cfg(not(target_arch = "wasm32"))]
pub mod contract;
mod failure;
mod library;
pub mod service;
#[cfg(not(target_arch = "wasm32"))]
pub mod test_host;

#[doc(hidden)]
#[expect(
    clippy::mem_forget,
    clippy::same_length_and_capacity,
    reason = "wit-bindgen generates this code"
)]
pub mod bindings {
    wit_bindgen::generate!({
        world: "library-people-plugin",
        path: "wit",
        pub_export_macro: true,
        export_macro_name: "export_library",
        default_bindings_module: "wordperch_plugin_library::bindings",
        additional_derives: [PartialEq],
    });
}

pub use bindings::exports::wordperch::plugin::library_people::PersonDetail;
pub use failure::Failure;
pub use library::{Library, Page};
#[cfg(not(target_arch = "wasm32"))]
pub use wordperch_plugin::manifest;

pub use bindings::wordperch::plugin::library_types::{
    AgeLimit, BookListing, BookRef, Capability, CatalogPage, Change, ChangePage, ContentReceipt, CoverImage,
    LibraryCollection, LibraryInstallation, LibrarySection, LinkedAccount, ListItem, Person, ProgressLocator,
    ReadingList, SeriesDescription, SeriesFilter, SeriesListing, SeriesPage, SeriesRef,
};

#[macro_export]
macro_rules! export {
    ($library:ty) => {
        #[doc(hidden)]
        struct __WordPerchExports;

        impl $crate::__private::Exports for __WordPerchExports {
            type Library = $library;
        }

        #[cfg(target_arch = "wasm32")]
        $crate::bindings::export_library!(__WordPerchExports with_types_in $crate::bindings);

        #[cfg(not(target_arch = "wasm32"))]
        const _: fn() = $crate::__private::checked::<__WordPerchExports>;
    };
}

#[doc(hidden)]
pub mod __private {
    pub use crate::library::{Exports, checked};
}
