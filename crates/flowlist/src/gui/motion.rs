//! Spring motion for surfaces that move under the pointer.
//!
//! Cards and reordered rows are laid out where they belong, then drawn from
//! their old place with a damped spring so layout changes glide instead of
//! jumping. The spring follows the same feel as the smooth card motion in
//! Quiet: stiffness 420, damping 31, sub-stepped so long frames stay stable.
//! System Reduce Motion puts everything straight where it goes.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Instant;

use gpui::{
    AnyElement, App, Bounds, Element, ElementId, GlobalElementId, InspectorElementId, IntoElement,
    LayoutId, Pixels, Window, point, px,
};

const STIFFNESS: f32 = 420.0;
const DAMPING: f32 = 31.0;
const MAX_STEP: f32 = 0.032;

/// A damped spring for one or more axes.
#[derive(Clone, Copy, Debug)]
pub struct Spring<const N: usize> {
    pub p: [f32; N],
    pub v: [f32; N],
    target: [f32; N],
    remainder: [f32; N],
}

impl<const N: usize> Spring<N> {
    pub fn new(position: [f32; N]) -> Self {
        Self {
            p: position,
            v: [0.0; N],
            target: position,
            remainder: [0.0; N],
        }
    }

    /// Step the spring by `dt` seconds. Returns true while it is still moving.
    pub fn step(&mut self, dt: f32) -> bool {
        if self.p == self.target && self.v == [0.0; N] {
            self.remainder = [0.0; N];
            return false;
        }
        if dt <= 0.0 {
            return true;
        }
        let dt = dt.min(MAX_STEP);
        let mut moving = false;
        for index in 0..N {
            if self.p[index] == self.target[index] && self.v[index] == 0.0 {
                self.remainder[index] = 0.0;
                continue;
            }
            // Integrate relative to the target. At deep positions an absolute
            // float increment can vanish, leaving the spring asking for frames
            // forever; keeping the remainder avoids that.
            let mut distance = (self.p[index] - self.target[index]) + self.remainder[index];
            for _ in 0..4 {
                self.v[index] += (-STIFFNESS * distance - DAMPING * self.v[index]) * dt / 4.0;
                distance += self.v[index] * dt / 4.0;
            }
            self.p[index] = self.target[index] + distance;
            self.remainder[index] = distance - (self.p[index] - self.target[index]);
            if distance.abs() < 0.05 && self.v[index].abs() < 0.1 {
                self.p[index] = self.target[index];
                self.v[index] = 0.0;
                self.remainder[index] = 0.0;
            } else {
                moving = true;
            }
        }
        moving
    }

    pub fn at_target(&self) -> bool {
        self.p == self.target && self.v == [0.0; N]
    }
}

#[derive(Clone, Copy)]
struct CardMotion {
    spring: Spring<2>,
    last_layout: [f32; 2],
    last_step: Instant,
    moving: bool,
}

/// Per-element spring offsets, shared between the app and painted rows/cards.
#[derive(Default)]
pub struct MotionState {
    cards: HashMap<String, CardMotion>,
    landing: Option<(String, [f32; 2])>,
}

impl MotionState {
    pub fn retain(&mut self, keep: impl Fn(&str) -> bool) {
        self.cards.retain(|key, _| keep(key));
        if let Some((key, _)) = &self.landing
            && !keep(key)
        {
            self.landing = None;
        }
    }

    /// Start a dropped card from the lifted ghost's top-left window point.
    pub fn seed_landing(&mut self, key: String, at: [f32; 2]) {
        self.landing = Some((key, at));
    }

    pub fn is_animating(&self) -> bool {
        self.cards.values().any(|motion| motion.moving)
    }

    pub fn offsets(&self) -> HashMap<String, [f32; 2]> {
        self.cards
            .iter()
            .filter(|(_, motion)| !motion.spring.at_target())
            .map(|(key, motion)| (key.clone(), motion.spring.p))
            .collect()
    }
}

pub type SharedMotion = Rc<RefCell<MotionState>>;

/// A wrapper that gives its child a spring offset whenever its layout moves.
/// The child still reserves its final layout space; only its drawn position
/// (and hitboxes) glide from the previous place to the new one.
pub struct SpringOffset {
    key: String,
    state: SharedMotion,
    child: AnyElement,
}

impl SpringOffset {
    pub fn new(key: impl Into<String>, state: SharedMotion, child: AnyElement) -> Self {
        Self {
            key: key.into(),
            state,
            child,
        }
    }
}

