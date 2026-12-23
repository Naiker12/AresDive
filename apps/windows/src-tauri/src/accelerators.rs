// Copyright (c) 2026 Naiker Codes (https://naiker.codes)
// SPDX-License-Identifier: MIT
use std::time::Instant;
use windows::{
    core::{w, GUID, PCWSTR},
    Win32::{Foundation::LUID, Graphics::DXCore::*, System::Performance::*},
};
// dxcore_interface.h. The Rust bindings omit the newer hardware GUID and engine state.
const NPU: GUID = GUID::from_u128(0xd46140c4_add7_451b_9e56_06fe8c3b58ed);
const RUN_TIME: DXCoreAdapterState = DXCoreAdapterState(4);
struct Neural {
    adapter: IDXCoreAdapter,
    id: String,
    start: Instant,
    times: Vec<u64>,
}
fn runtime(a: &IDXCoreAdapter, engine: u32) -> Option<u64> {
    // DXCoreEngineQueryInput (physical adapter 0, engine, PID ignored for aggregate queries).
    let input = [0u32, engine, 0];
    let mut output = [0u64; 2];
    unsafe {
        a.QueryState(
            RUN_TIME,
            12,
            Some(input.as_ptr().cast()),
            16,
            output.as_mut_ptr().cast(),
        )
        .ok()?
    }
    Some(output[0])
}
fn neural() -> Option<Vec<Neural>> {
    unsafe {
        let factory: IDXCoreAdapterFactory = DXCoreCreateAdapterFactory().ok()?;
        let list: IDXCoreAdapterList = factory.CreateAdapterList(&[NPU]).ok()?;
        let mut found = vec![];
        for i in 0..list.GetAdapterCount() {
            let adapter: IDXCoreAdapter = list.GetAdapter(i).ok()?;
            let mut luid = LUID::default();
            adapter
                .GetProperty(
                    InstanceLuid,
                    size_of::<LUID>(),
                    std::ptr::addr_of_mut!(luid).cast(),
                )
                .ok()?;
            let id = format!("0x{:08x}_0x{:08x}_", luid.HighPart, luid.LowPart);
            let start = Instant::now();
            let times = (0..128).map_while(|idx| runtime(&adapter, idx)).collect();
            found.push(Neural {
                adapter,
                id,
                start,
                times,
            })
        }
        Some(found)
    }
}
struct Query(PDH_HQUERY);
impl Drop for Query {
    fn drop(&mut self) {
        unsafe {
            PdhCloseQuery(self.0);
        }
    }
}
fn engines() -> Option<std::collections::HashMap<String, f64>> {
    unsafe {
        let mut query = Query(PDH_HQUERY::default());
        let mut counter = PDH_HCOUNTER::default();
        if PdhOpenQueryW(PCWSTR::null(), 0, &mut query.0) != 0
            || PdhAddEnglishCounterW(
                query.0,
                w!(r"\GPU Engine(*)\Utilization Percentage"),
                0,
                &mut counter,
            ) != 0
            || PdhCollectQueryData(query.0) != 0
        {
            return None;
        }
        std::thread::sleep(std::time::Duration::from_millis(450));
        if PdhCollectQueryData(query.0) != 0 {
            return None;
        }
        let (mut size, mut count) = (0, 0);
        PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, None);
        if size == 0 {
            return None;
        }
        let mut buf = vec![0u64; (size as usize).div_ceil(8)];
        let p = buf.as_mut_ptr().cast::<PDH_FMT_COUNTERVALUE_ITEM_W>();
        if PdhGetFormattedCounterArrayW(counter, PDH_FMT_DOUBLE, &mut size, &mut count, Some(p))
            != 0
        {
            return None;
        }
        // Each instance is a process on one physical engine. Aggregate before taking the busiest engine.
        let mut engines = std::collections::HashMap::<String, f64>::new();
        for item in std::slice::from_raw_parts(p, count as usize) {
            if item.FmtValue.CStatus > 1 {
                continue;
            }
            let name = item.szName.to_string().ok()?;
            let value = item.FmtValue.Anonymous.doubleValue;
            if let Some((_, engine)) = name.split_once("_luid_") {
                if value.is_finite() {
                    *engines.entry(engine.to_owned()).or_default() += value;
                }
            }
        }
        Some(engines)
    }
}

