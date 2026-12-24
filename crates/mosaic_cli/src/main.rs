use std::collections::HashMap;
use std::error::Error;
use std::f64::consts::TAU;
use std::fs;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::ExitCode;
use std::sync::{Arc, mpsc};
use std::task::{Context, Poll, Waker};
use std::time::{Duration, Instant};

use clap::{Args, Parser, Subcommand};
use kiln_pmtiles::Archive;
use mosaic::{
    Ask, Bubble, Camera, DeviceAsk, DeviceFont, FontData, Glow, Image, Map, Part, Pin, Report,
};
use serde_json::Value;

const FRAMES: u32 = 100;
const TIMED_FRAMES: u32 = 20;
const LEG_FRAMES: u32 = 240;
const FRAME_S: f64 = 1.0 / 60.0;

#[derive(Parser)]
#[command(name = "mosaic", about = "Mosaic, the map renderer")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render one view of an archive with a style to a PNG, with no window.
    Shot(Box<Shot>),
    /// Time the map's own work for each frame while the camera moves at 60 frames a second, drawing nothing.
    Pace(Pace),
    /// Check a look as Mosaic takes it: the style, its fit to a tileset, and every file it names.
    Check(Check),
}

#[derive(Args)]
struct Check {
    /// The look folder: style.toml, fonts/, models/ and icons/.
    look: PathBuf,
    /// An archive the style must cover, every layer and class.
    #[arg(long, conflicts_with = "manifest")]
    tiles: Option<PathBuf>,
    /// The archive's metadata as a JSON file, or a tile set's manifest.json, in place of the archive.
    #[arg(long)]
    manifest: Option<PathBuf>,
}

#[derive(Args)]
struct Shot {
    archive: PathBuf,
    style: PathBuf,
    /// The view centre and zoom: <lon>,<lat>,<zoom>.
    #[arg(long, value_parser = parse_at, allow_hyphen_values = true)]
    at: At,
    /// The compass direction at the top of the image, in degrees.
    #[arg(long, default_value_t = 0.0, allow_negative_numbers = true)]
    bearing: f64,
    /// The eye's angle from straight down, in degrees; clamped to what the zoom allows.
    #[arg(long, default_value_t = 0.0)]
    tilt: f64,
    /// <width>x<height> in pixels.
    #[arg(long, value_parser = parse_size)]
    size: Size,
    /// The border view: a country code the tileset has a table for. Absent, every disputed border is drawn as disputed.
    #[arg(long)]
    view: Option<String>,
    /// 0 is night, 1 is day.
    #[arg(long, default_value_t = 1.0, value_parser = parse_light)]
    light: f32,
    /// A venues folder: venues.json, images/ and pictures/. Its pins are drawn and their wanted pictures answered.
    #[arg(long)]
    venues: Option<PathBuf>,
    /// Device pixels per point.
    #[arg(long, default_value_t = 1.0, value_parser = parse_scale)]
    scale: f32,
    /// The camera zoom from which pins and bubbles show.
    #[arg(long = "pins-from", default_value_t = 0.0)]
    pins_from: f64,
    /// The zoom at placed models (trees) from which they cast shadows, 0 to 24. Absent, the look's.
    #[arg(long = "placed-shadows-from")]
    placed_shadows_from: Option<f64>,
    /// The most triangles a frame draws of the tiles' raised layers, nearest first. Absent, 2,000,000.
    #[arg(long = "raised-triangle-limit")]
    raised_triangle_limit: Option<u32>,
    /// The language order, most preferred first: <tag,tag>. Absent, every label shows its local name.
    #[arg(long, value_delimiter = ',')]
    languages: Vec<String>,
    /// How many glows to scatter over the view, closer together in the middle.
    #[arg(long, default_value_t = 0)]
    glows: u32,
    /// A folder of font files for device font asks: the first face by file name covering the sample.
    #[arg(long = "device-fonts")]
    device_fonts: Option<PathBuf>,
    #[arg(short = 'o')]
    out: PathBuf,
}

