/// Pure-Rust Microsoft Edge-style RAM & Efficiency Mode optimizer + Win32 dark frame brush.
/// Reclaims unused committed working-set memory across the browser + WebView2 child process
/// tree on window blur/minimize and tab close/unload without ever unloading active tabs
/// before the 1-hour hibernation floor.

pub fn configure_engine_memory_flags() {
    #[cfg(target_os = "windows")]
    {
        if std::env::var_os("WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS").is_none() {
            std::env::set_var(
                "WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS",
                "--process-per-site \
                 --enable-smooth-scrolling \
                 --disable-component-update \
                 --disable-domain-reliability \
                 --disable-background-networking \
                 --disable-default-apps \
                 --disable-client-side-phishing-detection \
                 --disable-sync \
                 --disk-cache-size=67108864 \
                 --media-cache-size=33554432 \
                 --no-pings \
                 --disable-features=msEdgeSmartScreen,msEdgeOnRamp,msEdgeCollections,Translate,OptimizationHints,MediaRouter,BackForwardCache,Prerender2,InterestFeedContentSuggestions,PrivacySandboxAdsAPIsOverride,PrivacySandboxSettings4,BrowsingTopics,BrowsingTopicsDocumentAPI,InterestGroupStorage,AdInterestGroupAPI,Fledge,AttributionReportingCrossAppWeb,TrustTokens,TopicsAPI,ConversionMeasurement \
                 --enable-features=QuickIntensiveWakeUpThrottlingAfterLoading,UseEcoQoSForBackgroundProcess,PartitionAllocMemoryReclaimer,ThirdPartyStoragePartitioning,TrackingProtection3pcd,BlockInsecurePrivateNetworkRequests",
            );
        }
    }
    #[cfg(target_os = "linux")]
    {
        if std::env::var_os("MALLOC_ARENA_MAX").is_none() {
            std::env::set_var("MALLOC_ARENA_MAX", "2");
        }
    }
}

#[cfg(target_os = "windows")]
mod win_impl {
    use std::collections::{HashMap, HashSet, VecDeque};

    const TH32CS_SNAPPROCESS: u32 = 0x0000_0002;
    const INVALID_HANDLE_VALUE: isize = -1;
    const PROCESS_SET_QUOTA: u32 = 0x0100;
    const PROCESS_SET_INFORMATION: u32 = 0x0200;
    const PROCESS_QUERY_LIMITED_INFORMATION: u32 = 0x1000;
    const PROCESS_POWER_THROTTLING: i32 = 4;
    const PROCESS_POWER_THROTTLING_CURRENT_VERSION: u32 = 1;
    const PROCESS_POWER_THROTTLING_EXECUTION_SPEED: u32 = 0x1;
    const GCLP_HBRBACKGROUND: i32 = -10;

    #[repr(C)]
    struct ProcessEntry32W {
        dw_size: u32,
        cnt_usage: u32,
        th32_process_id: u32,
        th32_default_heap_id: usize,
        th32_module_id: u32,
        cnt_threads: u32,
        th32_parent_process_id: u32,
        pc_pri_class_base: i32,
        dw_flags: u32,
        sz_exe_file: [u16; 260],
    }

    #[repr(C)]
    struct ProcessPowerThrottlingState {
        version: u32,
        control_mask: u32,
        state_mask: u32,
    }

    #[link(name = "kernel32")]
    extern "system" {
        fn GetCurrentProcess() -> isize;
        fn GetCurrentProcessId() -> u32;
        fn CreateToolhelp32Snapshot(dw_flags: u32, th32_process_id: u32) -> isize;
        fn Process32FirstW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn Process32NextW(h_snapshot: isize, lppe: *mut ProcessEntry32W) -> i32;
        fn OpenProcess(dw_desired_access: u32, b_inherit_handle: i32, dw_process_id: u32) -> isize;
        fn CloseHandle(h_object: isize) -> i32;
        fn SetProcessWorkingSetSize(h_process: isize, min_size: usize, max_size: usize) -> i32;
        fn SetProcessInformation(
            h_process: isize,
            process_info_class: i32,
            process_info: *const core::ffi::c_void,
            process_info_size: u32,
        ) -> i32;
        fn K32GetProcessMemoryInfo(
            process: isize,
            ppsmem_counters: *mut ProcessMemoryCounters,
            cb: u32,
        ) -> i32;
    }

    #[repr(C)]
    struct ProcessMemoryCounters {
        cb: u32,
        page_fault_count: u32,
        peak_working_set_size: usize,
        working_set_size: usize,
        quota_peak_paged_pool_usage: usize,
        quota_paged_pool_usage: usize,
        quota_peak_non_paged_pool_usage: usize,
        quota_non_paged_pool_usage: usize,
        pagefile_usage: usize,
        peak_pagefile_usage: usize,
    }

