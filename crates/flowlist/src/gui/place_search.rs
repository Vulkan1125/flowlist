//! Place search for Nearby, through MapKit.
//!
//! This is deliberately not location access: the user types a city, address or
//! place and picks a result. No permission prompt, no device location.

use flowlist_core::model::tag::Geo;
use futures::channel::oneshot;

#[derive(Clone, Debug, PartialEq)]
pub(super) struct PlaceResult {
    pub name: String,
    pub subtitle: String,
    pub geo: Geo,
}

/// Search for places. The receiver yields an empty list on failure or when
/// there are no matches.
#[cfg(target_os = "macos")]
pub(super) fn search(
    query: &str,
    center: Option<Geo>,
) -> Option<oneshot::Receiver<Vec<PlaceResult>>> {
    use block::ConcreteBlock;
    use objc::runtime::Object;
    use objc::{class, msg_send, sel, sel_impl};

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Coordinate {
        latitude: f64,
        longitude: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Span {
        latitude_delta: f64,
        longitude_delta: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Region {
        center: Coordinate,
        span: Span,
    }

    #[link(name = "MapKit", kind = "framework")]
    unsafe extern "C" {
        fn MKCoordinateRegionMakeWithDistance(
            center: Coordinate,
            latitudinal_meters: f64,
            longitudinal_meters: f64,
        ) -> Region;
    }

    fn text(object: *mut Object) -> String {
        if object.is_null() {
            return String::new();
        }
        unsafe {
            let utf8: *const i8 = msg_send![object, UTF8String];
            if utf8.is_null() {
                return String::new();
            }
            std::ffi::CStr::from_ptr(utf8)
                .to_string_lossy()
                .into_owned()
        }
    }

    let (sender, receiver) = oneshot::channel();
    unsafe {
        let request: *mut Object = msg_send![class!(MKLocalSearchRequest), new];
        if request.is_null() {
            return None;
        }
        let query = std::ffi::CString::new(query).ok()?;
        let ns_query: *mut Object =
            msg_send![class!(NSString), stringWithUTF8String: query.as_ptr()];
        let _: () = msg_send![request, setNaturalLanguageQuery: ns_query];
        if let Some(center) = center {
            let region = MKCoordinateRegionMakeWithDistance(
                Coordinate {
                    latitude: center.lat,
                    longitude: center.lon,
                },
                100_000.0,
                100_000.0,
            );
            let _: () = msg_send![request, setRegion: region];
        }

        let search: *mut Object = msg_send![class!(MKLocalSearch), alloc];
        let search: *mut Object = msg_send![search, initWithRequest: request];
        let _: () = msg_send![request, release];
        if search.is_null() {
            return None;
        }

        let sender = std::sync::Mutex::new(Some(sender));
        let callback = ConcreteBlock::new(move |response: *mut Object, error: *mut Object| {
            let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) else {
                return;
            };
            if response.is_null() || !error.is_null() {
                let _ = sender.send(Vec::new());
                return;
            }
            objc::rc::autoreleasepool(|| unsafe {
                let items: *mut Object = msg_send![response, mapItems];
                if items.is_null() {
                    let _ = sender.send(Vec::new());
                    return;
                }
                let count: usize = msg_send![items, count];
                let mut results = Vec::new();
                for index in 0..count.min(8) {
                    let item: *mut Object = msg_send![items, objectAtIndex: index];
                    if item.is_null() {
                        continue;
                    }
                    let placemark: *mut Object = msg_send![item, placemark];
                    if placemark.is_null() {
                        continue;
                    }
                    let coordinate: Coordinate = msg_send![placemark, coordinate];
                    let name = text(msg_send![item, name]);
                    let title = text(msg_send![placemark, title]);
                    if name.is_empty() && title.is_empty() {
                        continue;
                    }
                    let subtitle = if title == name { String::new() } else { title };
                    results.push(PlaceResult {
                        name,
                        subtitle,
                        geo: Geo {
                            lat: coordinate.latitude,
                            lon: coordinate.longitude,
                        },
                    });
                }
                let _ = sender.send(results);
            });
        });
        let callback = callback.copy();
        let _: () = msg_send![search, startWithCompletionHandler: &*callback];
        // Keep the search object alive until its block runs; release our
        // reference from the block's thread would be too late. A search is a
        // short-lived object, so one retained reference per request is small.
        let _: () = msg_send![search, retain];
    }
    Some(receiver)
}

#[cfg(not(target_os = "macos"))]
pub(super) fn search(
    _query: &str,
    _center: Option<Geo>,
) -> Option<oneshot::Receiver<Vec<PlaceResult>>> {
    None
}