#[derive(Args)]
struct Pace {
    archive: PathBuf,
    style: PathBuf,
    /// The view centre and zoom the moves start from: <lon>,<lat>,<zoom>.
    #[arg(long, value_parser = parse_at, allow_hyphen_values = true)]
    at: At,
    /// <width>x<height> in pixels.
    #[arg(long, value_parser = parse_size, default_value = "430x932")]
    size: Size,
    /// Device pixels per point.
    #[arg(long, default_value_t = 1.0, value_parser = parse_scale)]
    scale: f32,
}

#[derive(Clone, Copy)]
struct At {
    lon: f64,
    lat: f64,
    zoom: f64,
}

#[derive(Clone, Copy)]
struct Size {
    width: u32,
    height: u32,
}

fn main() -> ExitCode {
    let done = match Cli::parse().command {
        Command::Shot(shot) => run(&shot),
        Command::Pace(p) => pace(&p),
        Command::Check(check) => check_look(&check),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("mosaic: {e}");
            ExitCode::FAILURE
        }
    }
}

fn run(shot: &Shot) -> Result<(), Box<dyn Error>> {
    let (at, size, out) = (shot.at, shot.size, &shot.out);
    let archive = Archive::open(&shot.archive)?;
    let style =
        fs::read_to_string(&shot.style).map_err(|e| format!("{}: {e}", shot.style.display()))?;
    let (device, queue, texture) =
        target(wgpu::InstanceDescriptor::new_without_display_handle(), size)?;
    let mut map = Map::new(&device, &queue, texture.format());
    map.resize(size.width, size.height);
    map.set_scale(shot.scale);
    let n = shot.scale.round().clamp(1.0, 3.0) as u32;
    if let Some(dir) = &shot.venues {
        let venues = Venues::load(dir, n)?;
        map.set_images(venues.images);
        map.set_bubble(venues.bubble);
        map.set_pins(venues.pins);
        if let Some(refused) = map.reports().into_iter().next() {
            return Err(refused.to_string().into());
        }
    }
    map.set_pins_from_zoom(shot.pins_from);
    map.set_camera(Camera {
        lon: at.lon,
        lat: at.lat,
        zoom: at.zoom,
        bearing: shot.bearing,
        tilt: shot.tilt,
    });
    map.set_style(&style);
    map.set_border_view(shot.view.as_deref());
    map.set_light(shot.light);
    map.set_placed_shadows_from(shot.placed_shadows_from);
    if let Some(limit) = shot.raised_triangle_limit {
        map.set_raised_triangle_limit(limit);
    }
    map.set_languages(&shot.languages);
    map.set_glows(scattered(shot));
    let target = texture.create_view(&Default::default());
    let mut host = Host {
        archive,
        look: shot.style.parent().unwrap_or(Path::new(".")).to_owned(),
        venues: shot.venues.clone(),
        n,
        device_fonts: DeviceFonts::new(shot.device_fonts.as_deref())?,
        pictures: 0,
        held: 0,
        refused: 0,
    };
    host.load(&mut map)?;
    let mut frames = 0;
    for frame in 0..FRAMES {
        settle(&mut map);
        map.render(f64::from(frame), || Some(target.clone()));
        frames = frame + 1;
        let answered = host.answer(&mut map)?;
        let fetched = host.deliver(&mut map);
        check(map.reports())?;
        if !answered && !fetched && !map.busy() {
            break;
        }
    }
    if shot.venues.is_some() {
        println!(
            "own pictures: {} asked, {} held, {} refused",
            host.pictures, host.held, host.refused
        );
    }
    let stats = map.stats();
    println!(
        "labels: {} candidates seen, {} shown, {} glyphs made; {:.1} ms shaping, {:.1} ms making glyphs, {:.1} ms placing; {frames} frames",
        stats.candidates,
        stats.shown,
        stats.glyphs,
        stats.shaping_ms,
        stats.glyphs_ms,
        stats.placing_ms,
    );
    let raised = map.raised();
    println!(
        "raised: {} tiles, {} triangles, {} models",
        raised.tiles, raised.triangles, raised.models
    );

    let mut times = Vec::with_capacity(TIMED_FRAMES as usize);
    for frame in 0..TIMED_FRAMES {
        let start = Instant::now();
        map.render(f64::from(frames + frame), || Some(target.clone()));
        device.poll(wgpu::PollType::Wait {
            submission_index: None,
            timeout: None,
        })?;
        times.push(start.elapsed());
    }
    times.sort();
    println!(
        "frame: {:.2} ms, median of {TIMED_FRAMES}",
        times[times.len() / 2].as_secs_f64() * 1000.0
    );
    check(map.reports())?;

    let extent = texture.size();
    let row = size.width * 4;
    let padded = row.next_multiple_of(wgpu::COPY_BYTES_PER_ROW_ALIGNMENT);
    let buffer = device.create_buffer(&wgpu::BufferDescriptor {
        label: Some("shot"),
        size: u64::from(padded) * u64::from(size.height),
        usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
        mapped_at_creation: false,
    });
    let mut encoder = device.create_command_encoder(&Default::default());
    encoder.copy_texture_to_buffer(
        texture.as_image_copy(),
        wgpu::TexelCopyBufferInfo {
            buffer: &buffer,
            layout: wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(padded),
                rows_per_image: Some(size.height),
            },
        },
        extent,
    );
    queue.submit([encoder.finish()]);
    let slice = buffer.slice(..);
    let (tx, rx) = mpsc::channel();
    slice.map_async(wgpu::MapMode::Read, move |r| {
        let _ = tx.send(r);
    });
    device.poll(wgpu::PollType::Wait {
        submission_index: None,
        timeout: None,
    })?;
    rx.recv()??;
    check(map.reports())?;
    let pixels: Vec<u8> = slice
        .get_mapped_range()?
        .chunks_exact(padded as usize)
        .flat_map(|r| &r[..row as usize])
        .copied()
        .collect();
    fs::write(out, kiln_png::encode(size.width, size.height, &pixels))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(())
}

