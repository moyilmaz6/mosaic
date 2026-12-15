use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::thread;

use tessera::{Decoder, Layer, Manifest, Tile, relief_side};

use crate::globe::TileKey;
use crate::model::{self, ModelData, ModelError, Outline};
use crate::relief;

pub(crate) const WORKERS: usize = 2;

pub(crate) enum Job {
    Tile {
        key: TileKey,
        bytes: Vec<u8>,
        manifest: Arc<Manifest>,
        generation: u64,
    },
    Model {
        name: String,
        bytes: Vec<u8>,
        srgb: bool,
        landmark: bool,
        generation: u64,
    },
}

pub(crate) enum Done {
    Tile {
        key: TileKey,
        generation: u64,
        layers: Result<Vec<Decoded>, tessera::Error>,
    },
    Model {
        name: String,
        generation: u64,
        read: Result<Read, ModelError>,
    },
}

pub(crate) enum Decoded {
    Layer(Layer),
    Relief {
        layer: u16,
        texels: Vec<u16>,
        side: u32,
        base: f32,
    },
}

pub(crate) struct Read {
    pub(crate) data: ModelData,
    // Only for a model a landmark stands as.
    pub(crate) plan: Option<model::Plan>,
    pub(crate) outline: Outline,
}

// Decodes on `WORKERS` threads, or on the calling thread where none start, as on wasm32.
pub(crate) struct Work {
    run: Run,
    done: Receiver<Done>,
    pending: usize,
}

enum Run {
    Threads(Sender<Job>),
    Inline(Worker, Sender<Done>),
}

#[derive(Default)]
struct Worker {
    decoder: Decoder,
    scratch: Tile,
}

impl Work {
    pub(crate) fn new() -> Work {
        let (finished, done) = mpsc::channel();
        let (jobs, queue) = mpsc::channel();
        let queue = Arc::new(Mutex::new(queue));
        let threads = if cfg!(target_arch = "wasm32") {
            0
        } else {
            WORKERS
        };
        let mut started = 0;
        for _ in 0..threads {
            let (queue, finished) = (Arc::clone(&queue), finished.clone());
            let spawned = thread::Builder::new()
                .name("mosaic-work".to_owned())
                .spawn(move || work(&queue, &finished));
            started += usize::from(spawned.is_ok());
        }
        let run = match started {
            0 => Run::Inline(Worker::default(), finished),
            _ => Run::Threads(jobs),
        };
        Work {
            run,
            done,
            pending: 0,
        }
    }

    pub(crate) fn submit(&mut self, job: Job) -> bool {
        let sent = match &mut self.run {
            Run::Threads(jobs) => jobs.send(job).is_ok(),
            Run::Inline(worker, finished) => finished.send(worker.run(job)).is_ok(),
        };
        self.pending += usize::from(sent);
        sent
    }

    pub(crate) fn finished(&mut self) -> Vec<Done> {
        let done: Vec<Done> = self.done.try_iter().collect();
        self.pending -= done.len();
        done
    }

    pub(crate) fn pending(&self) -> bool {
        self.pending > 0
    }
}

fn work(queue: &Mutex<Receiver<Job>>, finished: &Sender<Done>) {
    let mut worker = Worker::default();
    loop {
        let job = queue.lock().ok().and_then(|jobs| jobs.recv().ok());
        let Some(job) = job else {
            return;
        };
        if finished.send(worker.run(job)).is_err() {
            return;
        }
    }
}

impl Worker {
    fn run(&mut self, job: Job) -> Done {
        match job {
            Job::Tile {
                key,
                bytes,
                manifest,
                generation,
            } => {
                let layers = self
                    .decoder
                    .decode(&bytes, &manifest, &mut self.scratch)
                    .map(|()| {
                        self.scratch
                            .layers
                            .drain(..)
                            .filter_map(|layer| decoded(layer, &manifest))
                            .collect()
                    });
                Done::Tile {
                    key,
                    generation,
                    layers,
                }
            }
            Job::Model {
                name,
                bytes,
                srgb,
                landmark,
                generation,
            } => {
                let read = model::read(&bytes, srgb).map(|data| Read {
                    plan: landmark.then(|| model::plan(&data)),
                    outline: model::outline(&data),
                    data,
                });
                Done::Model {
                    name,
                    generation,
                    read,
                }
            }
        }
    }
}

fn decoded(layer: Layer, manifest: &Manifest) -> Option<Decoded> {
    let Layer::Relief(l) = layer else {
        return Some(Decoded::Layer(layer));
    };
    let cells = manifest.layers[usize::from(l.layer)].cells?;
    let (texels, base) = relief::texels(&l.heights);
    Some(Decoded::Relief {
        layer: l.layer,
        texels,
        side: relief_side(cells) as u32,
        base,
    })
}
