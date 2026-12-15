//! The Nearby map: a MapKit snapshot with Flowlist-drawn pins, plus an
//! offline schematic fallback.
//!
//! MapKit is used only for the base image. Pins are GPUI elements positioned
//! from the snapshot's own coordinate mapping, so selection, counts and the
//! current theme stay under our control.

use std::io::Read;
use std::sync::Arc;

use flowlist_core::ids::TagId;
use flowlist_core::model::tag::Geo;
use gpui::{Image, ImageFormat};

use super::secrets;

/// Extra area captured around the visible pane so a drag has somewhere to go
/// before the next snapshot lands.
pub(super) const OVERSCAN: f32 = 1.5;

pub(super) use flowlist_core::model::MapProvider as NearbyProvider;

/// Why a snapshot could not be painted. The Nearby view keeps its schematic
/// rings as the fallback and explains the reason quietly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum MapError {
    MissingKey,
    InvalidKey,
    RateLimited,
    Unavailable,
}

pub(super) type MapResult = Result<MapPayload, MapError>;

/// Everything that changes the picture. A new key means a new snapshot.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct MapKey {
    pub provider: NearbyProvider,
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
    pub attribution: &'static str,
}

pub(super) struct MapImage {
    pub image: Arc<Image>,
    /// Snapshot size in points, including the overscan margin.
    pub width: f32,
    pub height: f32,
    pub pins: Vec<PlacedPin>,
    pub center: Geo,
    pub span_km: f64,
    pub attribution: &'static str,
}

pub(super) struct MapState {
    pub image: Option<Arc<MapImage>>,
    pub key: Option<MapKey>,
    pub pending: Option<MapKey>,
    pub request: u64,
    pub snapshotter: usize,
    pub failure: Option<MapError>,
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
            failure: None,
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
fn start_apple(
    key: MapKey,
    pins: Vec<(TagId, Geo)>,
    overscan: f32,
) -> Option<(usize, futures::channel::oneshot::Receiver<MapResult>)> {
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
                let _ = sender.send(Err(MapError::Unavailable));
                return;
            }
            objc::rc::autoreleasepool(|| unsafe {
                let image: *mut Object = msg_send![snapshot, image];
                if image.is_null() {
                    let _ = sender.send(Err(MapError::Unavailable));
                    return;
                }
                let tiff: *mut Object = msg_send![image, TIFFRepresentation];
                let bitmap: *mut Object =
                    msg_send![class!(NSBitmapImageRep), imageRepWithData: tiff];
                if bitmap.is_null() {
                    let _ = sender.send(Err(MapError::Unavailable));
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
                    let _ = sender.send(Err(MapError::Unavailable));
                    return;
                }
                let length: usize = msg_send![png, length];
                let bytes: *const u8 = msg_send![png, bytes];
                if bytes.is_null() || length == 0 {
                    let _ = sender.send(Err(MapError::Unavailable));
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
                let _ = sender.send(Ok(MapPayload {
                    bytes: data,
                    width: key.width * overscan,
                    height: key.height * overscan,
                    pins: placed,
                    attribution: NearbyProvider::Apple.attribution(),
                }));
            });
        });
        let callback = callback.copy();
        let _: () = msg_send![snapshotter, startWithCompletionHandler: &*callback];
        Some((snapshotter as usize, receiver))
    }
}

#[cfg(not(target_os = "macos"))]
fn start_apple(
    _key: MapKey,
    _pins: Vec<(TagId, Geo)>,
    _overscan: f32,
) -> Option<(usize, futures::channel::oneshot::Receiver<MapResult>)> {
    None
}

#[derive(Clone, Copy)]
struct MapBounds {
    west: f64,
    south: f64,
    east: f64,
    north: f64,
}

fn mercator_y(lat: f64) -> f64 {
    let lat = lat.clamp(-85.0, 85.0).to_radians();
    (std::f64::consts::FRAC_PI_4 + lat / 2.0).tan().ln()
}

fn inverse_mercator_y(y: f64) -> f64 {
    (2.0 * y.exp().atan() - std::f64::consts::FRAC_PI_2).to_degrees()
}

fn static_bounds(key: MapKey, overscan: f32, aspect: f32) -> MapBounds {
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
    let (center_lat, latitude_delta) = safe_latitude(key.center.lat, latitude_delta);
    let center_lon = ((key.center.lon + 180.0).rem_euclid(360.0)) - 180.0;
    let half_lat = (latitude_delta * 0.5).max(0.00025);
    let south = (center_lat - half_lat).max(-85.0);
    let north = (center_lat + half_lat).min(85.0);
    let mut span_x = longitude_delta.clamp(0.0005, 340.0).to_radians();
    let mut span_y = (mercator_y(north) - mercator_y(south)).max(1e-9);
    let aspect = aspect.max(0.05) as f64;
    if span_x / span_y > aspect {
        span_y = span_x / aspect;
    } else {
        span_x = span_y * aspect;
    }
    let center_y = mercator_y(center_lat);
    let south = inverse_mercator_y(center_y - span_y / 2.0).max(-85.0);
    let north = inverse_mercator_y(center_y + span_y / 2.0).min(85.0);
    let half_x = (span_x * 0.5).to_degrees();
    MapBounds {
        west: (center_lon - half_x).max(-180.0),
        south,
        east: (center_lon + half_x).min(180.0),
        north,
    }
}

