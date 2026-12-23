mod audio;
mod burrows;
mod canvas;
mod coats;
mod genes;
mod gfx;
mod guide;
mod land;
mod models;
mod nest;
mod pov;
mod save;
mod scene;
mod shaders;
mod shop;
mod sim;
mod species;
mod stats;
mod temper;
mod ui;

use canvas::Canvas;
use gfx::Gfx;
use macroquad::prelude as mq;
use ui::{App, Pointer};

/// The smallest layout that fits everything, in points.
const MIN_W: f32 = 640.0;
const MIN_H: f32 = 360.0;
/// Where there is space, the panel is drawn this much smaller, which leaves
/// more of the window to the globe.
const ROOMY: f32 = 1.25;

fn main() {
    #[cfg(target_arch = "wasm32")]
    let size: Option<String> = None;
    #[cfg(not(target_arch = "wasm32"))]
    let size = arg("--size");
    let (w, h) = size.and_then(|s| s.split_once('x').map(|(a, b)| (a.parse().unwrap(), b.parse().unwrap()))).unwrap_or((1280, 720));
    let conf = mq::Conf {
        window_title: "Krillarium".into(),
        window_width: w,
        window_height: h,
        high_dpi: true,
        sample_count: 4,
        ..Default::default()
    };
    macroquad::Window::from_config(conf, run());
}

#[cfg(not(target_arch = "wasm32"))]
fn arg(name: &str) -> Option<String> {
    let args: Vec<String> = std::env::args().collect();
    args.iter().position(|a| a == name).and_then(|i| args.get(i + 1)).cloned()
}

/// Everything needed to put a frame on the screen.
struct Screen {
    gfx: Gfx,
    plain: mq::Font,
    bold: mq::Font,
    cv: Canvas,
    pace: Pace,
}

/// Lowers the picture's resolution on machines that cannot keep up.
struct Pace {
    detail: f32,
    /// Typical frame time before the last cut, to see whether it helped.
    before: Option<f32>,
    recent: Vec<f32>,
    settled: bool,
}

impl Pace {
    fn new() -> Self {
        Pace { detail: 1.0, before: None, recent: vec![], settled: false }
    }
    fn note(&mut self, frame: f32) {
        // Long gaps are the window being hidden or the machine being busy.
        if self.settled || frame > 0.4 {
            return;
        }
        self.recent.push(frame);
        if self.recent.len() < 60 {
            return;
        }
        self.recent.sort_by(f32::total_cmp);
        let typical = self.recent[30];
        self.recent.clear();
        match self.before {
            // No faster, so the picture was not what held it back.
            Some(b) if typical > b * 0.88 => {
                self.detail = (self.detail / 0.75).min(1.0);
                self.settled = true;
            }
            _ if typical < 0.024 || self.detail < 0.45 => self.settled = true,
            _ => {
                self.before = Some(typical);
                self.detail *= 0.75;
            }
        }
    }
}

impl Screen {
    fn new() -> Result<Screen, String> {
        let gfx = Gfx::new(unsafe { mq::get_internal_gl() }.quad_context).map_err(|e| format!("{e}"))?;
        let load = |bytes: &[u8]| {
            let mut font = mq::load_ttf_font_from_bytes(bytes).map_err(|e| format!("{e}"))?;
            font.set_filter(mq::FilterMode::Linear);
            Ok::<_, String>(font)
        };
        let (plain, bold) = (load(include_bytes!("../assets/Inter-Medium.ttf"))?, load(include_bytes!("../assets/Inter-SemiBold.ttf"))?);
        Ok(Screen { gfx, plain, bold, cv: Canvas::new(MIN_W, MIN_H), pace: Pace::new() })
    }
    /// Real pixels per window unit and per point, and whether to use the
    /// layout for small and touch screens.
    fn scale() -> (f32, f32, bool) {
        let dpi = mq::screen_dpi_scale();
        let (k, small) = {
            let live = save::density();
            let (w, h) = (mq::screen_width() * dpi / live, mq::screen_height() * dpi / live);
            let (k, small) = ui::pocket::fit(w, h, save::touch());
            (k * live, small)
        };
        if small {
            return (dpi, k.max(0.1), true);
        }
        let fit = (mq::screen_width() / MIN_W).min(mq::screen_height() / MIN_H);
        // On a phone the words stay as large as they can be.
        (dpi, (fit / ROOMY).max(fit.min(1.0)).max(0.1) * dpi, false)
    }
    fn draw(&mut self, app: &mut App, ptr: Pointer) {
        let (dpi, k, small) = Self::scale();
        app.compact = small;
        app.full = save::full();
        let (pw, ph) = (mq::screen_width() * dpi, mq::screen_height() * dpi);
        self.cv.clear(pw / k, ph / k);
        let frame = app.draw(&mut self.cv, ptr, k);
        let gl = unsafe { mq::get_internal_gl() };
        self.gfx.draw(gl.quad_context, &app.scene.land, &app.scene.burrows, &frame, (pw, ph), self.pace.detail);
        self.gfx.shapes(gl.quad_context, (pw, ph), &self.cv.shapes(k));
        if let Some(p) = &app.portrait {
            self.gfx.portrait(gl.quad_context, (pw, ph), k, p);
        }
        self.cv.write(&self.plain, &self.bold, k, dpi);
    }
}

