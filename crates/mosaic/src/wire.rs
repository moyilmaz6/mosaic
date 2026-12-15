use bytemuck::Pod;
use tessera::{
    Candidate, LabelLayer, Layer, LineLayer, ModelLayer, ReliefLayer, ShapeLayer, Texts,
    VolumeLayer,
};

use crate::globe::TileKey;
use crate::model::{ModelData, ModelError, Outline, Plan, Slab};
use crate::work::{Decoded, Done, Job, Read};

const MANIFEST: u8 = 0;
const TILE: u8 = 1;
const MODEL: u8 = 2;

const SHAPES: u8 = 0;
const LINES: u8 = 1;
const LABELS: u8 = 2;
const VOLUMES: u8 = 3;
const MODELS: u8 = 4;
const RELIEF: u8 = 5;
const TEXELS: u8 = 6;

pub(crate) enum Incoming<'a> {
    Manifest {
        generation: u64,
        json: &'a [u8],
    },
    Tile {
        key: TileKey,
        generation: u64,
        bytes: &'a [u8],
    },
    Model(Job, &'a [u8]),
}

pub(crate) fn manifest(generation: u64, json: &[u8]) -> Vec<u8> {
    let mut out = Out::default();
    out.put(MANIFEST);
    out.put(generation);
    out.0.extend_from_slice(json);
    out.0
}

pub(crate) fn job(job: &Job, bytes: &[u8]) -> Vec<u8> {
    let mut out = Out::default();
    match job {
        Job::Tile {
            key, generation, ..
        } => {
            out.put(TILE);
            out.key(*key);
            out.put(*generation);
        }
        Job::Model {
            name,
            srgb,
            landmark,
            generation,
        } => {
            out.put(MODEL);
            out.text(name);
            out.put(u8::from(*srgb));
            out.put(u8::from(*landmark));
            out.put(*generation);
        }
    }
    out.0.extend_from_slice(bytes);
    out.0
}

pub(crate) fn incoming(bytes: &[u8]) -> Option<Incoming<'_>> {
    let mut r = In(bytes);
    Some(match r.take::<u8>()? {
        MANIFEST => Incoming::Manifest {
            generation: r.take()?,
            json: r.rest(),
        },
        TILE => Incoming::Tile {
            key: r.key()?,
            generation: r.take()?,
            bytes: r.rest(),
        },
        MODEL => Incoming::Model(
            Job::Model {
                name: r.text()?,
                srgb: r.flag()?,
                landmark: r.flag()?,
                generation: r.take()?,
            },
            r.rest(),
        ),
        _ => return None,
    })
}

pub(crate) fn encode_done(done: &Done) -> Vec<u8> {
    let mut out = Out::default();
    match done {
        Done::Tile {
            key,
            generation,
            layers,
        } => {
            out.put(TILE);
            out.key(*key);
            out.put(*generation);
            match layers {
                Ok(layers) => {
                    out.put(0u8);
                    out.list(layers, Out::decoded);
                }
                Err(why) => {
                    out.put(1u8);
                    out.text(why);
                }
            }
        }
        Done::Model {
            name,
            generation,
            read,
        } => {
            out.put(MODEL);
            out.text(name);
            out.put(*generation);
            match read {
                Ok(read) => {
                    out.put(0u8);
                    out.read(read);
                }
                Err(why) => {
                    out.put(1u8);
                    out.text(&why.0);
                }
            }
        }
    }
    out.0
}

pub(crate) fn done(bytes: &[u8]) -> Option<Done> {
    let mut r = In(bytes);
    let done = match r.take::<u8>()? {
        TILE => Done::Tile {
            key: r.key()?,
            generation: r.take()?,
            layers: match r.flag()? {
                false => Ok(r.list(In::decoded)?),
                true => Err(r.text()?),
            },
        },
        MODEL => Done::Model {
            name: r.text()?,
            generation: r.take()?,
            read: match r.flag()? {
                false => Ok(r.read()?),
                true => Err(ModelError(r.text()?)),
            },
        },
        _ => return None,
    };
    r.0.is_empty().then_some(done)
}

#[derive(Default)]
struct Out(Vec<u8>);

impl Out {
    fn put<T: Pod>(&mut self, value: T) {
        self.0.extend_from_slice(bytemuck::bytes_of(&value));
    }

    fn count(&mut self, n: usize) {
        self.put(n as u32);
    }

    fn pods<T: Pod>(&mut self, values: &[T]) {
        self.count(values.len());
        self.0.extend_from_slice(bytemuck::cast_slice(values));
    }

    fn text(&mut self, text: &str) {
        self.pods(text.as_bytes());
    }

    fn key(&mut self, key: TileKey) {
        self.put(key.z);
        self.put(key.x);
        self.put(key.y);
    }

    fn list<T>(&mut self, items: &[T], mut item: impl FnMut(&mut Out, &T)) {
        self.count(items.len());
        for i in items {
            item(self, i);
        }
    }

