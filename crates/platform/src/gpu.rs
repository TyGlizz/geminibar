//! The graphics card, from the counters Windows itself keeps, the ones Task Manager shows. The library of the maker says the
//! same, but takes some twenty megabytes to say it.
use crate::stats::Gpu;
use crate::util;
use std::ffi::c_void;
use std::time::Instant;
use windows::Wdk::Graphics::Direct3D::*;
use windows::Win32::Foundation::LUID;

/// A piece of the card that works on its own, and for how long it has: hundreds of nanoseconds.
struct Engine {
    id: u32,
    ran: i64,
}
pub struct Card {
    adapter: u32,
    luid: LUID,
    name: String,
    total: u64,
    engines: Vec<Engine>,
    /// The parts of its own memory, not those borrowed from the computer.
    memory: Vec<u32>,
    at: Instant,
}
impl Drop for Card {
    fn drop(&mut self) {
        close(self.adapter);
    }
}

fn close(adapter: u32) {
    let _ = unsafe { D3DKMTCloseAdapter(&D3DKMT_CLOSEADAPTER { hAdapter: adapter }) };
}
fn ask<T: Default>(adapter: u32, what: KMTQUERYADAPTERINFOTYPE, mut t: T) -> Option<T> {
    let mut q = D3DKMT_QUERYADAPTERINFO { hAdapter: adapter, Type: what, pPrivateDriverData: &mut t as *mut T as *mut c_void, PrivateDriverDataSize: size_of::<T>() as u32 };
    unsafe { D3DKMTQueryAdapterInfo(&mut q) }.is_ok().then_some(t)
}
fn count(luid: LUID, what: D3DKMT_QUERYSTATISTICS_TYPE, of: D3DKMT_QUERYSTATISTICS_0) -> Option<D3DKMT_QUERYSTATISTICS_RESULT> {
    let q = D3DKMT_QUERYSTATISTICS { Type: what, AdapterLuid: luid, Anonymous: of, ..Default::default() };
    // It is written to, whatever its type says.
    let mut q = std::cell::UnsafeCell::new(q);
    unsafe { D3DKMTQueryStatistics(q.get()) }.is_ok().then(|| q.get_mut().QueryResult)
}
fn ran(luid: LUID, id: u32) -> Option<i64> {
    let of = D3DKMT_QUERYSTATISTICS_0 { QueryNode: D3DKMT_QUERYSTATISTICS_QUERY_NODE { NodeId: id } };
    count(luid, D3DKMT_QUERYSTATISTICS_NODE, of).map(|r| unsafe { r.NodeInformation.GlobalInformation.RunningTime })
}
fn segment(luid: LUID, id: u32) -> Option<D3DKMT_QUERYSTATISTICS_SEGMENT_INFORMATION> {
    let of = D3DKMT_QUERYSTATISTICS_0 { QuerySegment: D3DKMT_QUERYSTATISTICS_QUERY_SEGMENT { SegmentId: id } };
    count(luid, D3DKMT_QUERYSTATISTICS_SEGMENT, of).map(|r| unsafe { r.SegmentInformation })
}

impl Card {
    /// The NVIDIA card with the most memory. The counters are there for others too, but nobody has compared them yet.
    pub fn open() -> Option<Card> {
        let mut all = [D3DKMT_ADAPTERINFO::default(); 16];
        let mut list = D3DKMT_ENUMADAPTERS2 { NumAdapters: all.len() as u32, pAdapters: all.as_mut_ptr() };
        if unsafe { D3DKMTEnumAdapters2(&mut list) }.is_err() {
            return None;
        }
        let mut best: Option<Card> = None;
        for a in &all[..(list.NumAdapters as usize).min(all.len())] {
            let size = ask(a.hAdapter, KMTQAITYPE_GETSEGMENTSIZE, D3DKMT_SEGMENTSIZEINFO::default()).map_or(0, |s| s.DedicatedVideoMemorySize);
            let name = ask(a.hAdapter, KMTQAITYPE_ADAPTERREGISTRYINFO, D3DKMT_ADAPTERREGISTRYINFO::default()).map_or(String::new(), |r| util::text(&r.AdapterString));
            // Whichever is not kept is closed again when it is dropped.
            let c = Card { adapter: a.hAdapter, luid: a.AdapterLuid, name, total: size, engines: vec![], memory: vec![], at: Instant::now() };
            if c.name.starts_with("NVIDIA") && c.total > best.as_ref().map_or(0, |b| b.total) {
                best = Some(c);
            }
        }
        let mut c = best?;
        c.name = c.name.trim_start_matches("NVIDIA ").into();
        let parts = count(c.luid, D3DKMT_QUERYSTATISTICS_ADAPTER, Default::default()).map(|r| unsafe { r.AdapterInformation })?;
        // What draws and what computes. Video and copying have engines of their own, which no maker counts as load.
        let kind = |id| ask(c.adapter, KMTQAITYPE_NODEMETADATA, D3DKMT_NODEMETADATA { NodeOrdinalAndAdapterIndex: id, ..Default::default() });
        c.engines = (0..parts.NodeCount)
            .filter(|id| kind(*id).is_some_and(|k| { k.NodeData.EngineType } == DXGK_ENGINE_TYPE_3D || util::text(&{ k.NodeData.FriendlyName }).starts_with("Compute")))
            .filter_map(|id| Some(Engine { id, ran: ran(c.luid, id)? }))
            .collect();
        c.memory = (0..parts.NbSegments).filter(|id| segment(c.luid, *id).is_some_and(|s| s.Aperture == 0)).collect();
        c.at = Instant::now();
        (!c.engines.is_empty() && !c.memory.is_empty()).then_some(c)
    }
    /// `None` when the driver is gone, for example while a new one is put in.
    pub fn read(&mut self) -> Option<Gpu> {
        let time = self.at.elapsed().as_nanos() as i64 / 100;
        self.at = Instant::now();
        let mut load = 0.0f32;
        for e in &mut self.engines {
            let now = ran(self.luid, e.id)?;
            load = load.max((now - e.ran) as f32 / time.max(1) as f32);
            e.ran = now;
        }
        let mut used = 0;
        for id in &self.memory {
            used += segment(self.luid, *id)?.BytesResident;
        }
        // In tenths of a degree.
        let temp = ask(self.adapter, KMTQAITYPE_ADAPTERPERFDATA, D3DKMT_ADAPTER_PERFDATA::default())?.Temperature;
        Some(Gpu { name: self.name.clone(), load: load.clamp(0.0, 1.0), temp: (temp + 5) / 10, mem_used: used.min(self.total), mem_total: self.total })
    }
}