async fn run() {
    let mut screen = match Screen::new() {
        Ok(s) => s,
        Err(e) => {
            macroquad::miniquad::error!("{e}");
            #[cfg(not(target_arch = "wasm32"))]
            if arg("--shot").is_some() {
                panic!("{e}");
            }
            loop {
                mq::clear_background(mq::Color::from_hex(0xebefef));
                mq::draw_text("Sorry, Krillarium could not start its graphics on this device.", 20.0, 40.0, 24.0, mq::BLACK);
                mq::next_frame().await;
            }
        }
    };
    #[cfg(not(target_arch = "wasm32"))]
    if let Some(path) = arg("--shot") {
        return shot(screen, &path).await;
    }
    let mut app = save::load()
        .and_then(|text| App::from_text(&text))
        .unwrap_or_else(|| App::new((macroquad::miniquad::date::now() * 1000.0) as u64));
    let mut since_save = 0.0;
    let mut pinch: Option<f32> = None;
    // Where the last finger was, until a mouse moves.
    let mut finger: Option<mq::Vec2> = None;
    let mut lifted = false;
    // Sounds are made in the background; the tank is silent until they arrive.
    let audio = std::sync::Arc::new(std::sync::Mutex::new(None));
    let arriving = audio.clone();
    macroquad::experimental::coroutines::start_coroutine(async move {
        let loaded = audio::Audio::load().await;
        *arriving.lock().unwrap() = loaded;
    });
    loop {
        let (dpi, scale, _) = Screen::scale();
        let (mx, my) = mq::mouse_position();
        let mut ptr = Pointer {
            x: mx * dpi / scale,
            y: my * dpi / scale,
            down: mq::is_mouse_button_down(mq::MouseButton::Left),
            pressed: mq::is_mouse_button_pressed(mq::MouseButton::Left),
            wheel: mq::mouse_wheel().1,
        };
        // A finger points at nothing once it has lifted.
        if !mq::touches().is_empty() {
            finger = Some(mq::vec2(mx, my));
            lifted = false;
        } else if finger.is_some_and(|f| f != mq::vec2(mx, my)) || ptr.wheel != 0.0 {
            finger = None;
        }
        if finger.is_some() && !ptr.down {
            if lifted {
                (ptr.x, ptr.y) = (-99.0, -99.0);
            }
            lifted = true;
        }
        // Two fingers: spread to zoom in, pinch to zoom out.
        match mq::touches()[..] {
            [ref a, ref b, ..] => {
                app.forget_press();
                (ptr.down, ptr.pressed) = (false, false);
                let apart = a.position.distance(b.position).max(1.0);
                let start = *pinch.get_or_insert(apart);
                if !(0.75..1.33).contains(&(apart / start)) {
                    // Unlike the mouse, fingers are given in real pixels.
                    let mid = (a.position + b.position) * 0.5 / scale;
                    let (x, y) = app.middle();
                    let off = (mid.x - x, mid.y - y);
                    app.zoom_by(if apart > start { 1 } else { -1 }, off);
                    pinch = Some(apart);
                }
            }
            _ => pinch = None,
        }
        for (keys, step) in [([mq::KeyCode::Equal, mq::KeyCode::KpAdd], 1), ([mq::KeyCode::Minus, mq::KeyCode::KpSubtract], -1)] {
            if keys.into_iter().any(mq::is_key_pressed) {
                app.zoom_by(step, (0.0, 0.0));
            }
        }
        if mq::is_key_pressed(mq::KeyCode::Key0) {
            app.zoom_out_fully();
        }
        if mq::is_key_pressed(mq::KeyCode::Escape) {
            if app.bare {
                app.toggle_bare();
            } else if app.ride.is_some() {
                app.leave_ride();
            }
            app.close_card();
        }
        if mq::is_key_pressed(mq::KeyCode::G) {
            app.toggle_book();
        }
        if mq::is_key_pressed(mq::KeyCode::V) {
            app.toggle_ride();
        }
        if mq::is_key_pressed(mq::KeyCode::N) && app.ride.is_some() {
            app.ride_next(1);
        }
        if mq::is_key_pressed(mq::KeyCode::H) {
            app.toggle_bare();
        }
        if mq::is_key_pressed(mq::KeyCode::M) {
            app.toggle_sound();
        }
        for (key, dx, dy) in [(mq::KeyCode::Left, -1.0, 0.0), (mq::KeyCode::Right, 1.0, 0.0), (mq::KeyCode::Up, 0.0, -1.0), (mq::KeyCode::Down, 0.0, 1.0)] {
            if app.book {
                if mq::is_key_pressed(key) {
                    app.leaf_through(if dx + dy > 0.0 { 1 } else { guide::PAGES.len() - 1 });
                }
            } else if mq::is_key_down(key) {
                let d = 260.0 * mq::get_frame_time().min(0.1);
                app.arrows(dx * d, dy * d);
            }
        }
        for (key, way) in [(mq::KeyCode::Q, -1.0), (mq::KeyCode::E, 1.0)] {
            if mq::is_key_down(key) {
                app.turn(way * 2.6 * mq::get_frame_time().min(0.1));
            }
        }
        if mq::is_key_pressed(mq::KeyCode::Space) {
            app.toggle_pause();
        }
        for (key, s) in [(mq::KeyCode::Key1, 1.0), (mq::KeyCode::Key2, 2.0), (mq::KeyCode::Key3, 8.0)] {
            if mq::is_key_pressed(key) {
                app.set_speed(s);
            }
        }
        if mq::is_key_pressed(mq::KeyCode::F) || mq::is_key_pressed(mq::KeyCode::F11) {
            app.want_full = true;
        }

        app.update(mq::get_frame_time().min(0.1));
        screen.draw(&mut app, ptr);
        if std::mem::take(&mut app.want_full) && !save::flip() {
            app.no_full_screen();
        }
        screen.pace.note(mq::get_frame_time());
        if let Some(a) = audio.lock().unwrap().as_mut() {
            a.update(app.mix(), mq::get_frame_time().min(0.1));
            for cue in app.cues.drain(..) {
                if app.sound {
                    a.play(cue);
                }
            }
        }
        app.cues.clear();
        since_save += mq::get_frame_time();
        if app.changed || (since_save > 3.0 && app.speed > 0.0) {
            save::store(&app.to_text());
            app.changed = false;
            since_save = 0.0;
        }
        mq::next_frame().await;
    }
}

