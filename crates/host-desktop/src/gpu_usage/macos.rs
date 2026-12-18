use std::ffi::{c_char, c_void, CStr};
use std::ptr;

use objc2::runtime::AnyObject;

use super::GpuUsage;

type CFAllocatorRef = *const c_void;
type CFArrayRef = *const c_void;
type CFDictionaryRef = *const c_void;
type CFIndex = isize;
type CFNumberRef = *const c_void;
type CFStringRef = *const c_void;
type CFTypeID = usize;
type CFTypeRef = *const c_void;
type IOHIDEventRef = *mut c_void;
type IOHIDEventSystemClientRef = *mut c_void;
type IOHIDServiceClientRef = *mut c_void;
type IoIterator = u32;
type IoObject = u32;
type KernReturn = i32;

const KERN_SUCCESS: KernReturn = 0;
const K_CF_STRING_ENCODING_UTF8: u32 = 0x0800_0100;
const K_CF_NUMBER_SINT32_TYPE: CFIndex = 3;
const K_CF_NUMBER_SINT64_TYPE: CFIndex = 4;
const K_IOHID_EVENT_TYPE_TEMPERATURE: i64 = 15;
const K_IOHID_EVENT_FIELD_TEMPERATURE_LEVEL: i32 = 15 << 16;
const APPLE_VENDOR_USAGE_PAGE: i32 = 0xff00;
const APPLE_VENDOR_TEMPERATURE_USAGE: i32 = 5;

#[link(name = "CoreFoundation", kind = "framework")]
extern "C" {
    static kCFAllocatorDefault: CFAllocatorRef;
    static kCFTypeDictionaryKeyCallBacks: c_void;
    static kCFTypeDictionaryValueCallBacks: c_void;

    fn CFRelease(cf: CFTypeRef);
    fn CFGetTypeID(cf: CFTypeRef) -> CFTypeID;
    fn CFStringGetTypeID() -> CFTypeID;
    fn CFNumberGetTypeID() -> CFTypeID;
    fn CFDictionaryGetTypeID() -> CFTypeID;
    fn CFStringCreateWithBytes(
        alloc: CFAllocatorRef,
        bytes: *const u8,
        num_bytes: CFIndex,
        encoding: u32,
        is_external_representation: u8,
    ) -> CFStringRef;
    fn CFStringGetCString(
        the_string: CFStringRef,
        buffer: *mut c_char,
        buffer_size: CFIndex,
        encoding: u32,
    ) -> u8;
    fn CFNumberCreate(
        allocator: CFAllocatorRef,
        the_type: CFIndex,
        value_ptr: *const c_void,
    ) -> CFNumberRef;
    fn CFNumberGetValue(number: CFNumberRef, the_type: CFIndex, value_ptr: *mut c_void) -> u8;
    fn CFDictionaryCreate(
        allocator: CFAllocatorRef,
        keys: *const CFTypeRef,
        values: *const CFTypeRef,
        num_values: CFIndex,
        key_callbacks: *const c_void,
        value_callbacks: *const c_void,
    ) -> CFDictionaryRef;
    fn CFDictionaryGetValue(the_dict: CFDictionaryRef, key: CFTypeRef) -> CFTypeRef;
    fn CFArrayGetCount(the_array: CFArrayRef) -> CFIndex;
    fn CFArrayGetValueAtIndex(the_array: CFArrayRef, idx: CFIndex) -> CFTypeRef;
}

#[link(name = "IOKit", kind = "framework")]
extern "C" {
    fn IOServiceMatching(name: *const c_char) -> *mut c_void;
    fn IOServiceGetMatchingServices(
        main_port: u32,
        matching: *mut c_void,
        existing: *mut IoIterator,
    ) -> KernReturn;
    fn IOIteratorNext(iterator: IoIterator) -> IoObject;
    fn IOObjectRelease(object: IoObject) -> KernReturn;
    fn IORegistryEntryCreateCFProperty(
        entry: IoObject,
        key: CFStringRef,
        allocator: CFAllocatorRef,
        options: u32,
    ) -> CFTypeRef;
}

#[link(name = "Metal", kind = "framework")]
extern "C" {
    fn MTLCreateSystemDefaultDevice() -> *mut AnyObject;
}

struct CfGuard(CFTypeRef);

impl CfGuard {
    fn new(ptr: CFTypeRef) -> Option<Self> {
        (!ptr.is_null()).then(|| Self(ptr))
    }

    fn as_ptr(&self) -> CFTypeRef {
        self.0
    }
}

impl Drop for CfGuard {
    fn drop(&mut self) {
        if !self.0.is_null() {
            unsafe { CFRelease(self.0) };
        }
    }
}

struct IoObjectGuard(IoObject);