impl Element for SpringOffset {
    type RequestLayoutState = ();
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        None
    }

    fn source_location(&self) -> Option<&'static core::panic::Location<'static>> {
        None
    }

    fn request_layout(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        window: &mut Window,
        cx: &mut App,
    ) -> (LayoutId, Self::RequestLayoutState) {
        (self.child.request_layout(window, cx), ())
    }

    fn prepaint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        window: &mut Window,
        cx: &mut App,
    ) -> Self::PrepaintState {
        // Scroll offsets are part of `bounds.origin`. Subtract the current
        // ancestor offset so scrolling does not look like a layout move; only
        // an actual change of place starts a spring. Landing seeds arrive in
        // window coordinates and are converted against the final bounds below.
        let origin_offset = window.element_offset();
        let final_pos = [
            f32::from(bounds.origin.x - origin_offset.x),
            f32::from(bounds.origin.y - origin_offset.y),
        ];
        let absolute_origin = [f32::from(bounds.origin.x), f32::from(bounds.origin.y)];
        let now = Instant::now();
        let reduce = reduce_motion();
        let offset = {
            let mut state = self.state.borrow_mut();
            let landing = match &state.landing {
                Some((key, at)) if key == &self.key => Some(*at),
                _ => None,
            };
            if landing.is_some() {
                state.landing = None;
            }
            if reduce {
                state.cards.remove(&self.key);
                [0.0, 0.0]
            } else {
                let landing = landing;
                let mut motion = state.cards.remove(&self.key).unwrap_or(CardMotion {
                    spring: Spring::new([0.0, 0.0]),
                    last_layout: final_pos,
                    last_step: now,
                    moving: false,
                });
                let mut changed = false;
                if motion.last_layout != final_pos {
                    motion.spring.p[0] += motion.last_layout[0] - final_pos[0];
                    motion.spring.p[1] += motion.last_layout[1] - final_pos[1];
                    motion.last_layout = final_pos;
                    changed = true;
                }
                if let Some(at) = landing {
                    motion.spring.p = [at[0] - absolute_origin[0], at[1] - absolute_origin[1]];
                    motion.spring.v = [0.0, 0.0];
                    motion.last_layout = final_pos;
                    changed = true;
                }
                let dt = if changed {
                    motion.last_step = now;
                    0.0
                } else {
                    let dt = now
                        .duration_since(motion.last_step)
                        .as_secs_f32()
                        .min(MAX_STEP);
                    motion.last_step = now;
                    dt
                };
                let was_moving = motion.moving;
                let moving = motion.spring.step(dt);
                let offset = motion.spring.p;
                motion.moving = moving;
                if moving || was_moving {
                    // One settling frame after the last step keeps the test
                    // state and any dependent paint in sync with the rest pose.
                    window.request_animation_frame();
                }
                state.cards.insert(self.key.clone(), motion);
                offset
            }
        };
        let offset = point(px(offset[0]), px(offset[1]));
        window.with_element_offset(offset, |window| {
            let _ = self.child.prepaint(window, cx);
        });
        ()
    }

    fn paint(
        &mut self,
        _id: Option<&GlobalElementId>,
        _inspector_id: Option<&InspectorElementId>,
        _bounds: Bounds<Pixels>,
        _request_layout: &mut Self::RequestLayoutState,
        _prepaint: &mut Self::PrepaintState,
        window: &mut Window,
        cx: &mut App,
    ) {
        self.child.paint(window, cx);
    }
}

impl IntoElement for SpringOffset {
    type Element = Self;

    fn into_element(self) -> Self::Element {
        self
    }
}

/// Whether the system asks for reduced motion. Linux has no single switch, so
/// it stays false there.
pub fn reduce_motion() -> bool {
    #[cfg(target_os = "macos")]
    unsafe {
        use objc::runtime::{BOOL, Class, NO, Object};
        use objc::{msg_send, sel, sel_impl};
        let Some(class) = Class::get("NSWorkspace") else {
            return false;
        };
        let workspace: *mut Object = msg_send![class, sharedWorkspace];
        if workspace.is_null() {
            return false;
        }
        let reduce: BOOL = msg_send![workspace, accessibilityDisplayShouldReduceMotion];
        reduce != NO
    }
    #[cfg(not(target_os = "macos"))]
    {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::Spring;

    #[test]
    fn spring_settles_without_stalling() {
        let mut spring = Spring::new([0.0, 0.0]);
        spring.p = [-620.0, 47.0];
        let mut frames = 0;
        while spring.step(1.0 / 120.0) {
            frames += 1;
            assert!(frames < 240, "spring did not settle");
        }
        assert_eq!(spring.p, [0.0, 0.0]);
        assert!(frames > 12, "spring jumped straight to its place");
    }

    #[test]
    fn zero_dt_keeps_moving() {
        let mut spring = Spring::new([0.0, 0.0]);
        spring.p = [10.0, 0.0];
        assert!(spring.step(0.0));
        assert_eq!(spring.p, [10.0, 0.0]);
    }
}