/// Draw one picture and leave, for checking the look:
/// `krillarium --shot out.png --days 5 --size 1920x1080 --set light=1,pump=0`
#[cfg(not(target_arch = "wasm32"))]
async fn shot(mut screen: Screen, path: &str) {
    let days: f64 = arg("--days").map_or(0.2, |d| d.parse().unwrap());
    let mut app = App::new(arg("--seed").map_or(1, |s| s.parse().unwrap()));
    for pair in arg("--set").unwrap_or_default().split(',').filter_map(|p| p.split_once('=')) {
        let v: f64 = pair.1.parse().unwrap();
        let c = &mut app.sim.ctl;
        match pair.0 {
            "light" => c.light = v,
            "day" => c.day_len = v,
            "heat" => c.heat = v,
            "pump" => c.pump = v,
            "mist" => c.mist = v,
            "minerals" => c.minerals = v,
            other => panic!("unknown control {other}"),
        }
    }
    screen.pace.detail = arg("--detail").map_or(1.0, |d| d.parse().unwrap());
    app.sim.advance((days - 0.2).max(0.0));
    for _ in 0..360 {
        app.update(1.0 / 60.0);
    }
    if arg("--do").as_deref() == Some("nest") {
        app.scene.dug = nest::EDGES as f32;
        (0..1500).for_each(|_| app.update(1.0 / 60.0));
    }
    if let Some(a) = arg("--turn") {
        app.turn(a.parse::<f32>().unwrap().to_radians());
        (0..240).for_each(|_| app.update(1.0 / 60.0));
    }
    for _ in 1..arg("--zoom").map_or(1, |z| z.parse().unwrap()) {
        app.zoom_by(1, arg("--at").and_then(|a| a.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()))).unwrap_or((0.0, 0.0)));
        (0..60).for_each(|_| app.update(1.0 / 60.0));
    }
    match arg("--do").as_deref() {
        Some("tap") => drop(app.scene.tap(150.0, 200.0, &mut app.sim)),
        Some("hatch") => app.scene.flourish(scene::Flourish::Hatch, &app.sim),
        Some("skim") => app.scene.flourish(scene::Flourish::Skim, &app.sim),
        Some("hide") => {
            app.toggle_bare();
            (0..90).for_each(|_| app.update(1.0 / 60.0));
        }
        Some("treat") => {
            app.pearls = 99.0;
            for (x, y) in [(150.0, 190.0), (190.0, 200.0), (120.0, 110.0), (170.0, 90.0)] {
                app.drop_treat(x, y, temper::Treat::Honey);
            }
            (0..150).for_each(|_| app.update(1.0 / 60.0));
        }
        Some("prune") => app.scene.flourish(scene::Flourish::Prune, &app.sim),
        _ => (),
    }
    if arg("--do").is_some() {
        (0..16).for_each(|_| app.update(1.0 / 60.0));
    }
    if std::env::args().any(|a| a == "--decor") {
        app.furnish(arg("--decor").is_some_and(|d| d == "ruins"));
        (0..200).for_each(|_| app.update(1.0 / 60.0));
    }
    if std::env::args().any(|a| a == "--sculpt") {
        app.landscape();
        app.tool = Some(ui::Tool::Remove);
        (0..200).for_each(|_| app.update(1.0 / 60.0));
    }
    app.page = match arg("--page").as_deref() {
        Some("care") => Some(ui::pocket::Page::Care),
        Some("life") => Some(ui::pocket::Page::Life),
        _ => None,
    };
    if let Some(tab) = arg("--shop") {
        app.shop = true;
        app.tab = match tab.as_str() {
            "animals" => ui::Tab::Animals,
            "supplies" => ui::Tab::Supplies,
            _ => ui::Tab::Decor,
        };
    }
    if let Some(page) = arg("--guide") {
        app.found.pages = if std::env::args().any(|a| a == "--unknown") { 0x1234_5678 } else { (1 << guide::PAGES.len()) - 1 };
        app.toggle_book();
        app.spread = page != "list";
        app.folio = page.parse().unwrap_or(0);
    }
    if let Some(what) = arg("--pick") {
        assert!(app.inspect_any(&what), "no {what} in sight");
        (0..40).for_each(|_| app.update(1.0 / 60.0));
    }
    if let Some(kind) = arg("--pov") {
        let hops: usize = arg("--hop").map_or(0, |h| h.parse().unwrap());
        for _ in 0..=hops * 6 + ["krill", "beetle", "firefly", "ant", "spider", "perch"].iter().position(|k| *k == kind).unwrap() {
            app.ride_next(1);
        }
        if let Some((x, y)) = arg("--look").and_then(|a| a.split_once(',').map(|(x, y)| (x.parse().unwrap(), y.parse().unwrap()))) {
            app.ride.as_mut().unwrap().look(x, y);
        }
        (0..60).for_each(|_| app.update(1.0 / 60.0));
    }
    // The window may need a moment to reach its full size.
    for _ in 0..4 {
        (0..if app.compact { 30 } else { 0 }).for_each(|_| app.update(1.0 / 60.0));
        screen.draw(&mut app, Pointer { x: -1.0, y: -1.0, ..Default::default() });
        mq::next_frame().await;
    }
    screen.draw(&mut app, Pointer { x: -1.0, y: -1.0, ..Default::default() });
    let gl = unsafe { mq::get_internal_gl() };
    gl.quad_gl.draw(gl.quad_context, mq::Mat4::orthographic_rh_gl(0.0, mq::screen_width(), mq::screen_height(), 0.0, -1.0, 1.0));
    let img = mq::get_screen_data();
    img.export_png(path);
    println!("{path}: {}x{}, day {:.1}, {} krill, {:?}", img.width, img.height, app.sim.day, app.sim.krill.len(), app.sim.mood());
}

#[cfg(test)]
mod tests {
    use super::Pace;

    fn run(cost: impl Fn(f32) -> f32) -> f32 {
        let mut p = Pace::new();
        (0..2000).for_each(|_| p.note(cost(p.detail)));
        p.detail
    }

    #[test]
    fn slow_machines_get_a_smaller_picture() {
        assert_eq!(run(|_| 0.016), 1.0);
        // A browser that only ever shows 30 frames a second gains nothing.
        assert_eq!(run(|_| 0.033), 1.0);
        let slow = run(|d| 0.050 * d * d);
        assert!((0.4..0.8).contains(&slow), "{slow}");
    }
}