// A leg's camera from its start, 0, to its end, 1.
type Move = fn(At, f64) -> Camera;

const MOVES: [(&str, Move); 5] = [
    ("pan", |at, k| Camera {
        lon: at.lon + (k - 0.5) * 2000.0 / at.zoom.exp2(),
        ..camera(at)
    }),
    ("turn", |at, k| Camera {
        bearing: 90.0 * k,
        tilt: 60.0,
        ..camera(at)
    }),
    ("zoom in", |at, k| Camera {
        zoom: at.zoom - 3.0 + 5.0 * k,
        ..camera(at)
    }),
    ("zoom out", |at, k| Camera {
        zoom: at.zoom + 2.0 - 5.0 * k,
        tilt: 60.0,
        ..camera(at)
    }),
    ("still", |at, _| camera(at)),
];

fn camera(at: At) -> Camera {
    Camera {
        lon: at.lon,
        lat: at.lat,
        zoom: at.zoom,
        bearing: 0.0,
        tilt: 0.0,
    }
}

fn pace(p: &Pace) -> Result<(), Box<dyn Error>> {
    let archive = Archive::open(&p.archive)?;
    let style = fs::read_to_string(&p.style).map_err(|e| format!("{}: {e}", p.style.display()))?;
    let mut noop = wgpu::InstanceDescriptor::new_without_display_handle();
    noop.backends = wgpu::Backends::NOOP;
    noop.backend_options.noop.enable = true;
    let (device, queue, texture) = target(noop, p.size)?;
    let target = texture.create_view(&Default::default());
    let mut map = Map::new(&device, &queue, texture.format());
    map.resize(p.size.width, p.size.height);
    map.set_scale(p.scale);
    map.set_style(&style);
    let mut host = Host {
        archive,
        look: p.style.parent().unwrap_or(Path::new(".")).to_owned(),
        venues: None,
        n: p.scale.round().clamp(1.0, 3.0) as u32,
        device_fonts: DeviceFonts::new(None)?,
        pictures: 0,
        held: 0,
        refused: 0,
    };
    println!("ms a frame     median     95%     most");
    let mut now = 0.0;
    for (name, at) in MOVES {
        map.set_camera(at(p.at, 0.0));
        host.load(&mut map)?;
        let mut times = Vec::with_capacity(LEG_FRAMES as usize);
        for frame in 0..LEG_FRAMES {
            map.set_camera(at(p.at, f64::from(frame) / f64::from(LEG_FRAMES - 1)));
            now += FRAME_S;
            let start = Instant::now();
            map.install();
            map.render(now, || Some(target.clone()));
            times.push(start.elapsed().as_secs_f64() * 1000.0);
            device.poll(wgpu::PollType::Poll)?;
            host.answer(&mut map)?;
            host.deliver(&mut map);
            std::thread::sleep(Duration::from_secs_f64(FRAME_S).saturating_sub(start.elapsed()));
        }
        times.sort_by(f64::total_cmp);
        let at = |share: f64| times[((times.len() - 1) as f64 * share) as usize];
        println!("{name:12} {:8.2} {:7.2} {:8.2}", at(0.5), at(0.95), at(1.0));
    }
    check(map.reports())
}