    pub fn measure_tree_ram_mb() -> (f64, usize) {
        let mut total_bytes: u64 = 0;
        let mut proc_count: usize = 1;
        unsafe {
            let mut pmc: ProcessMemoryCounters = std::mem::zeroed();
            pmc.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
            if K32GetProcessMemoryInfo(GetCurrentProcess(), &mut pmc, pmc.cb) != 0 {
                total_bytes = total_bytes.saturating_add(pmc.working_set_size as u64);
            }
            let pids = collect_descendant_pids(GetCurrentProcessId());
            proc_count += pids.len();
            for pid in pids {
                let h = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid);
                if h != 0 && h != INVALID_HANDLE_VALUE {
                    let mut c: ProcessMemoryCounters = std::mem::zeroed();
                    c.cb = std::mem::size_of::<ProcessMemoryCounters>() as u32;
                    if K32GetProcessMemoryInfo(h, &mut c, c.cb) != 0 {
                        total_bytes = total_bytes.saturating_add(c.working_set_size as u64);
                    }
                    let _ = CloseHandle(h);
                }
            }
        }
        ((total_bytes as f64) / (1024.0 * 1024.0), proc_count)
    }

    #[link(name = "gdi32")]
    extern "system" {
        fn CreateSolidBrush(color: u32) -> isize;
    }

    const GW_CHILD: u32 = 5;
    const HWND_TOP: isize = 0;
    const SWP_NOSIZE: u32 = 0x0001;
    const SWP_NOMOVE: u32 = 0x0002;
    const SWP_NOACTIVATE: u32 = 0x0010;

    #[link(name = "user32")]
    extern "system" {
        fn SetClassLongPtrW(hwnd: isize, n_index: i32, dw_new_long: isize) -> isize;
        fn InvalidateRect(hwnd: isize, lp_rect: *const core::ffi::c_void, b_erase: i32) -> i32;
        fn GetWindow(hwnd: isize, u_cmd: u32) -> isize;
        fn SetWindowPos(
            hwnd: isize,
            hwnd_insert_after: isize,
            x: i32,
            y: i32,
            cx: i32,
            cy: i32,
            u_flags: u32,
        ) -> i32;
    }

    pub fn first_child_hwnd(parent_hwnd: isize) -> isize {
        if parent_hwnd == 0 {
            return 0;
        }
        unsafe { GetWindow(parent_hwnd, GW_CHILD) }
    }

    pub fn raise_hwnd(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        unsafe {
            let _ = SetWindowPos(hwnd, HWND_TOP, 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        }
    }

    pub fn paint_dark_window_brush(hwnd: isize) {
        if hwnd == 0 {
            return;
        }
        // COLORREF is 0x00BBGGRR -> #0e0e16
        const DARK_BGR: u32 = 0x0016_0E0E;
        unsafe {
            let brush = CreateSolidBrush(DARK_BGR);
            if brush != 0 {
                let _ = SetClassLongPtrW(hwnd, GCLP_HBRBACKGROUND, brush);
                let _ = InvalidateRect(hwnd, core::ptr::null(), 1);
            }
        }
    }

    fn collect_descendant_pids(root_pid: u32) -> Vec<u32> {
        let mut children: HashMap<u32, Vec<u32>> = HashMap::new();
        unsafe {
            let snap = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0);
            if snap == INVALID_HANDLE_VALUE || snap == 0 {
                return Vec::new();
            }
            let mut entry: ProcessEntry32W = std::mem::zeroed();
            entry.dw_size = std::mem::size_of::<ProcessEntry32W>() as u32;
            if Process32FirstW(snap, &mut entry) != 0 {
                loop {
                    children
                        .entry(entry.th32_parent_process_id)
                        .or_default()
                        .push(entry.th32_process_id);
                    if Process32NextW(snap, &mut entry) == 0 {
                        break;
                    }
                }
            }
            let _ = CloseHandle(snap);
        }

        let mut result = Vec::new();
        let mut seen = HashSet::new();
        let mut q = VecDeque::new();
        seen.insert(root_pid);
        q.push_back(root_pid);
        while let Some(pid) = q.pop_front() {
            if let Some(kids) = children.get(&pid) {
                for &kid in kids {
                    if seen.insert(kid) {
                        result.push(kid);
                        q.push_back(kid);
                    }
                }
            }
        }
        result
    }

    fn apply_eco_qos(handle: isize, enable: bool) {
        let state = ProcessPowerThrottlingState {
            version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
            control_mask: PROCESS_POWER_THROTTLING_EXECUTION_SPEED,
            state_mask: if enable {
                PROCESS_POWER_THROTTLING_EXECUTION_SPEED
            } else {
                0
            },
        };
        unsafe {
            let _ = SetProcessInformation(
                handle,
                PROCESS_POWER_THROTTLING,
                (&state as *const ProcessPowerThrottlingState).cast(),
                std::mem::size_of::<ProcessPowerThrottlingState>() as u32,
            );
        }
    }

    pub fn trim_tree(eco_qos: bool) {
        unsafe {
            let self_h = GetCurrentProcess();
            let _ = SetProcessWorkingSetSize(self_h, usize::MAX, usize::MAX);
            apply_eco_qos(self_h, eco_qos);

            let root_pid = GetCurrentProcessId();
            let pids = collect_descendant_pids(root_pid);
            let access =
                PROCESS_SET_QUOTA | PROCESS_SET_INFORMATION | PROCESS_QUERY_LIMITED_INFORMATION;
            for pid in pids {
                let h = OpenProcess(access, 0, pid);
                if h != 0 && h != INVALID_HANDLE_VALUE {
                    let _ = SetProcessWorkingSetSize(h, usize::MAX, usize::MAX);
                    apply_eco_qos(h, eco_qos);
                    let _ = CloseHandle(h);
                }
            }
        }
    }
}

