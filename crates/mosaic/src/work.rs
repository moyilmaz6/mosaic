use std::sync::Arc;
#[cfg(not(target_arch = "wasm32"))]
use std::sync::Mutex;
use std::sync::mpsc::{self, Receiver, Sender};
#[cfg(not(target_arch = "wasm32"))]
use std::thread;

use tessera::{Decoder, Layer, Manifest, Tile, relief_side};

use crate::globe::TileKey;
use crate::model::{self, ModelData, ModelError, Outline};
use crate::relief;
#[cfg(target_arch = "wasm32")]
use crate::wire::{self, Incoming};

#[cfg(not(target_arch = "wasm32"))]
pub(crate) const WORKERS: usize = 2;

pub(crate) enum Job {
    Tile {
        key: TileKey,
        manifest: Arc<Manifest>,
        generation: u64,
    },
    Model {
        name: String,
        srgb: bool,
        landmark: bool,
        generation: u64,
    },
}

pub(crate) enum Done {
    Tile {
        key: TileKey,
        generation: u64,
        layers: Result<Vec<Decoded>, String>,
    },
    Model {
        name: String,
        generation: u64,
        read: Result<Read, ModelError>,
    },
}

impl Done {
    // About how much installing it sends to the GPU.
    pub(crate) fn bytes(&self) -> usize {
        match self {
            Done::Tile {
                layers: Ok(layers), ..
            } => layers.iter().map(Decoded::bytes).sum(),
            Done::Model { read: Ok(read), .. } => {
                size_of_val(&read.data.vertices[..]) + size_of_val(&read.data.indices[..])
            }
            Done::Tile { .. } | Done::Model { .. } => 0,
        }
    }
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

impl Decoded {
    fn bytes(&self) -> usize {
        match self {
            Decoded::Layer(Layer::Shapes(l)) => {
                size_of_val(&l.corners[..])
                    + size_of_val(&l.classes[..])
                    + size_of_val(&l.indices[..])
            }
            Decoded::Layer(Layer::Lines(l)) => size_of_val(&l.points[..]),
            Decoded::Layer(Layer::Volumes(l)) => {
                size_of_val(&l.corners[..]) + size_of_val(&l.indices[..])
            }
            Decoded::Layer(Layer::Models(l)) => size_of_val(&l.rows[..]),
            Decoded::Layer(Layer::Labels(_) | Layer::Relief(_)) => 0,
            Decoded::Relief { texels, .. } => size_of_val(&texels[..]),
        }
    }
}

pub(crate) struct Read {
    pub(crate) data: ModelData,
    // Only for a model a landmark stands as.
    pub(crate) plan: Option<model::Plan>,
    pub(crate) outline: Outline,
}

// Decodes on `WORKERS` threads, or on the calling thread where none start; on wasm32 the host's workers decode.
pub(crate) struct Work {
    run: Run,
    done: Receiver<Done>,
    pending: usize,
}

enum Run {
    #[cfg(not(target_arch = "wasm32"))]
    Threads(Sender<(Job, Vec<u8>)>),
    #[cfg(not(target_arch = "wasm32"))]
    Inline(Worker, Sender<Done>),
    #[cfg(target_arch = "wasm32")]
    Host(Host),
}

// An encoded job for the host's workers; `all`: every worker takes it, in order before the jobs after it.
#[cfg(target_arch = "wasm32")]
pub struct HostJob {
    pub bytes: Vec<u8>,
    pub all: bool,
}

#[cfg(target_arch = "wasm32")]
struct Host {
    jobs: Vec<HostJob>,
    finished: Sender<Done>,
    manifest: Option<Arc<Manifest>>,
}

#[derive(Default)]
struct Worker {
    decoder: Decoder,
    scratch: Tile,
}

impl Work {
    pub(crate) fn new() -> Work {
        let (finished, done) = mpsc::channel();
        Work {
            run: Run::start(finished),
            done,
            pending: 0,
        }
    }

    pub(crate) fn submit(&mut self, job: Job, bytes: &[u8]) -> bool {
        let sent = match &mut self.run {
            #[cfg(not(target_arch = "wasm32"))]
            Run::Threads(jobs) => jobs.send((job, bytes.to_vec())).is_ok(),
            #[cfg(not(target_arch = "wasm32"))]
            Run::Inline(worker, finished) => finished.send(worker.run(job, bytes)).is_ok(),
            #[cfg(target_arch = "wasm32")]
            Run::Host(host) => host.submit(&job, bytes),
        };
        self.pending += usize::from(sent);
        sent
    }

    pub(crate) fn finished(&mut self) -> Option<Done> {
        let done = self.done.try_recv().ok()?;
        self.pending = self.pending.saturating_sub(1);
        Some(done)
    }

    pub(crate) fn pending(&self) -> bool {
        self.pending > 0
    }

    #[cfg(target_arch = "wasm32")]
    pub(crate) fn jobs(&mut self) -> Vec<HostJob> {
        let Run::Host(host) = &mut self.run;
        std::mem::take(&mut host.jobs)
    }