type Target = (wgpu::Device, wgpu::Queue, wgpu::Texture);

fn target(on: wgpu::InstanceDescriptor, size: Size) -> Result<Target, Box<dyn Error>> {
    let instance = wgpu::Instance::new(on);
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        block_on(adapter.request_device(&mosaic::device_descriptor(&adapter.limits())))?;
    let most = device.limits().max_texture_dimension_2d;
    if size.width > most || size.height > most {
        return Err(format!("--size is at most {most}x{most}").into());
    }
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: wgpu::Extent3d {
            width: size.width,
            height: size.height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: wgpu::TextureFormat::Rgba8UnormSrgb,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });
    Ok((device, queue, texture))
}

// What an app does for the map: reads its tiles, its look's files and its pins' pictures.
struct Host {
    archive: Archive,
    look: PathBuf,
    venues: Option<PathBuf>,
    n: u32,
    device_fonts: DeviceFonts,
    pictures: u32,
    held: u32,
    refused: u32,
}

impl Host {
    fn load(&self, map: &mut Map) -> Result<(), Box<dyn Error>> {
        settle(map);
        while self.deliver(map) {
            settle(map);
        }
        check(map.reports())
    }

    fn deliver(&self, map: &mut Map) -> bool {
        let wants = map.wanted().parts;
        for &part in &wants {
            if let Part::Range(range) = part {
                map.deliver(part, self.archive.range(range.offset, range.len));
            }
        }
        !wants.is_empty()
    }

    fn answer(&mut self, map: &mut Map) -> Result<bool, Box<dyn Error>> {
        let asks = map.asks();
        let answered = !asks.is_empty();
        for ask in asks {
            match ask {
                Ask::Picture(name) => {
                    self.pictures += 1;
                    let Some(dir) = &self.venues else { continue };
                    let path = dir.join("pictures").join(format!("{name}@{}x.png", self.n));
                    if !path.exists() {
                        continue;
                    }
                    let (width, height, pixels) = read_png(&path)?;
                    map.set_picture(&name, width, height, &pixels);
                    let reports = map.reports();
                    match reports.iter().any(|r| matches!(r, Report::Pins(_))) {
                        true => self.refused += 1,
                        false => self.held += 1,
                    }
                    check(reports)?;
                }
                Ask::Font(file) => {
                    let data = fs::read(self.look.join("fonts").join(&file.name)).ok();
                    map.set_font(&file, data.map(FontData::new));
                }
                Ask::Icon(file) => {
                    let name = &file.name;
                    let path = self
                        .look
                        .join("icons")
                        .join(format!("{name}@{}x.png", self.n));
                    let image = read_png(&path).ok().map(|(width, height, pixels)| Image {
                        width,
                        height,
                        pixels,
                        anchor: [0.5, 0.5],
                        margin: [0.0; 4],
                        size: None,
                    });
                    map.set_icon(&file, image);
                }
                Ask::DeviceFont(ask) => {
                    let id = ask.id;
                    map.set_device_font(id, self.device_fonts.find(&ask));
                }
                Ask::Model(file) => {
                    let bytes = fs::read(self.look.join("models").join(&file.name)).ok();
                    map.set_model(&file, bytes.as_deref());
                }
            }
        }
        Ok(answered)
    }
}

