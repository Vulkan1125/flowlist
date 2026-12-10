//! The Nearby map: a MapKit snapshot with Flowlist-drawn pins, plus an
//! offline schematic fallback.
//!
//! MapKit is used only for the base image. Pins are GPUI elements positioned
//! from the snapshot's own coordinate mapping, so selection, counts and the
//! current theme stay under our control.

use std::sync::Arc;

use flowlist_core::ids::TagId;
use flowlist_core::model::tag::Geo;
use gpui::{Image, ImageFormat};

/// Extra area captured around the visible pane so a drag has somewhere to go
/// before the next snapshot lands.
pub(super) const OVERSCAN: f32 = 1.5;

/// Everything that changes the picture. A new key means a new snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MapKey {
    pub center: Geo,
    /// Diameter of the view in kilometres, after auto-fit and zoom.
    pub span_km: f64,
    /// Latitude and longitude deltas for a fitted view. When present this is
    /// the region asked of MapKit, so a fit of places on two continents does
    /// not have to approximate longitude as kilometres.
    pub span_deg: Option<(f64, f64)>,
    pub width: f32,
    pub height: f32,
    pub dark: bool,
    /// Tag ids and coordinates, so adding or moving a place refreshes the pins.
    pub places: u64,
}

impl MapKey {
    fn span_meters(self) -> f64 {
        (self.span_km * 1000.0).max(200.0)
    }
}

#[derive(Clone, Debug)]
pub(super) struct PlacedPin {
    pub tag: TagId,
    pub x: f32,
    pub y: f32,
}

pub(super) struct MapPayload {
    pub bytes: Vec<u8>,
    pub width: f32,
    pub height: f32,
    pub pins: Vec<PlacedPin>,
}

pub(super) struct MapImage {
    pub image: Arc<Image>,
    /// Snapshot size in points, including the overscan margin.
    pub width: f32,
    pub height: f32,
    pub pins: Vec<PlacedPin>,
    pub center: Geo,
    pub span_km: f64,
}

pub(super) struct MapState {
    pub image: Option<Arc<MapImage>>,
    pub key: Option<MapKey>,
    pub pending: Option<MapKey>,
    pub request: u64,
    pub snapshotter: usize,
    pub failed: bool,
    /// Span multiplier: 1 is auto-fit, smaller zooms in, larger zooms out.
    pub zoom: f32,
    /// Dragged position of the overscan image inside the pane.
    pub offset: Option<(f32, f32)>,
    /// Pointer and offset captured when a pan starts.
    pub drag_start: Option<(f32, f32, f32, f32)>,
    /// Recently painted views, so zooming back is instant.
    pub cache: Vec<(MapKey, Arc<MapImage>)>,
    /// A zoom burst holds requests until it settles.
    pub zoom_settle: Option<std::time::Instant>,
    /// Extra area captured around the pane. Grows on a fast network and
    /// shrinks when snapshots take long.
    pub overscan: f32,
    /// Snapshots actually requested, for tests and diagnostics.
    pub requests: u64,
}

impl Default for MapState {
    fn default() -> Self {
        Self {
            image: None,
            key: None,
            pending: None,
            request: 0,
            snapshotter: 0,
            failed: false,
            zoom: 1.0,
            offset: None,
            drag_start: None,
            cache: Vec::new(),
            zoom_settle: None,
            overscan: OVERSCAN,
            requests: 0,
        }
    }
}

