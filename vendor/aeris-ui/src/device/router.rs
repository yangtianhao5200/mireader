//! Navigation within one firmware page, with delegation to the platform page stack.

use core::ptr::{addr_of_mut, null_mut};

use canopus_target_private::*;

use super::{
    anim, dialog, font, header,
    lv::{self, Obj},
    page,
};
use crate::{
    geometry::{DisplayProfile, Viewport},
    route_motion::{
        body_offsets, header_ease, opacity, title_offsets, EdgeSwipe, FULL, HEADER_TRANSITION_MS,
        TITLE_TRAVEL,
    },
    Apx,
};

const FRAME_MS: u32 = 16;
const PRESS_LOCK: u32 = 1 << 13;
const PRESSED: u32 = 1;
const PRESSING: u32 = 2;
const PRESS_LOST: u32 = 3;
const RELEASED: u32 = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteMode {
    System,
    Custom(SwipeBack),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SwipeBack {
    Interactive,
    OnRelease,
}

/// All layers have viewport-relative coordinates. Use `root` for backdrop
/// capture and mount transient overlays under `overlay`.
#[derive(Clone, Copy)]
pub struct RouteLayers {
    pub root: Obj,
    pub body: Obj,
    pub header: Obj,
    pub overlay: Obj,
}

/// A page description. The mount callback owns cleanup of any application
/// state it allocated on failure. The router cleans up the LVGL layers.
#[derive(Clone, Copy)]
pub struct Route {
    pub id: u16,
    pub mount: unsafe fn(RouteLayers) -> Result<Option<header::RouteTitle>, i32>,
    pub pause: fn(RouteLayers),
    pub resume: fn(RouteLayers),
    pub destroy: fn(RouteLayers),
}

/// The host calls `pause`, `resume` and `destroy` from its page lifecycle.
/// A successful system request is in flight until the host pauses or destroys
/// this router. A negative return code leaves the current router active.
#[derive(Clone, Copy)]
pub struct SystemRoutes {
    pub context: Obj,
    pub push: unsafe fn(Obj, u16) -> i32,
    pub pop: unsafe fn(Obj) -> i32,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RouteError {
    Inactive,
    Busy,
    StackFull,
    NoMemory,
    SystemUnavailable,
    Mount(i32),
    System(i32),
}

#[derive(Clone, Copy)]
struct Mounted {
    route: Route,
    layers: RouteLayers,
    title: Option<header::RouteTitle>,
    swipe: Option<SwipeBack>,
}

enum Command {
    Push(Route, RouteMode),
    Pop,
}

#[derive(Clone, Copy)]
struct Animation {
    started: u32,
    duration: u32,
    from: i32,
    to: i32,
    resume: bool,
}

enum SystemRequest {
    Push(u16),
    Pop,
}

/// A fixed-capacity stack for one system page. Capacity includes the root
/// route. Use separate storage for each simultaneously mounted system page.
///
/// Keep the router at a stable address from `mount` to `destroy`. All
/// methods and app callbacks run on the LVGL UI thread. Lifecycle callbacks
/// must return before requesting another operation on the same router.
pub struct Router<const N: usize> {
    owner: *mut Self,
    root: Obj,
    body: Obj,
    headers: Obj,
    overlays: Obj,
    shield: Obj,
    edge: Obj,
    viewport: Viewport,
    stack: [Option<Mounted>; N],
    len: usize,
    system: Option<SystemRoutes>,
    paused: bool,
    system_pending: bool,
    command: Option<Command>,
    swipe: Option<EdgeSwipe>,
    last_edge: Option<u32>,
    animation: Option<Animation>,
    progress: i32,
    pair_visible: bool,
    timer: Timer,
    error: Option<RouteError>,
}

impl<const N: usize> Router<N> {
    pub const fn new() -> Self {
        Self {
            owner: null_mut(),
            root: null_mut(),
            body: null_mut(),
            headers: null_mut(),
            overlays: null_mut(),
            shield: null_mut(),
            edge: null_mut(),
            viewport: Viewport::BAND_10_PRO,
            stack: [None; N],
            len: 0,
            system: None,
            paused: true,
            system_pending: false,
            command: None,
            swipe: None,
            last_edge: None,
            animation: None,
            progress: FULL,
            pair_visible: false,
            timer: Timer::EMPTY,
            error: None,
        }
    }

    /// Mounts the root route and starts accepting input.
    ///
    /// # Safety
    /// The owner must point to an initialized router in stable storage. The
    /// parent must be live. Destroy the router before deleting the parent
    /// or releasing the router's storage.
    pub unsafe fn mount(
        owner: *mut Self,
        parent: Obj,
        viewport: Viewport,
        root: Route,
        system: Option<SystemRoutes>,
    ) -> Result<(), RouteError> {
        let router = unsafe { owner.as_mut() }.ok_or(RouteError::Inactive)?;
        unsafe { router.mount_in(owner, parent, viewport, root, system) }
    }

    unsafe fn mount_in(
        &mut self,
        owner: *mut Self,
        parent: Obj,
        viewport: Viewport,
        root: Route,
        system: Option<SystemRoutes>,
    ) -> Result<(), RouteError> {
        if self.len != 0 {
            return Err(RouteError::Busy);
        }
        if N == 0 {
            return Err(RouteError::StackFull);
        }
        if parent.is_null() {
            return Err(RouteError::Inactive);
        }
        self.root = unsafe { page::screen_in(parent, viewport) };
        if self.root.is_null() {
            return Err(RouteError::NoMemory);
        }
        self.owner = owner;
        self.viewport = viewport;
        let result = self
            .mount_layers()
            .and_then(|()| self.mount_page(root, None));
        match result {
            Ok(mounted) => {
                self.stack[0] = Some(mounted);
                self.len = 1;
                self.system = system;
                self.resume();
                Ok(())
            }
            Err(error) => {
                unsafe { lvx_object_delete(self.root) };
                *self = Self::new();
                Err(error)
            }
        }
    }

    /// Schedules navigation after the current LVGL event. Check
    /// `take_error` for failures reported by the mount or system callback.
    pub fn push(&mut self, route: Route, mode: RouteMode) -> Result<(), RouteError> {
        if self.paused {
            return Err(RouteError::Inactive);
        }
        if dialog::busy() {
            return Err(RouteError::Busy);
        }
        match mode {
            RouteMode::System if self.system.is_none() => {
                return Err(RouteError::SystemUnavailable)
            }
            RouteMode::Custom(_) if self.len == N => return Err(RouteError::StackFull),
            _ => {}
        }
        self.queue(Command::Push(route, mode))
    }

    /// Dismisses a modal first, then pops a local route or delegates to the host.
    pub fn pop(&mut self) -> Result<(), RouteError> {
        if !self.paused && self.len == 1 && self.system.is_none() && !dialog::busy() {
            return Err(RouteError::SystemUnavailable);
        }
        self.queue(Command::Pop)
    }

    pub fn root(&self) -> Obj {
        self.root
    }

    pub fn take_error(&mut self) -> Option<RouteError> {
        self.error.take()
    }

    /// Handles a completed firmware back notification. A true result tells
    /// the host to consume the notification. LVGL owns any in-progress edge
    /// gesture and may already have queued or completed its return.
    pub fn system_back(&mut self) -> bool {
        if self.paused {
            return false;
        }
        let recent_edge = self
            .last_edge
            .is_some_and(|last| anim::now_ms().wrapping_sub(last) <= HEADER_TRANSITION_MS);
        if recent_edge
            || self.swipe.is_some()
            || self.command.is_some()
            || self.animation.is_some()
            || self.system_pending
        {
            return true;
        }
        if self.len < 2 && !dialog::busy() {
            return false;
        }
        let _ = self.pop();
        true
    }

    /// Stops scheduled work and settles the visible route before suspension.
    pub fn pause(&mut self) {
        if self.paused {
            return;
        }
        self.paused = true;
        self.command = None;
        self.system_pending = false;
        self.swipe = None;
        self.last_edge = None;
        self.timer.stop();
        let animation = self.animation.take();
        if self.pair_visible {
            self.finish(animation.map_or(FULL, |motion| motion.to), false);
        }
        if animation.is_none_or(|motion| !motion.resume) {
            self.pause_top();
        }
        self.update_input();
    }

    pub fn resume(&mut self) {
        if self.len != 0 && self.paused {
            self.paused = false;
            let active = self.top();
            (active.route.resume)(active.layers);
            self.update_input();
        }
    }

    /// Releases all mounted views and the router root.
    pub fn destroy(&mut self) {
        if self.root.is_null() {
            return;
        }
        self.pause();
        for page in self.stack[..self.len]
            .iter_mut()
            .rev()
            .filter_map(Option::take)
        {
            (page.route.destroy)(page.layers);
        }
        unsafe { lvx_object_delete(self.root) };
        *self = Self::new();
    }

    fn mount_layers(&mut self) -> Result<(), RouteError> {
        let bounds = self.viewport.bounds();
        let slab =
            |root| unsafe { font::clip(root, bounds.w, bounds.h, 0) }.ok_or(RouteError::NoMemory);
        self.body = slab(self.root)?;
        self.headers = slab(self.root)?;
        self.shield = slab(self.root)?;

        // Reserve a thin strip of the body, below the header's action targets.
        let edge_x = if self.viewport == DisplayProfile::REDMI_WATCH.viewport {
            self.viewport.apx(Apx::new(1))
        } else {
            0
        };
        let top = header::height_in(self.viewport).min(bounds.h - 1);
        // MiReader local patch: 8 apx (~50 px on Band 10 Pro) keeps the
        // interactive back gesture discoverable without reserving most of
        // the screen width. Upstream uses a nearly unhittable 3 apx strip.
        let width = self
            .viewport
            .apx(Apx::new(8))
            .clamp(1, (bounds.w - edge_x).max(1));
        self.edge = unsafe { font::clip(self.root, width, bounds.h - top, 0) }
            .ok_or(RouteError::NoMemory)?;
        self.overlays = slab(self.root)?;
        let owner = self.owner.cast();
        unsafe {
            lv::inspect_name(self.root, c"AerisUI.Router");
            lv::inspect_name(self.shield, c"AerisUI.RouteShield");
            lv::inspect_name(self.edge, c"AerisUI.RouteEdge");
            lvx_object_align(self.edge, 1, edge_x, top);
            lvx_object_add_flag(self.shield, lv::CLICKABLE);
            lvx_object_add_flag(self.edge, lv::CLICKABLE | PRESS_LOCK);
            lvx_set_hidden(self.shield, 1);
            lvx_set_hidden(self.edge, 1);
            for code in [PRESSED, PRESSING, PRESS_LOST, RELEASED] {
                lvx_event_add(self.edge, Self::edge_event, code, owner);
            }
        }
        Ok(())
    }

    fn mount_page(&self, route: Route, swipe: Option<SwipeBack>) -> Result<Mounted, RouteError> {
        let bounds = self.viewport.bounds();
        let mut layers = RouteLayers {
            root: self.root,
            body: null_mut(),
            header: null_mut(),
            overlay: null_mut(),
        };
        let result = (|| {
            for (layer, parent) in [
                (&mut layers.body, self.body),
                (&mut layers.header, self.headers),
                (&mut layers.overlay, self.overlays),
            ] {
                *layer = unsafe { font::clip(parent, bounds.w, bounds.h, 0) }
                    .ok_or(RouteError::NoMemory)?;
                if swipe.is_some() {
                    unsafe { lvx_set_hidden(*layer, 1) };
                }
            }
            // A solid body lets pages use transparent scroll and content surfaces.
            lv::style(
                layers.body,
                lv::BG_COLOR,
                crate::theme::Color::Background.resolve(),
            );
            lv::style(layers.body, lv::BG_OPA, 255);
            unsafe { (route.mount)(layers) }.map_err(RouteError::Mount)
        })();
        match result {
            Ok(title) => Ok(Mounted {
                route,
                layers,
                title,
                swipe,
            }),
            Err(error) => {
                delete_layers(layers);
                Err(error)
            }
        }
    }

    fn queue(&mut self, command: Command) -> Result<(), RouteError> {
        if self.paused {
            return Err(RouteError::Inactive);
        }
        if self.system_pending
            || self.command.is_some()
            || self.animation.is_some()
            || self.swipe.is_some()
        {
            return Err(RouteError::Busy);
        }
        self.ensure_timer()?;
        self.command = Some(command);
        self.update_input();
        Ok(())
    }

    fn ensure_timer(&mut self) -> Result<(), RouteError> {
        let owner = self.owner;
        let node = unsafe { addr_of_mut!((*owner).timer) };
        self.timer.start(node, owner.cast(), Self::tick)
    }

    unsafe fn tick(owner: Obj) {
        let owner = owner.cast::<Self>();
        let request = unsafe { &mut *owner }.advance();
        if let Some((system, request)) = request {
            // Firmware is allowed to dispatch lifecycle callbacks synchronously.
            let result = unsafe {
                match request {
                    SystemRequest::Push(id) => (system.push)(system.context, id),
                    SystemRequest::Pop => (system.pop)(system.context),
                }
            };
            if result < 0 {
                let router = unsafe { &mut *owner };
                router.error = Some(RouteError::System(result));
                router.system_pending = false;
                router.update_input();
            }
        }
    }

    fn advance(&mut self) -> Option<(SystemRoutes, SystemRequest)> {
        if let Some(command) = self.command.take() {
            match command {
                Command::Push(route, RouteMode::System) => {
                    return self.system_request(SystemRequest::Push(route.id));
                }
                Command::Push(route, RouteMode::Custom(swipe)) => {
                    match self.mount_page(route, Some(swipe)) {
                        Ok(next) => {
                            self.pause_top();
                            self.stack[self.len] = Some(next);
                            self.len += 1;
                            self.show_pair(0);
                            self.animate_to(FULL, true);
                        }
                        Err(error) => self.error = Some(error),
                    }
                }
                Command::Pop if dialog::route_back() => {}
                Command::Pop if self.len > 1 => {
                    self.show_pair(FULL);
                    self.animate_to(0, true);
                }
                Command::Pop => return self.system_request(SystemRequest::Pop),
            }
        } else if let Some(animation) = self.animation {
            let elapsed = anim::now_ms().wrapping_sub(animation.started);
            let eased = header_ease(elapsed, animation.duration);
            if eased == FULL {
                self.finish(animation.to, animation.resume);
            } else {
                self.paint(animation.from + (animation.to - animation.from) * eased / FULL);
            }
        }
        if self.animation.is_none() {
            self.timer.stop();
        }
        self.update_input();
        None
    }

    fn system_request(&mut self, request: SystemRequest) -> Option<(SystemRoutes, SystemRequest)> {
        self.timer.stop();
        self.system_pending = self.system.is_some();
        self.update_input();
        self.system.map(|system| (system, request))
    }

    fn top(&self) -> Mounted {
        self.stack[self.len - 1].unwrap()
    }

    fn pause_top(&self) {
        // Release feedback may still target the just-clicked navigation control.
        unsafe { anim::settle() };
        let active = self.top();
        (active.route.pause)(active.layers);
    }

    fn pair(&self) -> [Mounted; 2] {
        [self.stack[self.len - 2].unwrap(), self.top()]
    }

    fn show_pair(&mut self, progress: i32) {
        self.paint(progress);
        self.pair_visible = true;
        for page in self.pair() {
            unsafe {
                lvx_set_hidden(page.layers.body, 0);
                lvx_set_hidden(page.layers.header, 0);
                lvx_set_hidden(page.layers.overlay, 1);
            }
        }
    }

    fn paint(&mut self, progress: i32) {
        self.progress = progress;
        let offsets = body_offsets(progress, self.viewport.bounds().w);
        let titles = title_offsets(progress, -TITLE_TRAVEL);
        let amounts = [FULL - progress, progress];
        for (index, page) in self.pair().into_iter().enumerate() {
            unsafe { lvx_object_align(page.layers.body, 1, offsets[index], 0) };
            lv::style(
                page.layers.header,
                lv::OPA,
                u32::from(opacity(amounts[index])),
            );
            if let Some(title) = page.title {
                title.translate(titles[index]);
            }
        }
    }

    fn animate_to(&mut self, to: i32, resume: bool) {
        if to == 0 {
            self.pause_top();
        }
        let duration = HEADER_TRANSITION_MS * self.progress.abs_diff(to) / FULL as u32;
        #[cfg(target_os = "emscripten")]
        let duration = if unsafe { gallery_prefers_reduced_motion() } {
            0
        } else {
            duration
        };
        if duration == 0 {
            self.finish(to, resume);
        } else {
            self.animation = Some(Animation {
                started: anim::now_ms(),
                duration,
                from: self.progress,
                to,
                resume,
            });
        }
        self.update_input();
    }

    fn finish(&mut self, to: i32, resume: bool) {
        self.paint(to);
        self.animation = None;
        self.pair_visible = false;
        if to == 0 {
            self.len -= 1;
            let removed = self.stack[self.len].take().unwrap();
            (removed.route.destroy)(removed.layers);
            delete_layers(removed.layers);
        } else {
            let previous = self.stack[self.len - 2].unwrap();
            unsafe {
                lvx_set_hidden(previous.layers.body, 1);
                lvx_set_hidden(previous.layers.header, 1);
            }
        }
        let active = self.top();
        unsafe { lvx_set_hidden(active.layers.overlay, 0) };
        if resume {
            (active.route.resume)(active.layers);
        }
        self.progress = FULL;
    }

    fn update_input(&self) {
        // Keep the edge target in place until release during a live drag.
        let busy = self.paused
            || self.animation.is_some()
            || self.command.is_some()
            || self.system_pending;
        unsafe {
            lvx_set_hidden(self.shield, u32::from(!busy && self.swipe.is_none()));
            lvx_set_hidden(self.edge, u32::from(busy || self.len < 2));
        }
    }

    extern "C" fn edge_event(event: Obj) {
        let owner = unsafe { lvx_event_get_user_data(event) } as *mut Self;
        unsafe { &mut *owner }.handle_edge(event);
    }

    fn handle_edge(&mut self, event: Obj) {
        match unsafe { lvx_event_get_code(event) } {
            PRESSED
                if !self.paused
                    && self.animation.is_none()
                    && self.command.is_none()
                    && !self.system_pending
                    && self.len > 1
                    && !dialog::busy() =>
            {
                self.swipe = lv::touch_point(event).map(EdgeSwipe::new);
                self.update_input();
            }
            PRESSING | RELEASED | PRESS_LOST if self.swipe.is_some() => {
                self.update_swipe(event);
            }
            _ => {}
        }
    }

    fn update_swipe(&mut self, event: Obj) {
        let code = unsafe { lvx_event_get_code(event) };
        let width = self.viewport.bounds().w;
        let mut swipe = self.swipe.unwrap();
        if code != PRESS_LOST {
            if let Some(point) = lv::touch_point(event) {
                swipe.update(point, self.viewport.apx(Apx::new(1)).max(1));
            }
        }
        let follows = self.top().swipe == Some(SwipeBack::Interactive);
        #[cfg(target_os = "emscripten")]
        let follows = follows && !unsafe { gallery_prefers_reduced_motion() };
        let progress = swipe.progress(width);
        if follows && progress != self.progress {
            if !self.pair_visible {
                self.show_pair(progress);
            } else {
                self.paint(progress);
            }
        }
        if code == PRESSING {
            self.swipe = Some(swipe);
            return;
        }

        self.swipe = None;
        self.last_edge = Some(anim::now_ms());
        let commit = code == RELEASED && swipe.commits(width);
        if commit || self.progress != FULL {
            if let Err(error) = self.ensure_timer() {
                self.error = Some(error);
                if self.pair_visible {
                    self.finish(FULL, false);
                }
            } else {
                if !follows {
                    self.show_pair(FULL);
                }
                self.animate_to(if commit { 0 } else { FULL }, commit);
                if self.animation.is_none() {
                    self.timer.stop();
                }
            }
        } else if self.pair_visible {
            // A drag may have moved away and then returned to its origin.
            self.finish(FULL, false);
        }
        self.update_input();
    }
}

impl<const N: usize> Default for Router<N> {
    fn default() -> Self {
        Self::new()
    }
}

fn delete_layers(layers: RouteLayers) {
    for object in [layers.overlay, layers.header, layers.body] {
        if !object.is_null() {
            unsafe { lvx_object_delete(object) };
        }
    }
}

// The supported firmware timers do not share a user-data getter. Index live
// timer callbacks by LVGL timer handle with links in the caller-owned routers.
struct Timer {
    next: *mut Timer,
    handle: Obj,
    owner: Obj,
    callback: unsafe fn(Obj),
}

static mut TIMERS: *mut Timer = null_mut();

impl Timer {
    const EMPTY: Self = Self {
        next: null_mut(),
        handle: null_mut(),
        owner: null_mut(),
        callback: |_| {},
    };

    fn start(
        &mut self,
        node: *mut Self,
        owner: Obj,
        callback: unsafe fn(Obj),
    ) -> Result<(), RouteError> {
        if self.handle.is_null() {
            let handle = unsafe { lvx_timer_create(dispatch_timer, FRAME_MS, null_mut()) };
            if handle.is_null() {
                return Err(RouteError::NoMemory);
            }
            unsafe {
                *self = Self {
                    next: TIMERS,
                    handle,
                    owner,
                    callback,
                };
                TIMERS = node;
            }
        }
        Ok(())
    }

    fn stop(&mut self) {
        if self.handle.is_null() {
            return;
        }
        let this = core::ptr::from_mut(self);
        let mut link = addr_of_mut!(TIMERS);
        unsafe {
            while !(*link).is_null() && *link != this {
                link = addr_of_mut!((**link).next);
            }
            if *link == this {
                *link = self.next;
            }
            lvx_timer_delete(self.handle);
        }
        *self = Self::EMPTY;
    }
}

extern "C" fn dispatch_timer(handle: Obj) {
    let mut timer = unsafe { TIMERS };
    while !timer.is_null() {
        let entry = unsafe { &*timer };
        if entry.handle == handle {
            let (callback, owner) = (entry.callback, entry.owner);
            unsafe { callback(owner) };
            return;
        }
        timer = entry.next;
    }
}

#[cfg(all(
    not(target_arch = "wasm32"),
    any(feature = "band-10-pro", feature = "band-11"),
    not(feature = "redmi-watch-6")
))]
pub mod firmware_back {
    //! Adapter for the exact Xiaomi system-back callback documented by Canopus.

    use canopus_target_private::{firmware_page_descriptor, TARGET_ID};

    pub type Callback = extern "C" fn(*mut firmware_page_descriptor, *const u8) -> i32;

    fn completion_phase() -> Option<u16> {
        match TARGET_ID {
            "xiaomi-band-10-pro-3.101.043" => Some(0x4a),
            "xiaomi-band-11-4.100.155" | "xiaomi-band-11-4.100.179" => Some(0x48),
            _ => None,
        }
    }

    /// Sets the callback on a descriptor before registering it with firmware.
    ///
    /// # Safety
    /// The pointer must refer to a writable descriptor for the current firmware.
    pub unsafe fn install(page: *mut firmware_page_descriptor, callback: Callback) {
        if completion_phase().is_some() {
            unsafe { (*page).extension_callback_104 = callback as *const () as _ };
        }
    }

    /// Checks the completion phase of a borrowed firmware event.
    ///
    /// # Safety
    /// A non-null payload must be borrowed from the installed callback.
    pub unsafe fn completed(payload: *const u8) -> bool {
        completion_phase().is_some_and(|phase| {
            !payload.is_null()
                && u16::from_le(unsafe { payload.add(8).cast::<u16>().read_unaligned() }) == phase
        })
    }
}