fn scattered(shot: &Shot) -> Vec<Glow> {
    const COLOURS: [[u8; 4]; 4] = [
        [255, 158, 64, 255],
        [255, 89, 115, 255],
        [102, 166, 255, 255],
        [255, 217, 140, 255],
    ];
    let At { lon, lat, zoom } = shot.at;
    let pixel = 360.0 / (512.0 * zoom.exp2() * f64::from(shot.scale));
    let part = |i: u32, step: f64| (f64::from(i) * step).fract();
    let (wide, high) = (f64::from(shot.size.width), f64::from(shot.size.height));
    (0..shot.glows)
        .map(|i| {
            let out = part(i, 0.754_877_666_246_692_7).powf(0.7) / 2.0 * pixel;
            let (sin, cos) = (part(i, 0.569_840_290_998_053_2) * TAU).sin_cos();
            Glow {
                id: i.to_string(),
                lon: lon + out * cos * wide,
                lat: (lat + out * sin * high * lat.to_radians().cos()).clamp(-85.0, 85.0),
                colour: COLOURS[(part(i.wrapping_mul(i), 0.618) * 4.0) as usize],
                size: f64::from(5 + i * 7 % 9),
                brightness: 1.0,
            }
        })
        .collect()
}

struct Venues {
    images: Vec<(String, Image)>,
    bubble: Option<Bubble>,
    pins: Vec<Pin>,
}

impl Venues {
    fn load(dir: &Path, n: u32) -> Result<Venues, String> {
        let file = dir.join("venues.json");
        let text = fs::read_to_string(&file).map_err(|e| format!("{}: {e}", file.display()))?;
        let json: Value =
            serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
        let bad = |what: &str| format!("{}: {what}", file.display());
        let mut images = Vec::new();
        for (name, entry) in json
            .get("images")
            .and_then(Value::as_object)
            .ok_or_else(|| bad("no images"))?
        {
            let anchor = entry
                .get("anchor")
                .and_then(Value::as_array)
                .and_then(|a| match &a[..] {
                    [x, y] => Some([x.as_f64()? as f32, y.as_f64()? as f32]),
                    _ => None,
                })
                .ok_or_else(|| bad(&format!("image {name:?} has no anchor [x, y]")))?;
            let margin = match entry.get("margin") {
                None => [0.0; 4],
                Some(m) => m
                    .as_array()
                    .and_then(|m| m.iter().map(|v| Some(v.as_f64()? as f32)).collect())
                    .and_then(|m: Vec<f32>| <[f32; 4]>::try_from(m).ok())
                    .ok_or_else(|| {
                        bad(&format!(
                            "image {name:?}: its margin is not [top, left, bottom, right]"
                        ))
                    })?,
            };
            let size = match entry.get("size") {
                None => None,
                Some(s) => Some(s.as_f64().ok_or_else(|| {
                    bad(&format!(
                        "image {name:?}: its size is not a number of points"
                    ))
                })? as f32),
            };
            let (width, height, pixels) =
                read_png(&dir.join("images").join(format!("{name}@{n}x.png")))?;
            images.push((
                name.clone(),
                Image {
                    width,
                    height,
                    pixels,
                    anchor,
                    margin,
                    size,
                },
            ));
        }
        let bubble = match json.get("bubble") {
            None | Some(Value::Null) => None,
            Some(b) => {
                let image = b.get("image").and_then(Value::as_str);
                let digits: Option<Vec<String>> = b
                    .get("digits")
                    .and_then(Value::as_array)
                    .and_then(|d| d.iter().map(|d| d.as_str().map(str::to_owned)).collect());
                let digits = digits.and_then(|d| <[String; 10]>::try_from(d).ok());
                match (image, digits) {
                    (Some(image), Some(digits)) => Some(Bubble {
                        image: image.to_owned(),
                        digits,
                        label: None,
                    }),
                    _ => return Err(bad("the bubble is not { image, ten digits }")),
                }
            }
        };
        let mut pins = Vec::new();
        for (i, p) in json
            .get("pins")
            .and_then(Value::as_array)
            .ok_or_else(|| bad("no pins"))?
            .iter()
            .enumerate()
        {
            let text = |key: &str| p.get(key).and_then(Value::as_str).map(str::to_owned);
            let number = |key: &str| p.get(key).and_then(Value::as_f64);
            let smaller = match p.get("smaller") {
                None => Some(Vec::new()),
                Some(names) => names
                    .as_array()
                    .and_then(|n| n.iter().map(|n| n.as_str().map(str::to_owned)).collect()),
            };
            let pin = (|| {
                Some(Pin {
                    id: text("id")?,
                    lon: number("lon")?,
                    lat: number("lat")?,
                    image: text("image")?,
                    picture: text("picture"),
                    title: text("title"),
                    detail: text("detail"),
                    quiet: p.get("quiet").and_then(Value::as_bool).unwrap_or(false),
                    importance: number("importance")? as f32,
                    accessibility_label: None,
                    scale: number("scale").unwrap_or(1.0) as f32,
                    groups: p.get("groups").and_then(Value::as_bool).unwrap_or(true),
                    smaller: smaller?,
                })
            })();
            pins.push(pin.ok_or_else(|| bad(&format!("pin {i} is not a pin")))?);
        }
        Ok(Venues {
            images,
            bubble,
            pins,
        })
    }
}