/// Ask MapKit for a snapshot. The caller keeps the snapshotter alive (the
/// returned pointer) until the receiver completes, then releases it.
#[cfg(target_os = "macos")]
pub(super) fn start(
    key: MapKey,
    pins: Vec<(TagId, Geo)>,
    overscan: f32,
) -> Option<(usize, futures::channel::oneshot::Receiver<Option<MapPayload>>)> {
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

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Size {
        width: f64,
        height: f64,
    }

    #[repr(C)]
    #[derive(Clone, Copy)]
    struct Point {
        x: f64,
        y: f64,
    }

    let (sender, receiver) = futures::channel::oneshot::channel();
    unsafe {
        let options: *mut Object = msg_send![class!(MKMapSnapshotOptions), new];
        if options.is_null() {
            return None;
        }
        // Build the region from clamped degree deltas. MapKit throws on a
        // region wider than the world, which a fit of places on two
        // continents can produce.
        let (latitude_delta, longitude_delta) = match key.span_deg {
            Some((lat, lon)) => (lat * overscan as f64, lon * overscan as f64),
            None => {
                let meters = key.span_meters() * overscan as f64;
                (
                    meters / 111_320.0,
                    meters / (111_320.0 * key.center.lat.to_radians().cos().abs().max(0.03)),
                )
            }
        };
        let (latitude, latitude_delta) = safe_latitude(key.center.lat, latitude_delta);
        let longitude = ((key.center.lon + 180.0).rem_euclid(360.0)) - 180.0;
        let region = Region {
            center: Coordinate {
                latitude,
                longitude,
            },
            span: Span {
                latitude_delta,
                longitude_delta: longitude_delta.clamp(0.0005, 340.0),
            },
        };
        let _: () = msg_send![options, setRegion: region];
        let _: () = msg_send![
            options,
            setSize: Size {
                width: (key.width * overscan) as f64,
                height: (key.height * overscan) as f64,
            }
        ];
        // MKMapTypeStandard.
        let _: () = msg_send![options, setMapType: 0usize];
        let _: () = msg_send![options, setShowsBuildings: true];
        // Set the appearance explicitly. MapKit otherwise inherits the
        // process appearance, so a light Flowlist theme on a dark macOS
        // system would still snapshot a dark map.
        let appearance_name: &[u8] = if key.dark {
            b"NSAppearanceNameDarkAqua\0"
        } else {
            b"NSAppearanceNameAqua\0"
        };
        let name: *mut Object = msg_send![
            class!(NSString),
            stringWithUTF8String: appearance_name.as_ptr()
        ];
        if !name.is_null() {
            let appearance: *mut Object =
                msg_send![class!(NSAppearance), appearanceNamed: name];
            if !appearance.is_null() {
                let _: () = msg_send![options, setAppearance: appearance];
            }
        }

        let snapshotter: *mut Object = msg_send![class!(MKMapSnapshotter), alloc];
        let snapshotter: *mut Object = msg_send![snapshotter, initWithOptions: options];
        let _: () = msg_send![options, release];
        if snapshotter.is_null() {
            return None;
        }

        let pins = pins;
        let sender = std::sync::Mutex::new(Some(sender));
        let callback = ConcreteBlock::new(move |snapshot: *mut Object, error: *mut Object| {
            let Some(sender) = sender.lock().ok().and_then(|mut slot| slot.take()) else {
                return;
            };
            if snapshot.is_null() || !error.is_null() {
                let _ = sender.send(None);
                return;
            }
            objc::rc::autoreleasepool(|| unsafe {
                let image: *mut Object = msg_send![snapshot, image];
                if image.is_null() {
                    let _ = sender.send(None);
                    return;
                }
                let tiff: *mut Object = msg_send![image, TIFFRepresentation];
                let bitmap: *mut Object =
                    msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
                if bitmap.is_null() {
                    let _ = sender.send(None);
                    return;
                }
                let properties: *mut Object = msg_send![class!(NSDictionary), dictionary];
                // NSBitmapImageFileTypePNG.
                let png: *mut Object = msg_send![
                    bitmap,
                    representationUsingType: 4usize
                    properties: properties
                ];
                if png.is_null() {
                    let _ = sender.send(None);
                    return;
                }
                let length: usize = msg_send![png, length];
                let bytes: *const u8 = msg_send![png, bytes];
                if bytes.is_null() || length == 0 {
                    let _ = sender.send(None);
                    return;
                }
                let data = std::slice::from_raw_parts(bytes, length).to_vec();
                let mut placed = Vec::with_capacity(pins.len());
                for (tag, geo) in &pins {
                    let point: Point = msg_send![
                        snapshot,
                        pointForCoordinate: Coordinate {
                            latitude: geo.lat,
                            longitude: geo.lon,
                        }
                    ];
                    // MapKit returns image points with the origin at the
                    // bottom-left; GPUI positions from the top-left.
                    placed.push(PlacedPin {
                        tag: tag.clone(),
                        x: point.x as f32,
                        y: ((key.height * overscan) as f64 - point.y) as f32,
                    });
                }
                let _ = sender.send(Some(MapPayload {
                    bytes: data,
                    width: key.width * overscan,
                    height: key.height * overscan,
                    pins: placed,
                }));
            });
        });
        let callback = callback.copy();
        let _: () = msg_send![snapshotter, startWithCompletionHandler: &*callback];
        Some((snapshotter as usize, receiver))
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn start(
    _key: MapKey,
    _pins: Vec<(TagId, Geo)>,
    _overscan: f32,
) -> Option<(usize, futures::channel::oneshot::Receiver<Option<MapPayload>>)> {
    None
}

/// Stop a snapshotter that is no longer wanted. Its completion block still
/// fires with an error and releases the object; do not release it here twice.
#[cfg(target_os = "macos")]
pub(super) fn cancel(snapshotter: usize) {
    if snapshotter == 0 {
        return;
    }
    use objc::runtime::Object;
    use objc::{msg_send, sel, sel_impl};
    unsafe {
        let object = snapshotter as *mut Object;
        let _: () = msg_send![object, cancel];
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn cancel(_snapshotter: usize) {}

#[cfg(target_os = "macos")]
pub(super) fn release(snapshotter: usize) {
    if snapshotter == 0 {
        return;
    }
    use objc::runtime::Object;
    use objc::{msg_send, sel, sel_impl};
    unsafe {
        let object = snapshotter as *mut Object;
        let _: () = msg_send![object, release];
    }
}

#[cfg(not(target_os = "macos"))]
pub(super) fn release(_snapshotter: usize) {}

/// Keep a latitude span inside Mercator's usable range by shifting the centre
/// when a tall fit would otherwise reach past a pole. MapKit throws on such a
/// region, so this is a safety rail, not a cosmetic nudge.
fn safe_latitude(center: f64, delta: f64) -> (f64, f64) {
    let delta = delta.clamp(0.0005, 160.0);
    let half = delta / 2.0;
    (center.clamp(-85.0 + half, 85.0 - half), delta)
}

/// Equirectangular projection for the offline rings: north is up, and the
/// radius maps to half the shorter side.
pub(super) fn project(
    center: Geo,
    place: Geo,
    span_km: f64,
    width: f32,
    height: f32,
) -> (f32, f32) {
    let km_per_degree_lat = 110.57;
    let km_per_degree_lon = 111.32 * center.lat.to_radians().cos().max(0.1);
    let dx = (place.lon - center.lon) * km_per_degree_lon;
    let dy = (place.lat - center.lat) * km_per_degree_lat;
    let scale = (width.min(height) as f64 / span_km.max(0.1)) as f64;
    (
        (width as f64 / 2.0 + dx * scale) as f32,
        (height as f64 / 2.0 - dy * scale) as f32,
    )
}

/// Build a GPUI image from the PNG bytes MapKit sent. Kept here so the async
/// update in the content pane stays small.
pub(super) fn image(bytes: Vec<u8>) -> Image {
    Image::from_bytes(ImageFormat::Png, bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn projection_centres_the_current_location() {
        let center = Geo {
            lat: 47.62,
            lon: -122.33,
        };
        let (x, y) = project(center, center, 10.0, 400.0, 300.0);
        assert!((x - 200.0).abs() < 0.01);
        assert!((y - 150.0).abs() < 0.01);
    }

    #[test]
    fn latitude_spans_never_reach_past_a_pole() {
        let (center, span) = safe_latitude(80.0, 160.0);
        assert_eq!(span, 160.0);
        assert!((center - 5.0).abs() < 1e-9);
        assert!(center - span / 2.0 >= -85.0 - 1e-9);
        assert!(center + span / 2.0 <= 85.0 + 1e-9);

        let (center, span) = safe_latitude(-80.0, 160.0);
        assert!((center + 5.0).abs() < 1e-9);

        let (center, span) = safe_latitude(47.62, 0.02);
        assert_eq!(center, 47.62);
        assert_eq!(span, 0.02);

        let (_, span) = safe_latitude(0.0, 500.0);
        assert_eq!(span, 160.0, "the span is capped before the centre moves");
    }

    #[test]
    fn projection_puts_north_up_and_east_right() {
        let center = Geo {
            lat: 47.62,
            lon: -122.33,
        };
        let north = Geo {
            lat: 47.63,
            lon: -122.33,
        };
        let east = Geo {
            lat: 47.62,
            lon: -122.32,
        };
        let (_, north_y) = project(center, north, 10.0, 400.0, 300.0);
        let (east_x, _) = project(center, east, 10.0, 400.0, 300.0);
        assert!(north_y < 150.0, "north is up");
        assert!(east_x > 200.0, "east is right");
    }
}
