mod png;

use std::error::Error;
use std::fs;
use std::path::{Path, PathBuf};
use std::pin::pin;
use std::process::ExitCode;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

use clap::{Args, Parser, Subcommand};
use kiln_pmtiles::Archive;
use mosaic::{Bubble, Camera, Image, Map, Pin, Report};
use serde_json::Value;

#[derive(Parser)]
#[command(name = "mosaic", about = "Mosaic, the map renderer")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand)]
enum Command {
    /// Render one view of an archive with a style to a PNG, with no window.
    Shot(Shot),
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
    #[arg(short = 'o')]
    out: PathBuf,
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
    let Command::Shot(shot) = Cli::parse().command;
    match run(&shot) {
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
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor::new_without_display_handle());
    let adapter = block_on(instance.request_adapter(&wgpu::RequestAdapterOptions::default()))?;
    let (device, queue) =
        block_on(adapter.request_device(&mosaic::device_descriptor(&adapter.limits())))?;
    let most = device.limits().max_texture_dimension_2d;
    if size.width > most || size.height > most {
        return Err(format!("--size is at most {most}x{most}").into());
    }

    let format = wgpu::TextureFormat::Rgba8UnormSrgb;
    let extent = wgpu::Extent3d {
        width: size.width,
        height: size.height,
        depth_or_array_layers: 1,
    };
    let texture = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("shot"),
        size: extent,
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
        view_formats: &[],
    });

    let mut map = Map::new(&device, &queue, format);
    map.resize(size.width, size.height);
    map.set_scale(shot.scale);
    let n = shot.scale.round().clamp(1.0, 3.0) as u32;
    if let Some(dir) = &shot.venues {
        let venues = Venues::load(dir, n)?;
        map.set_images(venues.images)?;
        map.set_bubble(venues.bubble);
        map.set_pins(venues.pins)?;
    }
    map.set_pins_from_zoom(shot.pins_from);
    map.set_camera(Camera {
        lon: at.lon,
        lat: at.lat,
        zoom: at.zoom,
        bearing: shot.bearing,
    });
    map.set_style(&style)?;
    map.set_border_view(shot.view.as_deref());
    map.set_light(shot.light);
    loop {
        let wants = map.requests();
        if wants.is_empty() {
            break;
        }
        for range in wants {
            map.deliver(range, archive.range(range.offset, range.len));
        }
    }
    check(map.reports())?;
    let target = texture.create_view(&Default::default());
    map.render(&target, 0.0);
    if let Some(dir) = &shot.venues {
        let asked = map.wanted();
        let (mut held, mut refused) = (0, 0);
        for name in &asked {
            let path = dir.join("pictures").join(format!("{name}@{n}x.png"));
            if !path.exists() {
                continue;
            }
            let (width, height, pixels) = read_png(&path)?;
            match map.set_picture(name, width, height, &pixels) {
                Ok(()) => held += 1,
                Err(e) => {
                    refused += 1;
                    eprintln!("mosaic: {}", Report::Pins(e));
                }
            }
        }
        map.render(&target, 0.0);
        println!(
            "own pictures: {} asked, {held} held, {refused} refused",
            asked.len()
        );
    }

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
    fs::write(out, png::encode(size.width, size.height, &pixels))
        .map_err(|e| format!("{}: {e}", out.display()))?;
    Ok(())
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
            let (width, height, pixels) =
                read_png(&dir.join("images").join(format!("{name}@{n}x.png")))?;
            images.push((
                name.clone(),
                Image {
                    width,
                    height,
                    pixels,
                    anchor,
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
            let pin = (|| {
                Some(Pin {
                    id: text("id")?,
                    lon: number("lon")?,
                    lat: number("lat")?,
                    image: text("image")?,
                    picture: text("picture"),
                    importance: number("importance")? as f32,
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

fn read_png(path: &Path) -> Result<(u32, u32, Vec<u8>), String> {
    let bytes = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    png::decode(&bytes).map_err(|e| format!("{}: {e}", path.display()))
}

fn check(reports: Vec<Report>) -> Result<(), Box<dyn Error>> {
    let mut gpu = 0;
    for report in reports {
        if let Report::Style(e) = report {
            return Err(e.into());
        }
        gpu += usize::from(matches!(report, Report::Gpu(_)));
        eprintln!("mosaic: {report}");
    }
    if gpu > 0 {
        return Err(format!("the GPU reported {gpu} errors; no image written").into());
    }
    Ok(())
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