#[derive(Debug, serde::Serialize)]
pub struct Sample {
    pub gpu: Option<f64>,
    pub npu: Option<f64>,
    pub detected: Option<bool>,
    pub gpu_name: Option<String>,
    pub npu_name: Option<String>,
}
fn adapter_name(adapter: &IDXCoreAdapter) -> Option<String> {
    unsafe {
        let size = adapter.GetPropertySize(DriverDescription).ok()?;
        if size == 0 || size > 512 {
            return None;
        }
        let mut buf = vec![0u8; size];
        adapter
            .GetProperty(DriverDescription, size, buf.as_mut_ptr().cast())
            .ok()?;
        let nul = buf.iter().position(|&b| b == 0).unwrap_or(buf.len());
        let name = String::from_utf8_lossy(&buf[..nul]).trim().to_string();
        (!name.is_empty()).then_some(name)
    }
}
fn primary_gpu_name() -> Option<String> {
    unsafe {
        let factory: IDXCoreAdapterFactory = DXCoreCreateAdapterFactory().ok()?;
        let list: IDXCoreAdapterList = factory
            .CreateAdapterList(&[DXCORE_ADAPTER_ATTRIBUTE_D3D11_GRAPHICS])
            .ok()?;
        let mut fallback = None;
        for i in 0..list.GetAdapterCount() {
            let Ok(adapter) = list.GetAdapter::<IDXCoreAdapter>(i) else {
                continue;
            };
            let mut is_hardware = 0u8;
            let _ = adapter.GetProperty(
                IsHardware,
                size_of::<u8>(),
                std::ptr::addr_of_mut!(is_hardware).cast(),
            );
            let name = adapter_name(&adapter);
            if is_hardware != 0 && name.is_some() {
                return name;
            }
            if fallback.is_none() {
                fallback = name;
            }
        }
        fallback
    }
}
fn utilization(start: u64, end: u64, elapsed: u128) -> Option<f64> {
    if elapsed == 0 {
        return None;
    }
    Some((100. * end.checked_sub(start)? as f64 / elapsed as f64).min(100.))
}
pub(crate) fn sample() -> Sample {
    let devices = neural();
    let detected = devices.as_ref().map(|d| !d.is_empty());
    let devices = devices.unwrap_or_default();
    let npu_name = devices.first().and_then(|d| adapter_name(&d.adapter));
    let gpu_name = primary_gpu_name();
    let mut result = Sample {
        gpu: None,
        npu: None,
        detected,
        gpu_name,
        npu_name,
    };
    let counters = engines().unwrap_or_default();
    for (engine, value) in counters {
        let slot = if devices
            .iter()
            .any(|d| engine.to_lowercase().starts_with(&d.id))
        {
            &mut result.npu
        } else {
            &mut result.gpu
        };
        *slot = Some(slot.unwrap_or_default().max(value.clamp(0., 100.)));
    }
    for d in devices {
        let elapsed = d.start.elapsed().as_micros();
        if elapsed < 100_000 {
            std::thread::sleep(std::time::Duration::from_millis(450));
        }
        for (idx, first) in d.times.into_iter().enumerate() {
            if let Some(value) = runtime(&d.adapter, idx as u32)
                .and_then(|end| utilization(first, end, d.start.elapsed().as_micros()))
            {
                result.npu = Some(result.npu.unwrap_or_default().max(value));
            }
        }
    }
    result
}
#[tauri::command]
pub async fn accelerator_sample() -> Result<Sample, String> {
    tauri::async_runtime::spawn_blocking(sample)
        .await
        .map_err(|_| "No se pudieron consultar los aceleradores".into())
}
#[test]
fn desktop_accelerators() {
    assert_eq!(utilization(100, 250, 500), Some(30.));
    assert_eq!(utilization(250, 100, 500), None);
    let s = sample();
    println!("{s:?}");
    if s.detected != Some(true) {
        assert!(s.npu.is_none())
    }
    for n in [s.gpu, s.npu].into_iter().flatten() {
        assert!((0.0..=100.0).contains(&n))
    }
}