fn project_bounds(bounds: MapBounds, geo: Geo, width: f32, height: f32) -> (f32, f32) {
    let x = (geo.lon - bounds.west) / (bounds.east - bounds.west).max(1e-9);
    let top = mercator_y(bounds.north);
    let bottom = mercator_y(bounds.south);
    let y = (top - mercator_y(geo.lat)) / (top - bottom).max(1e-12);
    ((x * width as f64) as f32, (y * height as f64) as f32)
}

fn encode_query(value: &str) -> String {
    let mut out = String::with_capacity(value.len());
    for byte in value.bytes() {
        if byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_' | b'.' | b'~') {
            out.push(byte as char);
        } else {
            out.push_str(&format!("%{byte:02X}"));
        }
    }
    out
}

fn static_url(
    provider: NearbyProvider,
    bounds: MapBounds,
    width: u32,
    height: u32,
    dark: bool,
    key: &str,
) -> Option<String> {
    let key = encode_query(key);
    match provider {
        NearbyProvider::Apple => None,
        NearbyProvider::MapTiler => Some(format!(
            "https://api.maptiler.com/maps/streets-v4/static/{:.6},{:.6},{:.6},{:.6}/{}x{}.png?key={}",
            bounds.west, bounds.south, bounds.east, bounds.north, width, height, key
        )),
        NearbyProvider::Mapbox => {
            let style = if dark { "dark-v11" } else { "streets-v12" };
            Some(format!(
                "https://api.mapbox.com/styles/v1/mapbox/{style}/static/%5B{:.6},{:.6},{:.6},{:.6}%5D/{}x{}?access_token={}",
                bounds.west, bounds.south, bounds.east, bounds.north, width, height, key
            ))
        }
    }
}

fn static_dimensions(provider: NearbyProvider, width: f32, height: f32, overscan: f32) -> (u32, u32) {
    let max = match provider {
        NearbyProvider::Mapbox => 1280.0,
        _ => 2048.0,
    };
    let mut w = (width * overscan).max(1.0);
    let mut h = (height * overscan).max(1.0);
    let largest = w.max(h);
    if largest > max {
        let scale = max / largest;
        w *= scale;
        h *= scale;
    }
    (w.round().clamp(1.0, max) as u32, h.round().clamp(1.0, max) as u32)
}

fn agent() -> ureq::Agent {
    ureq::AgentBuilder::new()
        .timeout(std::time::Duration::from_secs(10))
        .build()
}

/// Validate a key with a tiny static map request. The error strings never
/// include the key or the request URL.
pub(super) fn validate_key(provider: NearbyProvider, key: &str) -> Result<(), String> {
    if !provider.requires_key() {
        return Ok(());
    }
    let bounds = MapBounds {
        west: -20.0,
        south: -20.0,
        east: 20.0,
        north: 20.0,
    };
    let Some(url) = static_url(provider, bounds, 64, 64, false, key) else {
        return Err("Pick a map provider first.".to_string());
    };
    let result = agent()
        .get(&url)
        .set("User-Agent", "Flowlist (+https://github.com/Vulkan1125/flowlist)")
        .call();
    match result {
        Ok(response)
            if response
                .header("content-type")
                .is_some_and(|value| value.starts_with("image/")) =>
        {
            Ok(())
        }
        Ok(_) => Err("The provider returned an unexpected response.".to_string()),
        Err(ureq::Error::Status(401 | 403, _)) => {
            Err("The provider rejected this key.".to_string())
        }
        Err(ureq::Error::Status(429, _)) => {
            Err("The provider rate-limited this key. Try again shortly.".to_string())
        }
        Err(ureq::Error::Status(code, _)) => {
            Err(format!("The provider returned HTTP {code}."))
        }
        Err(_) => Err("Could not reach the provider. Check the connection.".to_string()),
    }
}

/// Whether a key is present in the device credential store. The key itself is
/// never kept in the library or session.
pub(super) fn key_present(provider: NearbyProvider) -> bool {
    provider.requires_key() && secrets::get(provider.account()).is_some()
}

