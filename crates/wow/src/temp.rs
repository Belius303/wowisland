//! CPU temperature via WMI (`Win32_PerfFormattedData_Counters_ThermalZoneInformation`).
//! Polled lazily only while a widget asks for it; stops automatically after 15 s idle.

use once_cell::sync::Lazy;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::SeqCst};
use std::time::{Duration, Instant};

static TEMP: AtomicU64 = AtomicU64::new(0);
static TEMP_WANTED: Lazy<Mutex<Instant>> = Lazy::new(|| Mutex::new(Instant::now()));
static TEMP_THREAD: AtomicBool = AtomicBool::new(false);
static TEMP_NONE: AtomicBool = AtomicBool::new(false);

pub fn get() -> Option<f32> {
    *TEMP_WANTED.lock() = Instant::now();
    if !TEMP_NONE.load(SeqCst) && !TEMP_THREAD.swap(true, SeqCst) {
        let _ = std::thread::Builder::new().name("wow-temp".into()).spawn(temp_loop);
    }
    let v = TEMP.load(SeqCst);
    (v > 0).then(|| (v as f32) / 10.0)
}

fn temp_loop() {
    use windows::core::BSTR;
    use windows::Win32::System::Com::*;
    use windows::Win32::System::Variant::VARIANT;
    use windows::Win32::System::Wmi::*;
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let svc = (|| -> windows::core::Result<IWbemServices> {
            let loc: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
            let svc = loc.ConnectServer(&BSTR::from("ROOT\\CIMV2"), &BSTR::new(), &BSTR::new(), &BSTR::new(), 0, &BSTR::new(), None)?;
            CoSetProxyBlanket(&svc, 10, 0, None, RPC_C_AUTHN_LEVEL_CALL, RPC_C_IMP_LEVEL_IMPERSONATE, None, EOAC_NONE)?;
            Ok(svc)
        })();
        let Ok(svc) = svc else {
            TEMP_THREAD.store(false, SeqCst);
            return;
        };
        loop {
            if TEMP_WANTED.lock().elapsed() > Duration::from_secs(15) {
                TEMP_THREAD.store(false, SeqCst);
                return;
            }
            if !TEMP_NONE.load(SeqCst) {
                let mut best: u32 = 0;
                if let Ok(en) = svc.ExecQuery(
                    &BSTR::from("WQL"),
                    &BSTR::from("SELECT Temperature FROM Win32_PerfFormattedData_Counters_ThermalZoneInformation"),
                    WBEM_FLAG_RETURN_IMMEDIATELY | WBEM_FLAG_FORWARD_ONLY,
                    None,
                ) {
                    loop {
                        let mut objs: [Option<IWbemClassObject>; 1] = [None];
                        let mut n = 0u32;
                        if en.Next(2000, &mut objs, &mut n).is_err() || n == 0 {
                            break;
                        }
                        let Some(o) = objs[0].take() else { break };
                        let mut v = VARIANT::default();
                        if o.Get(windows::core::w!("Temperature"), 0, &mut v, None, None).is_ok() {
                            best = best.max(variant_u32(&v));
                        }
                    }
                }
                if best > 273 && best < 393 {
                    TEMP.store(((best as f64 - 273.15) * 10.0).round() as u64, SeqCst);
                } else {
                    TEMP_NONE.store(true, SeqCst);
                    TEMP.store(0, SeqCst);
                }
            }
            std::thread::sleep(Duration::from_secs(4));
        }
    }
}

fn variant_u32(v: &windows::Win32::System::Variant::VARIANT) -> u32 {
    use windows::Win32::System::Variant::*;
    unsafe {
        let inner = &v.Anonymous.Anonymous;
        match inner.vt {
            VT_UI1 => inner.Anonymous.bVal as u32,
            VT_I4 => inner.Anonymous.lVal.max(0) as u32,
            VT_UI4 => inner.Anonymous.ulVal,
            VT_I2 => inner.Anonymous.iVal.max(0) as u32,
            VT_BSTR => inner.Anonymous.bstrVal.to_string().trim().parse().unwrap_or(0),
            _ => 0,
        }
    }
}