impl Drop for IoObjectGuard {
    fn drop(&mut self) {
        if self.0 != 0 {
            unsafe {
                IOObjectRelease(self.0);
            }
        }
    }
}

type HidCreateFn = unsafe extern "C" fn(CFAllocatorRef) -> IOHIDEventSystemClientRef;
type HidSetMatchingFn = unsafe extern "C" fn(IOHIDEventSystemClientRef, CFDictionaryRef);
type HidCopyServicesFn = unsafe extern "C" fn(IOHIDEventSystemClientRef) -> CFArrayRef;
type HidCopyPropertyFn = unsafe extern "C" fn(IOHIDServiceClientRef, CFStringRef) -> CFTypeRef;
type HidCopyEventFn = unsafe extern "C" fn(IOHIDServiceClientRef, i64, i32, i64) -> IOHIDEventRef;
type HidGetFloatValueFn = unsafe extern "C" fn(IOHIDEventRef, i32) -> f64;

struct HidThermalFns {
    create: HidCreateFn,
    set_matching: HidSetMatchingFn,
    copy_services: HidCopyServicesFn,
    copy_property: HidCopyPropertyFn,
    copy_event: HidCopyEventFn,
    get_float_value: HidGetFloatValueFn,
}

impl HidThermalFns {
    fn resolve() -> Option<Self> {
        unsafe {
            Some(Self {
                create: std::mem::transmute::<*mut c_void, HidCreateFn>(dlsym_iokit(
                    c"IOHIDEventSystemClientCreate",
                )?),
                set_matching: std::mem::transmute::<*mut c_void, HidSetMatchingFn>(dlsym_iokit(
                    c"IOHIDEventSystemClientSetMatching",
                )?),
                copy_services: std::mem::transmute::<*mut c_void, HidCopyServicesFn>(dlsym_iokit(
                    c"IOHIDEventSystemClientCopyServices",
                )?),
                copy_property: std::mem::transmute::<*mut c_void, HidCopyPropertyFn>(dlsym_iokit(
                    c"IOHIDServiceClientCopyProperty",
                )?),
                copy_event: std::mem::transmute::<*mut c_void, HidCopyEventFn>(dlsym_iokit(
                    c"IOHIDServiceClientCopyEvent",
                )?),
                get_float_value: std::mem::transmute::<*mut c_void, HidGetFloatValueFn>(
                    dlsym_iokit(c"IOHIDEventGetFloatValue")?,
                ),
            })
        }
    }
}

unsafe fn dlsym_iokit(symbol: &CStr) -> Option<*mut c_void> {
    let ptr = libc::dlsym(libc::RTLD_DEFAULT, symbol.as_ptr());
    (!ptr.is_null()).then_some(ptr)
}

struct HidThermalClient {
    client: IOHIDEventSystemClientRef,
    fns: HidThermalFns,
}

// SAFETY: Sampler is owned by a single Mutex-protected state and only accessed sequentially.
unsafe impl Send for HidThermalClient {}

impl HidThermalClient {
    fn open() -> Option<Self> {
        let fns = HidThermalFns::resolve()?;
        let client = unsafe { (fns.create)(kCFAllocatorDefault) };
        if client.is_null() {
            return None;
        }
        let page_key = cf_string("PrimaryUsagePage")?;
        let usage_key = cf_string("PrimaryUsage")?;
        let page_val = cf_i32(APPLE_VENDOR_USAGE_PAGE)?;
        let usage_val = cf_i32(APPLE_VENDOR_TEMPERATURE_USAGE)?;
        let keys = [page_key.as_ptr(), usage_key.as_ptr()];
        let values = [page_val.as_ptr(), usage_val.as_ptr()];
        let matching = CfGuard::new(unsafe {
            CFDictionaryCreate(
                kCFAllocatorDefault,
                keys.as_ptr(),
                values.as_ptr(),
                2,
                &kCFTypeDictionaryKeyCallBacks,
                &kCFTypeDictionaryValueCallBacks,
            )
        });
        let Some(matching) = matching else {
            unsafe { CFRelease(client.cast()) };
            return None;
        };
        unsafe { (fns.set_matching)(client, matching.as_ptr()) };
        Some(Self { client, fns })
    }