fn start_static(
    key: MapKey,
    pins: Vec<(TagId, Geo)>,
    overscan: f32,
) -> (usize, futures::channel::oneshot::Receiver<MapResult>) {
    let provider = key.provider;
    let (width, height) = static_dimensions(provider, key.width, key.height, overscan);
    let bounds = static_bounds(key, overscan, width as f32 / height as f32);
    let (sender, receiver) = futures::channel::oneshot::channel();
    std::thread::spawn(move || {
        let Some(secret) = secrets::get(provider.account()) else {
            let _ = sender.send(Err(MapError::MissingKey));
            return;
        };
        let Some(url) = static_url(provider, bounds, width, height, key.dark, &secret) else {
            let _ = sender.send(Err(MapError::Unavailable));
            return;
        };
        let result = match agent()
            .get(&url)
            .set("User-Agent", "Flowlist (+https://github.com/Vulkan1125/flowlist)")
            .call()
        {
            Ok(response)
                if response
                    .header("content-type")
                    .is_some_and(|value| value.starts_with("image/")) =>
            {
                let mut bytes = Vec::new();
                match response.into_reader().read_to_end(&mut bytes) {
                    Ok(_) if !bytes.is_empty() => Ok(bytes),
                    _ => Err(MapError::Unavailable),
                }
            }
            Ok(_) => Err(MapError::Unavailable),
            Err(ureq::Error::Status(401 | 403, _)) => Err(MapError::InvalidKey),
            Err(ureq::Error::Status(429, _)) => Err(MapError::RateLimited),
            Err(_) => Err(MapError::Unavailable),
        };
        let payload = result.map(|bytes| {
            let placed = pins
                .iter()
                .map(|(tag, geo)| {
                    let (x, y) = project_bounds(bounds, *geo, width as f32, height as f32);
                    PlacedPin {
                        tag: tag.clone(),
                        x,
                        y,
                    }
                })
                .collect();
            MapPayload {
                bytes,
                width: width as f32,
                height: height as f32,
                pins: placed,
                attribution: provider.attribution(),
            }
        });
        let _ = sender.send(payload);
    });
    (0, receiver)
}

pub(super) fn start(
    key: MapKey,
    pins: Vec<(TagId, Geo)>,
    overscan: f32,
) -> Option<(usize, futures::channel::oneshot::Receiver<MapResult>)> {
    if key.provider.requires_key() {
        Some(start_static(key, pins, overscan))
    } else {
        start_apple(key, pins, overscan)
    }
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

    fn key(provider: NearbyProvider, span_deg: Option<(f64, f64)>) -> MapKey {
        MapKey {
            provider,
            center: Geo {
                lat: 16.17,
                lon: 80.22,
            },
            span_km: 10.0,
            span_deg,
            width: 600.0,
            height: 400.0,
            dark: false,
            places: 0,
        }
    }

    #[test]
    fn static_bounds_center_and_project_puts_pins_on_the_image() {
        let key = key(NearbyProvider::MapTiler, None);
        let bounds = static_bounds(key, 1.0, 600.0 / 400.0);
        let (x, y) = project_bounds(bounds, key.center, 600.0, 400.0);
        assert!((x - 300.0).abs() < 0.5, "center x was {x}");
        assert!((y - 200.0).abs() < 0.5, "center y was {y}");
        let east = Geo {
            lat: key.center.lat,
            lon: key.center.lon + 0.01,
        };
        let (east_x, east_y) = project_bounds(bounds, east, 600.0, 400.0);
        assert!(east_x > x && (east_y - y).abs() < 0.5);
        assert!(bounds.west < bounds.east && bounds.south < bounds.north);
    }

    #[test]
    fn static_urls_use_bounds_and_respect_dark_style() {
        let bounds = MapBounds {
            west: -10.0,
            south: -5.0,
            east: 10.0,
            north: 5.0,
        };
        let maptiler = static_url(
            NearbyProvider::MapTiler,
            bounds,
            640,
            480,
            true,
            "a b&c",
        )
        .unwrap();
        assert!(maptiler.starts_with("https://api.maptiler.com/maps/streets-v4/static/-10.000000,-5.000000,10.000000,5.000000/640x480.png?key="));
        assert!(maptiler.ends_with("a%20b%26c"));
        let mapbox = static_url(
            NearbyProvider::Mapbox,
            bounds,
            640,
            480,
            true,
            "token",
        )
        .unwrap();
        assert!(mapbox.contains("/styles/v1/mapbox/dark-v11/static/"));
        let daytime = static_url(
            NearbyProvider::Mapbox,
            bounds,
            640,
            480,
            false,
            "token",
        )
        .unwrap();
        assert!(daytime.contains("/styles/v1/mapbox/streets-v12/static/"));
        assert!(static_url(NearbyProvider::Apple, bounds, 640, 480, false, "x").is_none());
    }
}
