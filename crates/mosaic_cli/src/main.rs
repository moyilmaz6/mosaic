mod png;

use std::error::Error;
use std::fs;
use std::path::PathBuf;
use std::pin::pin;
use std::process::ExitCode;
use std::sync::mpsc;
use std::task::{Context, Poll, Waker};

use clap::{Args, Parser, Subcommand};
use kiln_pmtiles::Archive;
use mosaic::{Camera, Map, Report};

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
    map.set_camera(Camera {
        lon: at.lon,
        lat: at.lat,
        zoom: at.zoom,
        bearing: shot.bearing,
    });
    map.set_style(&style)?;
    map.set_view(shot.view.as_deref());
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
    map.render(&texture.create_view(&Default::default()));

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

fn parse_size(text: &str) -> Result<Size, String> {
    let bad = || format!("{text:?} is not <width>x<height>");
    let (w, h) = text.split_once('x').ok_or_else(bad)?;
    match (w.parse(), h.parse()) {
        (Ok(width), Ok(height)) if width > 0 && height > 0 => Ok(Size { width, height }),
        _ => Err(bad()),
    }
}