    fn sample_temperature(&self) -> Option<f32> {
        let services = CfGuard::new(unsafe { (self.fns.copy_services)(self.client) })?;
        let product_key = cf_string("Product")?;
        let count = unsafe { CFArrayGetCount(services.as_ptr()) };
        let mut readings = Vec::new();
        for index in 0..count {
            let service = unsafe { CFArrayGetValueAtIndex(services.as_ptr(), index) }
                as IOHIDServiceClientRef;
            if service.is_null() {
                continue;
            }
            let Some(name_ref) =
                CfGuard::new(unsafe { (self.fns.copy_property)(service, product_key.as_ptr()) })
            else {
                continue;
            };
            let Some(name) = cf_string_to_rust(name_ref.as_ptr()) else {
                continue;
            };
            let event =
                unsafe { (self.fns.copy_event)(service, K_IOHID_EVENT_TYPE_TEMPERATURE, 0, 0) };
            if event.is_null() {
                continue;
            }
            let value =
                unsafe { (self.fns.get_float_value)(event, K_IOHID_EVENT_FIELD_TEMPERATURE_LEVEL) };
            unsafe { CFRelease(event.cast()) };
            if value.is_finite() {
                readings.push((name, value as f32));
            }
        }
        select_gpu_temperature(&readings)
    }
}

impl Drop for HidThermalClient {
    fn drop(&mut self) {
        if !self.client.is_null() {
            unsafe { CFRelease(self.client.cast()) };
        }
    }
}

pub(super) struct Sampler {
    metal_vram_total: Option<u64>,
    thermal: Option<HidThermalClient>,
}

impl Sampler {
    pub(super) fn open() -> Option<Self> {
        let metal_vram_total = query_metal_recommended_max_working_set_size();
        let has_accelerator = read_accelerator_stats(metal_vram_total).is_some();
        if !has_accelerator && metal_vram_total.is_none() {
            return None;
        }
        Some(Self {
            metal_vram_total,
            thermal: HidThermalClient::open(),
        })
    }

    pub(super) fn sample(&mut self) -> GpuUsage {
        let mut usage = read_accelerator_stats(self.metal_vram_total).unwrap_or_default();
        usage.temperature_celsius = self
            .thermal
            .as_ref()
            .and_then(HidThermalClient::sample_temperature);
        usage
    }
}

fn query_metal_recommended_max_working_set_size() -> Option<u64> {
    let device = unsafe { MTLCreateSystemDefaultDevice() };
    if device.is_null() {
        return None;
    }
    let bytes: u64 = unsafe { objc2::msg_send![device, recommendedMaxWorkingSetSize] };
    unsafe { objc2::ffi::objc_release(device.cast()) };
    (bytes > 0).then_some(bytes)
}

fn read_accelerator_stats(metal_vram_total: Option<u64>) -> Option<GpuUsage> {
    let matching = unsafe { IOServiceMatching(c"IOAccelerator".as_ptr()) };
    if matching.is_null() {
        return None;
    }
    let mut iterator: IoIterator = 0;
    let status = unsafe { IOServiceGetMatchingServices(0, matching, &mut iterator) };
    if status != KERN_SUCCESS {
        return None;
    }
    let _iter_guard = IoObjectGuard(iterator);
    let perf_key = cf_string("PerformanceStatistics")?;
    let vram_total_mb_key = cf_string("VRAM,totalMB")?;

    let mut best: Option<GpuUsage> = None;
    loop {
        let entry = unsafe { IOIteratorNext(iterator) };
        if entry == 0 {
            break;
        }
        let _entry_guard = IoObjectGuard(entry);
        let Some(stats_ref) = CfGuard::new(unsafe {
            IORegistryEntryCreateCFProperty(entry, perf_key.as_ptr(), kCFAllocatorDefault, 0)
        }) else {
            continue;
        };
        let stats = stats_ref.as_ptr();
        if unsafe { CFGetTypeID(stats) != CFDictionaryGetTypeID() } {
            continue;
        }
        let usage_percent = dict_i64(stats, "Device Utilization %")
            .or_else(|| dict_i64(stats, "Renderer Utilization %"))
            .map(|value| value.clamp(0, 100) as f32);
        let vram_used_bytes = dict_i64(stats, "vramUsedBytes")
            .or_else(|| dict_i64(stats, "In use system memory"))
            .or_else(|| dict_i64(stats, "Alloc system memory"))
            .and_then(|value| u64::try_from(value).ok());
        let discrete_vram_total = CfGuard::new(unsafe {
            IORegistryEntryCreateCFProperty(
                entry,
                vram_total_mb_key.as_ptr(),
                kCFAllocatorDefault,
                0,
            )
        })
        .and_then(|prop| cf_number_to_i64(prop.as_ptr()))
        .and_then(|mb| u64::try_from(mb).ok())
        .filter(|mb| *mb > 0)
        .map(|mb| mb.saturating_mul(1024 * 1024));
        let vram_total_bytes = discrete_vram_total.or(metal_vram_total);

        let candidate = GpuUsage {
            usage_percent,
            vram_used_bytes,
            vram_total_bytes,
            temperature_celsius: None,
        };
        let replace = match best {
            None => true,
            Some(current) => {
                candidate.vram_used_bytes.unwrap_or(0) > current.vram_used_bytes.unwrap_or(0)
            }
        };
        if replace {
            best = Some(candidate);
        }
    }
    best
}