struct DeviceFonts {
    files: Vec<PathBuf>,
    used: HashMap<PathBuf, Arc<Vec<u8>>>,
}

struct Shared(Arc<Vec<u8>>);

impl AsRef<[u8]> for Shared {
    fn as_ref(&self) -> &[u8] {
        &self.0
    }
}

impl DeviceFonts {
    fn new(dir: Option<&Path>) -> Result<DeviceFonts, String> {
        let mut files = Vec::new();
        if let Some(dir) = dir {
            let entries = fs::read_dir(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            for entry in entries.flatten() {
                let path = entry.path();
                let font = path.extension().and_then(|e| e.to_str()).is_some_and(|e| {
                    ["ttf", "otf", "ttc"].contains(&e.to_ascii_lowercase().as_str())
                });
                if font && path.is_file() {
                    files.push(path);
                }
            }
        }
        files.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
        Ok(DeviceFonts {
            files,
            used: HashMap::new(),
        })
    }

    fn find(&mut self, ask: &DeviceAsk) -> Option<DeviceFont> {
        for path in &self.files {
            let bytes = match self.used.get(path) {
                Some(bytes) => Arc::clone(bytes),
                None => match fs::read(path) {
                    Ok(bytes) => Arc::new(bytes),
                    Err(_) => continue,
                },
            };
            let Some(face) = mosaic::faces(&bytes)
                .into_iter()
                .find(|f| mosaic::covers(&bytes, f.index, &ask.sample))
            else {
                continue;
            };
            self.used
                .entry(path.clone())
                .or_insert_with(|| Arc::clone(&bytes));
            println!(
                "device font for {} {:?}: {} {}",
                ask.script,
                ask.sample,
                path.display(),
                face.name
            );
            return Some(DeviceFont {
                data: FontData::new(Shared(bytes)),
                index: face.index,
                name: face.name,
                axes: Vec::new(),
            });
        }
        println!("device font for {} {:?}: none", ask.script, ask.sample);
        None
    }
}

fn check_look(c: &Check) -> Result<(), Box<dyn Error>> {
    let path = c.look.join("style.toml");
    let style = fs::read_to_string(&path).map_err(|e| format!("{}: {e}", path.display()))?;
    let json = match (&c.tiles, &c.manifest) {
        (Some(tiles), _) => {
            let archive = Archive::open(tiles)?;
            Some((tiles, serde_json::to_vec(archive.metadata())?))
        }
        (None, Some(file)) => {
            let json = fs::read(file).map_err(|e| format!("{}: {e}", file.display()))?;
            Some((file, json))
        }
        (None, None) => None,
    };
    let manifest = json
        .map(|(from, json)| {
            tessera::Manifest::from_json(&json)
                .map_err(|e| format!("{}: manifest: {e}", from.display()))
        })
        .transpose()?;
    let files = mosaic::look_files(&style, manifest.as_ref())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let read = |dir: &str, name: &str| {
        let path = c.look.join(dir).join(name);
        fs::read(&path)
            .map(|bytes| (bytes, path.clone()))
            .map_err(|e| format!("{}: {e}", path.display()))
    };
    let mut problems = Vec::new();
    for name in &files.fonts {
        match read("fonts", name) {
            Ok((bytes, path)) if mosaic::faces(&bytes).is_empty() => {
                problems.push(format!("{}: not a font Mosaic reads", path.display()));
            }
            Ok(_) => {}
            Err(e) => problems.push(e),
        }
    }
    for name in &files.models {
        match read("models", name) {
            Ok((bytes, path)) => {
                if let Err(e) = mosaic::check_model(&bytes) {
                    problems.push(format!("{}: {e}", path.display()));
                }
            }
            Err(e) => problems.push(e),
        }
    }
    for name in &files.icons {
        for n in 1..=3 {
            if let Err(e) = read_png(&c.look.join("icons").join(format!("{name}@{n}x.png"))) {
                problems.push(e);
            }
        }
    }
    for problem in &problems {
        eprintln!("mosaic: {problem}");
    }
    match problems.len() {
        0 => {
            println!(
                "{}: {} fonts, {} models and {} icons read",
                c.look.display(),
                files.fonts.len(),
                files.models.len(),
                files.icons.len()
            );
            Ok(())
        }
        n => Err(format!("{n} files of the look cannot be read").into()),
    }
}

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    kiln_png::decode(&bytes, 16_384).map_err(|e| format!("{}: {e}", path.display()))
}