/// Paints the Win32 parent HWND background dark `#0e0e16` so no white flash or gap ever appears
/// between WebView2 child surfaces during resize or Zen Mode transitions.
pub fn set_dark_window_brush(hwnd: isize) {
    #[cfg(target_os = "windows")]
    {
        win_impl::paint_dark_window_brush(hwnd);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = hwnd;
    }
}

/// Trims unused working-set RAM across the browser and all child WebView2 renderer/GPU
/// processes, and toggles Windows EcoQoS Efficiency Mode when the window is in the background.
pub fn trim_browser_tree_ram(eco_qos: bool) {
    #[cfg(target_os = "windows")]
    {
        std::thread::spawn(move || {
            win_impl::trim_tree(eco_qos);
        });
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = eco_qos;
    }
}

/// Returns the first Win32 child HWND of a parent window (used right after creating the sidebar WebView).
pub fn get_first_child_hwnd(parent_hwnd: isize) -> isize {
    #[cfg(target_os = "windows")]
    {
        win_impl::first_child_hwnd(parent_hwnd)
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = parent_hwnd;
        0
    }
}

/// Raises a child WebView2 HWND to the top of the Win32 Z-order so floating Zen Mode sidebar stays above page tabs.
pub fn raise_child_hwnd(child_hwnd: isize) {
    #[cfg(target_os = "windows")]
    {
        win_impl::raise_hwnd(child_hwnd);
    }
    #[cfg(not(target_os = "windows"))]
    {
        let _ = child_hwnd;
    }
}

/// Returns (total_working_set_mb, process_count) across the browser and child WebView processes.
pub fn get_browser_ram_stats() -> (f64, usize) {
    #[cfg(target_os = "windows")]
    {
        win_impl::measure_tree_ram_mb()
    }
    #[cfg(target_os = "linux")]
    {
        if let Ok(statm) = std::fs::read_to_string("/proc/self/statm") {
            let rss_pages: u64 = statm.split_whitespace().nth(1).and_then(|s| s.parse().ok()).unwrap_or(0);
            let mb = (rss_pages as f64) * 4096.0 / (1024.0 * 1024.0);
            return (mb, 1);
        }
        (0.0, 1)
    }
    #[cfg(not(any(target_os = "windows", target_os = "linux")))]
    {
        (0.0, 1)
    }
}

#[cfg(target_os = "windows")]
pub fn is_window_foreground(hwnd: isize) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetForegroundWindow() -> isize;
    }
    if hwnd == 0 {
        return false;
    }
    unsafe { GetForegroundWindow() == hwnd }
}

#[cfg(not(target_os = "windows"))]
pub fn is_window_foreground(_hwnd: isize) -> bool {
    false
}

#[cfg(target_os = "windows")]
pub fn is_vk_down(vk: i32) -> bool {
    #[link(name = "user32")]
    extern "system" {
        fn GetAsyncKeyState(v_key: i32) -> i16;
    }
    unsafe { (GetAsyncKeyState(vk) as u16 & 0x8000) != 0 }
}

#[cfg(not(target_os = "windows"))]
pub fn is_vk_down(_vk: i32) -> bool {
    false
}