    // False when the reply cannot be read; its job then counts as finished.
    #[cfg(target_arch = "wasm32")]
    pub(crate) fn done(&mut self, bytes: &[u8]) -> bool {
        let Run::Host(host) = &self.run;
        let done = wire::done(bytes);
        let read = done.is_some();
        if !done.is_some_and(|done| host.finished.send(done).is_ok()) {
            self.pending = self.pending.saturating_sub(1);
        }
        read
    }
}

impl Run {
    #[cfg(not(target_arch = "wasm32"))]
    fn start(finished: Sender<Done>) -> Run {
        let (jobs, queue) = mpsc::channel();
        let queue = Arc::new(Mutex::new(queue));
        let mut started = 0;
        for _ in 0..WORKERS {
            let (queue, finished) = (Arc::clone(&queue), finished.clone());
            let spawned = thread::Builder::new()
                .name("mosaic-work".to_owned())
                .spawn(move || work(&queue, &finished));
            started += usize::from(spawned.is_ok());
        }
        match started {
            0 => Run::Inline(Worker::default(), finished),
            _ => Run::Threads(jobs),
        }
    }

    #[cfg(target_arch = "wasm32")]
    fn start(finished: Sender<Done>) -> Run {
        Run::Host(Host {
            jobs: Vec::new(),
            finished,
            manifest: None,
        })
    }
}

#[cfg(target_arch = "wasm32")]
impl Host {
    fn submit(&mut self, job: &Job, bytes: &[u8]) -> bool {
        if let Job::Tile {
            manifest,
            generation,
            ..
        } = job
            && !self
                .manifest
                .as_ref()
                .is_some_and(|sent| Arc::ptr_eq(sent, manifest))
        {
            let Ok(json) = manifest.to_json() else {
                return false;
            };
            self.jobs.push(HostJob {
                bytes: wire::manifest(*generation, &json),
                all: true,
            });
            self.manifest = Some(Arc::clone(manifest));
        }
        self.jobs.push(HostJob {
            bytes: wire::job(job, bytes),
            all: false,
        });
        true
    }
}

#[cfg(not(target_arch = "wasm32"))]
fn work(queue: &Mutex<Receiver<(Job, Vec<u8>)>>, finished: &Sender<Done>) {
    let mut worker = Worker::default();
    loop {
        let job = queue.lock().ok().and_then(|jobs| jobs.recv().ok());
        let Some((job, bytes)) = job else {
            return;
        };
        if finished.send(worker.run(job, &bytes)).is_err() {
            return;
        }
    }
}

// One host worker's decoder: takes encoded jobs, returns encoded results.
#[cfg(target_arch = "wasm32")]
#[derive(Default)]
pub struct HostWorker {
    worker: Worker,
    manifest: Option<(u64, Result<Arc<Manifest>, String>)>,
}

#[cfg(target_arch = "wasm32")]
impl HostWorker {
    pub fn new() -> HostWorker {
        HostWorker::default()
    }

    // The encoded result, none for a job every worker takes; empty bytes for a job that cannot be read.
    pub fn run(&mut self, job: &[u8]) -> Option<Vec<u8>> {
        let done = match wire::incoming(job) {
            None => return Some(Vec::new()),
            Some(Incoming::Manifest { generation, json }) => {
                let manifest = Manifest::from_json(json)
                    .map(Arc::new)
                    .map_err(|e| format!("the decoding worker cannot read the manifest: {e}"));
                self.manifest = Some((generation, manifest));
                return None;
            }
            Some(Incoming::Tile {
                key,
                generation,
                bytes,
            }) => match &self.manifest {
                Some((held, Ok(manifest))) if *held == generation => self.worker.run(
                    Job::Tile {
                        key,
                        manifest: Arc::clone(manifest),
                        generation,
                    },
                    bytes,
                ),
                Some((held, Err(why))) if *held == generation => Done::Tile {
                    key,
                    generation,
                    layers: Err(why.clone()),
                },
                _ => Done::Tile {
                    key,
                    generation,
                    layers: Err("the decoding worker holds no manifest for this archive".to_owned()),
                },
            },
            Some(Incoming::Model(job, bytes)) => self.worker.run(job, bytes),
        };
        Some(wire::encode_done(&done))
    }
}

impl Worker {
    fn run(&mut self, job: Job, bytes: &[u8]) -> Done {
        match job {
            Job::Tile {
                key,
                manifest,
                generation,
            } => {
                let layers = self
                    .decoder
                    .decode(bytes, &manifest, &mut self.scratch)
                    .map(|()| {
                        self.scratch
                            .layers
                            .drain(..)
                            .filter_map(|layer| decoded(layer, &manifest))
                            .collect()
                    })
                    .map_err(|e| e.to_string());
                Done::Tile {
                    key,
                    generation,
                    layers,
                }
            }
            Job::Model {
                name,
                srgb,
                landmark,
                generation,
            } => {
                let read = model::read(bytes, srgb).map(|data| Read {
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