    fn decoded(&mut self, decoded: &Decoded) {
        match decoded {
            Decoded::Layer(Layer::Shapes(l)) => {
                self.put(SHAPES);
                self.put(l.layer);
                self.pods(&l.corners);
                self.pods(&l.classes);
                self.pods(&l.indices);
            }
            Decoded::Layer(Layer::Lines(l)) => {
                self.put(LINES);
                self.put(l.layer);
                self.pods(&l.points);
            }
            Decoded::Layer(Layer::Labels(l)) => {
                self.put(LABELS);
                self.put(l.layer);
                self.list(&l.candidates, Out::candidate);
                self.pods(&l.path);
                self.list(&l.texts, |out, t| {
                    out.pods(&t.at);
                    out.pods(&t.ends);
                    out.pods(&t.bytes);
                });
            }
            Decoded::Layer(Layer::Volumes(l)) => {
                self.put(VOLUMES);
                self.put(l.layer);
                self.pods(&l.corners);
                self.pods(&l.indices);
            }
            Decoded::Layer(Layer::Models(l)) => {
                self.put(MODELS);
                self.put(l.layer);
                self.pods(&l.rows);
            }
            Decoded::Layer(Layer::Relief(l)) => {
                self.put(RELIEF);
                self.put(l.layer);
                self.pods(&l.heights);
            }
            Decoded::Relief {
                layer,
                texels,
                side,
                base,
            } => {
                self.put(TEXELS);
                self.put(*layer);
                self.pods(texels);
                self.put(*side);
                self.put(*base);
            }
        }
    }

    fn candidate(&mut self, c: &Candidate) {
        self.put(c.id);
        self.put(c.rank);
        self.put(c.at);
        self.put(c.path);
        self.put(c.class);
        self.put(c.local);
    }

    fn read(&mut self, read: &Read) {
        self.pods(&read.data.vertices);
        self.pods(&read.data.indices);
        match &read.plan {
            None => self.put(0u8),
            Some(plan) => {
                self.put(1u8);
                self.put(plan.min);
                self.put(plan.max);
                self.put(plan.cell);
                self.pods(&plan.bits);
            }
        }
        self.list(&read.outline.slabs, |out, s| {
            out.put(s.low);
            out.put(s.high);
            out.pods(&s.ring);
        });
    }
}

struct In<'a>(&'a [u8]);

impl<'a> In<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn rest(&mut self) -> &'a [u8] {
        std::mem::take(&mut self.0)
    }

    fn take<T: Pod>(&mut self) -> Option<T> {
        self.bytes(size_of::<T>()).map(bytemuck::pod_read_unaligned)
    }

    fn flag(&mut self) -> Option<bool> {
        match self.take::<u8>()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn count(&mut self) -> Option<usize> {
        self.take::<u32>().map(|n| n as usize)
    }

    fn pods<T: Pod>(&mut self) -> Option<Vec<T>> {
        let n = self.count()?;
        let bytes = self.bytes(n.checked_mul(size_of::<T>())?)?;
        let mut values = vec![T::zeroed(); n];
        bytemuck::cast_slice_mut::<T, u8>(&mut values).copy_from_slice(bytes);
        Some(values)
    }

    fn text(&mut self) -> Option<String> {
        String::from_utf8(self.pods()?).ok()
    }

    fn key(&mut self) -> Option<TileKey> {
        Some(TileKey {
            z: self.take()?,
            x: self.take()?,
            y: self.take()?,
        })
    }

    fn list<T>(&mut self, mut item: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.count()?;
        (0..n).map(|_| item(self)).collect()
    }

    fn decoded(&mut self) -> Option<Decoded> {
        let kind = self.take::<u8>()?;
        let layer = self.take::<u16>()?;
        let layer = match kind {
            SHAPES => Layer::Shapes(ShapeLayer {
                layer,
                corners: self.pods()?,
                classes: self.pods()?,
                indices: self.pods()?,
            }),
            LINES => Layer::Lines(LineLayer {
                layer,
                points: self.pods()?,
            }),
            LABELS => Layer::Labels(LabelLayer {
                layer,
                candidates: self.list(In::candidate)?,
                path: self.pods()?,
                texts: self.list(|r| {
                    Some(Texts {
                        at: r.pods()?,
                        ends: r.pods()?,
                        bytes: r.pods()?,
                    })
                })?,
            }),
            VOLUMES => Layer::Volumes(VolumeLayer {
                layer,
                corners: self.pods()?,
                indices: self.pods()?,
            }),
            MODELS => Layer::Models(ModelLayer {
                layer,
                rows: self.pods()?,
            }),
            RELIEF => Layer::Relief(ReliefLayer {
                layer,
                heights: self.pods()?,
            }),
            TEXELS => {
                return Some(Decoded::Relief {
                    layer,
                    texels: self.pods()?,
                    side: self.take()?,
                    base: self.take()?,
                });
            }
            _ => return None,
        };
        Some(Decoded::Layer(layer))
    }

    fn candidate(&mut self) -> Option<Candidate> {
        Some(Candidate {
            id: self.take()?,
            rank: self.take()?,
            at: self.take()?,
            path: self.take()?,
            class: self.take()?,
            local: self.take()?,
        })
    }

    fn read(&mut self) -> Option<Read> {
        Some(Read {
            data: ModelData {
                vertices: self.pods()?,
                indices: self.pods()?,
            },
            plan: match self.flag()? {
                false => None,
                true => Some(Plan {
                    min: self.take()?,
                    max: self.take()?,
                    cell: self.take()?,
                    bits: self.pods()?,
                }),
            },
            outline: Outline {
                slabs: self.list(|r| {
                    Some(Slab {
                        low: r.take()?,
                        high: r.take()?,
                        ring: r.pods()?,
                    })
                })?,
            },
        })
    }
}
