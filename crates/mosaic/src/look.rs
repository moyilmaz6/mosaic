use tessera::Manifest;

use crate::gpu::{CLASSES, Gpu, Table};
use crate::style::{End, Paint, Style, StyleError};

pub(crate) struct Look {
    style: Style,
    base: Table,
    pub layers: Vec<LayerLook>,
}

pub(crate) struct LayerLook {
    pub layer: usize,
    style: usize,
    plain: Vec<Option<usize>>,
    shows: Vec<Option<usize>>,
    pub edges: bool,
    pub table: Table,
}

impl Look {
    pub(crate) fn new(gpu: &Gpu, style: Style) -> Look {
        Look {
            style,
            base: gpu.table(false),
            layers: Vec::new(),
        }
    }

    pub(crate) fn base(&self) -> &wgpu::BindGroup {
        &self.base.group
    }

    pub(crate) fn bind(
        &mut self,
        gpu: &Gpu,
        manifest: &Manifest,
        view: Option<&str>,
    ) -> Result<(), StyleError> {
        self.layers = self
            .style
            .bind(manifest)?
            .into_iter()
            .map(|b| LayerLook {
                layer: b.layer,
                style: b.style,
                shows: b.classes.clone(),
                plain: b.classes,
                edges: false,
                table: gpu.table(matches!(self.style.layers[b.style].paint, Paint::Line(_))),
            })
            .collect();
        self.set_view(manifest, view);
        Ok(())
    }

    // Applies the country's view table to every layer with view classes; `None` shows each as its no-view class.
    pub(crate) fn set_view(&mut self, manifest: &Manifest, view: Option<&str>) {
        let tables = view.and_then(|c| manifest.views.get(c));
        for l in &mut self.layers {
            let info = &manifest.layers[l.layer];
            let table = tables.and_then(|t| t.get(&info.name));
            let index = |name: &String| info.classes.iter().position(|c| c == name);
            l.shows = info
                .classes
                .iter()
                .zip(&l.plain)
                .map(|(class, &plain)| {
                    let Some(base) = info.disputed.get(class) else {
                        return plain;
                    };
                    let target = match table {
                        Some(t) => t.get(class).and_then(Option::as_ref),
                        None => Some(base),
                    };
                    target.and_then(index).and_then(|i| l.plain[i])
                })
                .collect();
        }
    }

    // Evaluates every table at the camera's zoom and the light, writes them in place, and gives the clear colour; style pixels are points, drawn at `scale` device pixels each.
    pub(crate) fn paint(&mut self, gpu: &Gpu, zoom: f64, light: f32, scale: f32) -> [f32; 4] {
        let z = zoom as f32;
        let colours = self.style.blend(light);
        let s = &self.style;
        let mut rows = vec![[0.0; 4]; CLASSES];
        for (row, stops) in rows.iter_mut().zip([&s.globe, &s.north_cap, &s.south_cap]) {
            *row = gpu.colour(stops.colour(z, &colours));
        }
        gpu.write(&self.base, &rows);
        let along_per_point = (19.0 - zoom).exp2();
        for l in &mut self.layers {
            match &s.layers[l.style].paint {
                Paint::Fill(fills) => {
                    let values: Vec<[f32; 4]> = fills
                        .iter()
                        .map(|f| gpu.colour(f.colour(z, &colours)))
                        .collect();
                    let mut rows = vec![[0.0; 4]; CLASSES];
                    for (row, shows) in rows.iter_mut().zip(&l.shows) {
                        if let Some(i) = shows {
                            *row = values[*i];
                        }
                    }
                    gpu.write(&l.table, &rows);
                }
                Paint::Line(lines) => {
                    let values: Vec<[[f32; 4]; 3]> = lines
                        .iter()
                        .map(|line| {
                            let [r, g, b, _] = gpu.colour(line.colour.colour(z, &colours));
                            let end = match line.end {
                                End::Round => 0.0,
                                End::Butt => 1.0,
                                End::Square => 2.0,
                            };
                            let (edge, width) = match &line.edge {
                                Some((w, c)) => {
                                    (gpu.colour(c.colour(z, &colours)), w.at(z) * scale)
                                }
                                None => ([0.0; 4], 0.0),
                            };
                            let (on, inv, high) = match &line.dash {
                                Some([on, off]) => {
                                    let (on, off) = (f64::from(on.at(z)), f64::from(off.at(z)));
                                    let period = (on + off) * along_per_point;
                                    (
                                        (on / (on + off)) as f32,
                                        (1.0 / period) as f32,
                                        (65536.0 / period).fract() as f32,
                                    )
                                }
                                None => (1.0, 0.0, 0.0),
                            };
                            [
                                [r, g, b, end],
                                [edge[0], edge[1], edge[2], width],
                                [line.width.at(z) / 2.0 * scale, on, inv, high],
                            ]
                        })
                        .collect();
                    let mut rows = vec![[0.0; 4]; 3 * CLASSES];
                    l.edges = false;
                    for (row, shows) in rows.as_chunks_mut::<3>().0.iter_mut().zip(&l.shows) {
                        if let Some(i) = shows {
                            *row = values[*i];
                            l.edges |= row[1][3] > 0.0 && row[2][0] > 0.0;
                        }
                    }
                    gpu.write(&l.table, &rows);
                }
            }
        }
        gpu.colour(s.space.colour(z, &colours))
    }
}
