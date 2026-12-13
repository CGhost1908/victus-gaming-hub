//! Watches Windows' own frame events (ETW) for DirectX presents. Nothing is
//! injected into games. Vulkan and OpenGL frames that bypass DXGI are not seen.

use std::sync::{LazyLock, Mutex, PoisonError};
use std::thread;
use std::time::{Duration, Instant};

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Diagnostics::Etw::*;
use windows::core::{GUID, PWSTR, w};

use victushub::frames::FrameCounter;

const DXGI: GUID = GUID::from_u128(0xca11c036_0102_4a2d_a6ad_f03cfed5d3c9);
const D3D9: GUID = GUID::from_u128(0x783aca0a_790e_4d7f_8451_aa850511c6b9);
/// Start of `Present` and of the multiplane overlay present.
const DXGI_PRESENTS: [u16; 2] = [42, 55];
const D3D9_PRESENT: u16 = 1;
const SESSION: &str = "VictusHubFrames";

static FRAMES: LazyLock<Mutex<FrameCounter>> = LazyLock::new(Mutex::default);

/// The session header followed by room for its name, as the API expects.
#[repr(C)]
struct Properties {
    header: EVENT_TRACE_PROPERTIES,
    name: [u16; 64],
}

fn properties() -> Box<Properties> {
    // SAFETY: a plain C struct for which all zeroes is valid.
    let mut all: Box<Properties> = Box::new(unsafe { std::mem::zeroed() });
    all.header.Wnode.BufferSize = size_of::<Properties>() as u32;
    all.header.Wnode.Flags = WNODE_FLAG_TRACED_GUID;
    all.header.LogFileMode = EVENT_TRACE_REAL_TIME_MODE;
    all.header.LoggerNameOffset = size_of::<EVENT_TRACE_PROPERTIES>() as u32;
    all
}

/// Ends the session. A session outlives a killed process, so this also clears
/// one left behind by an earlier run.
fn stop_session() {
    let mut all = properties();
    let name = windows::core::HSTRING::from(SESSION);
    // SAFETY: the buffer has the size stated in its header. Failing just means
    // there was no session.
    unsafe {
        let _ = ControlTraceW(
            CONTROLTRACE_HANDLE::default(),
            &name,
            &mut all.header,
            EVENT_TRACE_CONTROL_STOP,
        );
    }
}

unsafe extern "system" fn on_event(record: *mut EVENT_RECORD) {
    let Some(record) = record.as_ref() else {
        return;
    };
    let header = &record.EventHeader;
    let id = header.EventDescriptor.Id;
    let present = (header.ProviderId == DXGI && DXGI_PRESENTS.contains(&id))
        || (header.ProviderId == D3D9 && id == D3D9_PRESENT);
    if !present {
        return;
    }
    // The first field of a present event is the swap chain's address.
    let swap_chain = if record.UserDataLength >= 8 && !record.UserData.is_null() {
        record.UserData.cast::<u64>().read_unaligned()
    } else {
        0
    };
    FRAMES
        .lock()
        .unwrap_or_else(PoisonError::into_inner)
        .record(header.ProcessId, swap_chain);
}

/// A running frame watch; dropping it ends the session.
pub struct FrameWatch {
    last: Instant,
}

impl FrameWatch {
    /// None when Windows refuses the trace session; FPS then stays unknown.
    pub fn start() -> Option<FrameWatch> {
        stop_session();
        let mut all = properties();
        let mut session = CONTROLTRACE_HANDLE::default();
        // SAFETY: the properties buffer is as large as its header states.
        unsafe {
            if StartTraceW(&mut session, w!("VictusHubFrames"), &mut all.header) != ERROR_SUCCESS {
                return None;
            }
            for provider in [DXGI, D3D9] {
                // A provider that cannot be enabled only means no frames from it.
                let _ = EnableTraceEx2(
                    session,
                    &provider,
                    EVENT_CONTROL_CODE_ENABLE_PROVIDER.0,
                    TRACE_LEVEL_INFORMATION as u8,
                    0,
                    0,
                    0,
                    None,
                );
            }
        }
        thread::spawn(consume);
        Some(FrameWatch {
            last: Instant::now(),
        })
    }

    /// Frames per second of `process` since the previous call.
    pub fn rate(&mut self, process: u32) -> Option<u32> {
        let elapsed: Duration = self.last.elapsed();
        self.last = Instant::now();
        FRAMES
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .take(process, elapsed)
    }
}

impl Drop for FrameWatch {
    fn drop(&mut self) {
        stop_session();
    }
}

/// Delivers events until the session is stopped.
fn consume() {
    let mut name: Vec<u16> = SESSION.encode_utf16().chain([0]).collect();
    // SAFETY: a plain C struct for which all zeroes is valid; the name and the
    // struct outlive the trace handle.
    unsafe {
        let mut log: EVENT_TRACE_LOGFILEW = std::mem::zeroed();
        log.LoggerName = PWSTR(name.as_mut_ptr());
        log.Anonymous1.ProcessTraceMode =
            PROCESS_TRACE_MODE_REAL_TIME | PROCESS_TRACE_MODE_EVENT_RECORD;
        log.Anonymous2.EventRecordCallback = Some(on_event);
        let trace = OpenTraceW(&mut log);
        if trace.Value == u64::MAX {
            return;
        }
        let _ = ProcessTrace(&[trace], None, None);
        let _ = CloseTrace(trace);
    }
}
