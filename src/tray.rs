use image::{Rgba, RgbaImage};
use ksni::TrayMethods;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Mutex, OnceLock, mpsc};

#[derive(Debug, Clone, Copy)]
pub enum TrayEvent {
    Toggle,
    Show,
    Quit,
}

static UNREAD_COUNT: AtomicU32 = AtomicU32::new(0);
static EVENT_RX: OnceLock<Mutex<mpsc::Receiver<TrayEvent>>> = OnceLock::new();
static HANDLE: OnceLock<ksni::Handle<VestiTray>> = OnceLock::new();

pub fn init_tray() {
    let (tx, rx) = mpsc::channel();
    let _ = EVENT_RX.set(Mutex::new(rx));

    let tray_impl = VestiTray { events: tx };

    match tokio::runtime::Handle::try_current() {
        Ok(runtime) => match runtime.block_on(tray_impl.spawn()) {
            Ok(handle) => {
                let _ = HANDLE.set(handle);
            }
            Err(error) => {
                eprintln!("Failed to create SNI tray icon: {error}");
            }
        },
        Err(error) => {
            eprintln!("No Tokio runtime available for SNI tray: {error}");
        }
    }
}

pub fn try_recv_event() -> Option<TrayEvent> {
    if let Some(receiver) = EVENT_RX.get()
        && let Ok(receiver) = receiver.lock()
        && let Ok(event) = receiver.try_recv()
    {
        return Some(event);
    }
    None
}

pub fn set_unread_count(count: u32) {
    UNREAD_COUNT.store(count, Ordering::Relaxed);

    if let Some(handle) = HANDLE.get() {
        let handle = handle.clone();
        tokio::spawn(async move {
            let _ = handle.update(|_| {}).await;
        });
    }
}

struct VestiTray {
    events: mpsc::Sender<TrayEvent>,
}

impl ksni::Tray for VestiTray {
    fn id(&self) -> String {
        "vesti".into()
    }

    fn title(&self) -> String {
        format!("Vesti - {} unread", UNREAD_COUNT.load(Ordering::Relaxed))
    }

    fn icon_pixmap(&self) -> Vec<ksni::Icon> {
        vec![ksni_icon(UNREAD_COUNT.load(Ordering::Relaxed))]
    }

    fn menu(&self) -> Vec<ksni::MenuItem<Self>> {
        use ksni::menu::{MenuItem, StandardItem};

        vec![
            StandardItem {
                label: "Show Vesti".into(),
                activate: Box::new(|this: &mut VestiTray| {
                    let _ = this.events.send(TrayEvent::Show);
                }),
                ..Default::default()
            }
            .into(),
            MenuItem::Separator,
            StandardItem {
                label: "Quit Vesti".into(),
                activate: Box::new(|this: &mut VestiTray| {
                    let _ = this.events.send(TrayEvent::Quit);
                }),
                ..Default::default()
            }
            .into(),
        ]
    }

    fn activate(&mut self, _x: i32, _y: i32) {
        let _ = self.events.send(TrayEvent::Toggle);
    }
}

fn ksni_icon(count: u32) -> ksni::Icon {
    let (rgba, width, height) = render_rgba(count);
    let mut data = rgba;

    for pixel in data.chunks_exact_mut(4) {
        pixel.rotate_right(1);
    }

    ksni::Icon {
        width: width as i32,
        height: height as i32,
        data,
    }
}

fn render_rgba(count: u32) -> (Vec<u8>, u32, u32) {
    const SIZE: u32 = 64;
    let mut img = RgbaImage::from_pixel(SIZE, SIZE, Rgba([46, 134, 222, 255]));

    draw_v(&mut img);

    if count > 0 {
        draw_badge(&mut img, count.min(99));
    }

    (img.into_raw(), SIZE, SIZE)
}

fn draw_v(img: &mut RgbaImage) {
    let white = Rgba([255, 255, 255, 255]);
    let w = img.width();
    let h = img.height();

    for y in 0..h {
        let progress = y as f32 / h as f32;
        let x_left = (w as f32 * 0.25 + progress * w as f32 * 0.2) as u32;
        let x_right = (w as f32 * 0.75 - progress * w as f32 * 0.2) as u32;
        if x_left < w {
            img.put_pixel(x_left.min(w - 1), y, white);
        }
        if x_right < w {
            img.put_pixel(x_right.min(w - 1), y, white);
        }
    }
}

fn draw_badge(img: &mut RgbaImage, count: u32) {
    let red = Rgba([220, 53, 69, 255]);
    let white = Rgba([255, 255, 255, 255]);
    let radius = 14u32;
    let cx = img.width() - radius - 2;
    let cy = radius + 2;

    for y in cy.saturating_sub(radius)..(cy + radius).min(img.height()) {
        for x in cx.saturating_sub(radius)..(cx + radius).min(img.width()) {
            let dx = x as i32 - cx as i32;
            let dy = y as i32 - cy as i32;
            if dx * dx + dy * dy <= (radius * radius) as i32 {
                img.put_pixel(x, y, red);
            }
        }
    }

    let text = format!("{count}");
    let char_width = 4i32;
    let char_height = 7i32;
    let total_width = text.len() as i32 * char_width + (text.len() as i32 - 1).max(0);
    let start_x = cx as i32 - total_width / 2;
    let start_y = cy as i32 - char_height / 2;

    for (i, ch) in text.chars().enumerate() {
        let digit = ch.to_digit(10).unwrap_or(0) as usize;
        let offset_x = start_x + i as i32 * (char_width + 1);
        draw_digit(img, digit, offset_x, start_y, white);
    }
}

fn draw_digit(img: &mut RgbaImage, digit: usize, x: i32, y: i32, color: Rgba<u8>) {
    #[rustfmt::skip]
    const FONT: [[u8; 7]; 10] = [
        [15, 9, 9, 9, 9, 9, 15],
        [1, 3, 1, 1, 1, 1, 7],
        [15, 1, 15, 8, 8, 8, 15],
        [15, 1, 15, 1, 1, 1, 15],
        [9, 9, 15, 1, 1, 1, 1],
        [15, 8, 15, 1, 1, 1, 15],
        [15, 8, 15, 9, 9, 9, 15],
        [15, 1, 1, 2, 2, 4, 4],
        [15, 9, 15, 9, 9, 9, 15],
        [15, 9, 15, 1, 1, 1, 15],
    ];

    let pattern = FONT.get(digit).copied().unwrap_or(FONT[0]);
    for (row, bits) in pattern.iter().enumerate() {
        for col in 0..4 {
            if (bits >> (3 - col)) & 1 == 1 {
                let px = x + col;
                let py = y + row as i32;
                if px >= 0 && py >= 0 && px < img.width() as i32 && py < img.height() as i32 {
                    img.put_pixel(px as u32, py as u32, color);
                }
            }
        }
    }
}