fn cf_string(text: &str) -> Option<CfGuard> {
    CfGuard::new(unsafe {
        CFStringCreateWithBytes(
            kCFAllocatorDefault,
            text.as_ptr(),
            text.len() as CFIndex,
            K_CF_STRING_ENCODING_UTF8,
            0,
        )
    })
}

fn cf_i32(value: i32) -> Option<CfGuard> {
    CfGuard::new(unsafe {
        CFNumberCreate(
            kCFAllocatorDefault,
            K_CF_NUMBER_SINT32_TYPE,
            ptr::from_ref(&value).cast(),
        )
    })
}

fn cf_number_to_i64(number: CFTypeRef) -> Option<i64> {
    if number.is_null() || unsafe { CFGetTypeID(number) != CFNumberGetTypeID() } {
        return None;
    }
    let mut value: i64 = 0;
    let ok = unsafe {
        CFNumberGetValue(
            number,
            K_CF_NUMBER_SINT64_TYPE,
            ptr::from_mut(&mut value).cast(),
        )
    };
    (ok != 0).then_some(value)
}

fn cf_string_to_rust(cf_str: CFTypeRef) -> Option<String> {
    if cf_str.is_null() || unsafe { CFGetTypeID(cf_str) != CFStringGetTypeID() } {
        return None;
    }
    let mut buffer = [0 as c_char; 256];
    let ok = unsafe {
        CFStringGetCString(
            cf_str,
            buffer.as_mut_ptr(),
            buffer.len() as CFIndex,
            K_CF_STRING_ENCODING_UTF8,
        )
    };
    if ok == 0 {
        return None;
    }
    let cstr = unsafe { CStr::from_ptr(buffer.as_ptr()) };
    Some(cstr.to_string_lossy().into_owned())
}

fn dict_i64(dict: CFDictionaryRef, key: &str) -> Option<i64> {
    let key_ref = cf_string(key)?;
    let value = unsafe { CFDictionaryGetValue(dict, key_ref.as_ptr()) };
    cf_number_to_i64(value)
}

pub(super) fn select_gpu_temperature(readings: &[(String, f32)]) -> Option<f32> {
    let valid = |(_, temp): &&(String, f32)| temp.is_finite() && (1.0..130.0).contains(temp);

    let gpu_temps: Vec<f32> = readings
        .iter()
        .filter(valid)
        .filter(|(name, _)| name.to_ascii_lowercase().contains("gpu"))
        .map(|(_, temp)| *temp)
        .collect();
    if !gpu_temps.is_empty() {
        return Some(gpu_temps.iter().sum::<f32>() / gpu_temps.len() as f32);
    }

    let die_temps: Vec<f32> = readings
        .iter()
        .filter(valid)
        .filter(|(name, _)| {
            let lower = name.to_ascii_lowercase();
            lower.starts_with("pmu tdie") || lower.starts_with("pmu2 tdie")
        })
        .map(|(_, temp)| *temp)
        .collect();
    if !die_temps.is_empty() {
        return Some(die_temps.iter().sum::<f32>() / die_temps.len() as f32);
    }

    None
}

#[cfg(test)]
mod tests {
    use super::select_gpu_temperature;

    #[test]
    fn prefers_dedicated_gpu_sensors_and_falls_back_to_apple_silicon_die_sensors() {
        let with_gpu = vec![
            ("gas gauge battery".into(), 34.0),
            ("GPU MTR Temp Sensor1".into(), 60.0),
            ("GPU MTR Temp Sensor2".into(), 64.0),
            ("PMU tdie1".into(), 55.0),
        ];
        assert_eq!(select_gpu_temperature(&with_gpu), Some(62.0));

        let m4_die_only = vec![
            ("gas gauge battery".into(), 34.0),
            ("NAND CH0 temp".into(), 53.0),
            ("PMU tdie1".into(), 60.0),
            ("PMU2 tdie2".into(), 56.0),
            ("PMU tdie3".into(), -5.0),
        ];
        assert_eq!(select_gpu_temperature(&m4_die_only), Some(58.0));

        assert_eq!(
            select_gpu_temperature(&[("gas gauge battery".into(), 35.0)]),
            None
        );
    }

    #[test]
    fn samples_host_gpu_within_valid_bounds() {
        let mut sampler = super::super::GpuUsageSampler::default();
        if let Some(usage) = sampler.sample() {
            if let Some(percent) = usage.usage_percent {
                assert!((0.0..=100.0).contains(&percent));
            }
            if let Some(total) = usage.vram_total_bytes {
                assert!(total > 0);
            }
            if let Some(temp) = usage.temperature_celsius {
                assert!((1.0..130.0).contains(&temp));
            }
        }
    }
}