fn check(reports: Vec<Report>) -> Result<(), Box<dyn Error>> {
    let mut gpu = 0;
    for report in reports {
        if let Report::Style(e) = report {
            return Err(e.into());
        }
        if matches!(report, Report::Archive(_)) {
            return Err(format!("{report}; no image written").into());
        }
        gpu += usize::from(matches!(report, Report::Gpu(_)));
        eprintln!("mosaic: {report}");
    }
    if gpu > 0 {
        return Err(format!("the GPU reported {gpu} errors; no image written").into());
    }
    Ok(())
}

// Installs every decode in flight, so a shot draws what was asked for before its next frame.
fn settle(map: &mut Map) {
    while map.decoding() {
        if !map.install() {
            std::thread::sleep(Duration::from_millis(1));
        }
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::yield_now();
    }
}

fn parse_at(text: &str) -> Result<At, String> {
    let parts: Vec<f64> = text
        .split(',')
        .map(|p| p.trim().parse::<f64>())
        .collect::<Result<_, _>>()
        .map_err(|e| format!("{text:?}: {e}"))?;
    match parts[..] {
        [lon, lat, zoom] => Ok(At { lon, lat, zoom }),
        _ => Err(format!("{text:?} is not <lon>,<lat>,<zoom>")),
    }
}

fn parse_light(text: &str) -> Result<f32, String> {
    match text.parse::<f32>() {
        Ok(light) if (0.0..=1.0).contains(&light) => Ok(light),
        _ => Err(format!("{text:?} is not a number from 0 to 1")),
    }
}

fn parse_scale(text: &str) -> Result<f32, String> {
    match text.parse::<f32>() {
        Ok(scale) if scale.is_finite() && scale > 0.0 => Ok(scale),
        _ => Err(format!("{text:?} is not a positive number")),
    }
}

fn parse_size(text: &str) -> Result<Size, String> {
    let bad = || format!("{text:?} is not <width>x<height>");
    let (w, h) = text.split_once('x').ok_or_else(bad)?;
    match (w.parse(), h.parse()) {
        (Ok(width), Ok(height)) if width > 0 && height > 0 => Ok(Size { width, height }),
        _ => Err(bad()),
    }
}
