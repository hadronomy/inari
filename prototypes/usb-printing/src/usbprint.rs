//! The device that `usbprint.sys` creates for each USB printer.

use std::io;
use std::os::windows::io::{AsRawHandle, FromRawHandle, OwnedHandle};
use std::ptr::{null, null_mut};
use std::time::{Duration, Instant};

use windows_sys::Win32::Devices::DeviceAndDriverInstallation::{
    CM_GET_DEVICE_INTERFACE_LIST_PRESENT, CM_Get_Device_Interface_List_SizeW,
    CM_Get_Device_Interface_ListW, CR_SUCCESS,
};
use windows_sys::Win32::Foundation::{
    ERROR_IO_PENDING, ERROR_NOT_FOUND, ERROR_OPERATION_ABORTED, GENERIC_READ, GENERIC_WRITE,
    INVALID_HANDLE_VALUE, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Graphics::Printing::{
    GUID_DEVINTERFACE_USBPRINT, IOCTL_USBPRINT_GET_1284_ID, IOCTL_USBPRINT_GET_LPT_STATUS,
    IOCTL_USBPRINT_SOFT_RESET,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_OVERLAPPED, FILE_SHARE_READ, FILE_SHARE_WRITE, OPEN_EXISTING, WriteFile,
};
use windows_sys::Win32::System::IO::{
    CancelIoEx, DeviceIoControl, GetOverlappedResult, OVERLAPPED,
};
use windows_sys::Win32::System::Threading::{CreateEventW, INFINITE, WaitForSingleObject};

const CONTROL_DEADLINE: Duration = Duration::from_secs(3);

pub fn paths() -> io::Result<Vec<String>> {
    let mut length = 0;
    // SAFETY: `length` and the GUID live through the call. A null device means all devices.
    let code = unsafe {
        CM_Get_Device_Interface_List_SizeW(
            &mut length,
            &GUID_DEVINTERFACE_USBPRINT,
            null(),
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    configuration(code)?;
    let mut list = vec![0_u16; length as usize];
    // SAFETY: `list` holds `length` elements and lives through the call.
    let code = unsafe {
        CM_Get_Device_Interface_ListW(
            &GUID_DEVINTERFACE_USBPRINT,
            null(),
            list.as_mut_ptr(),
            length,
            CM_GET_DEVICE_INTERFACE_LIST_PRESENT,
        )
    };
    configuration(code)?;
    Ok(list
        .split(|unit| *unit == 0)
        .filter(|path| !path.is_empty())
        .map(String::from_utf16_lossy)
        .collect())
}

fn configuration(code: u32) -> io::Result<()> {
    if code == CR_SUCCESS {
        Ok(())
    } else {
        Err(io::Error::other(format!("configuration manager code {code}")))
    }
}

pub enum Write {
    Done(usize),
    Cancelled { count: usize, after: Duration },
}

pub struct Printer {
    handle: OwnedHandle,
}

impl Printer {
    pub fn open(path: &str) -> io::Result<Self> {
        let path: Vec<u16> = path.encode_utf16().chain([0]).collect();
        // SAFETY: `path` ends with a zero and lives through the call.
        let handle = unsafe {
            CreateFileW(
                path.as_ptr(),
                GENERIC_READ | GENERIC_WRITE,
                FILE_SHARE_READ | FILE_SHARE_WRITE,
                null(),
                OPEN_EXISTING,
                FILE_FLAG_OVERLAPPED,
                null_mut(),
            )
        };
        if handle == INVALID_HANDLE_VALUE {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: The call returned a new handle that nothing else owns.
        Ok(Self { handle: unsafe { OwnedHandle::from_raw_handle(handle) } })
    }

    pub fn write(&self, bytes: &[u8], deadline: Duration) -> io::Result<Write> {
        let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
        self.overlapped(deadline, |handle, overlapped| {
            // SAFETY: `overlapped` waits for the end of the operation before it
            // returns, so `bytes` outlives it.
            unsafe { WriteFile(handle, bytes.as_ptr(), length, null_mut(), overlapped) }
        })
    }

    pub fn status(&self) -> io::Result<u8> {
        let mut status = [0_u8; 4];
        self.control(IOCTL_USBPRINT_GET_LPT_STATUS, &mut status)?;
        Ok(status[0])
    }

    pub fn id(&self) -> io::Result<String> {
        // Some printers fail with a buffer above 4094 bytes.
        let mut buffer = [0_u8; 1024];
        let count = self.control(IOCTL_USBPRINT_GET_1284_ID, &mut buffer)?;
        // The first two bytes hold the length.
        let text = buffer.get(2..count).unwrap_or_default();
        Ok(String::from_utf8_lossy(text)
            .trim_end_matches('\0')
            .to_owned())
    }

    pub fn soft_reset(&self) -> io::Result<()> {
        self.control(IOCTL_USBPRINT_SOFT_RESET, &mut [])
            .map(drop)
    }

    fn control(&self, code: u32, output: &mut [u8]) -> io::Result<usize> {
        let length = u32::try_from(output.len()).map_err(io::Error::other)?;
        let pointer = output.as_mut_ptr().cast();
        let result = self.overlapped(CONTROL_DEADLINE, |handle, overlapped| {
            // SAFETY: `overlapped` waits for the end of the operation before it
            // returns, so `output` outlives it.
            unsafe {
                DeviceIoControl(handle, code, null(), 0, pointer, length, null_mut(), overlapped)
            }
        })?;
        match result {
            Write::Done(count) => Ok(count),
            Write::Cancelled { .. } => Err(io::ErrorKind::TimedOut.into()),
        }
    }

    /// Starts an operation, cancels it at the deadline, and waits for its end.
    ///
    /// The last wait has no limit, because Windows owns the buffer until then. A
    /// process that never leaves it is the failure that this probe looks for.
    fn overlapped(
        &self,
        deadline: Duration,
        start: impl FnOnce(*mut std::ffi::c_void, *mut OVERLAPPED) -> i32,
    ) -> io::Result<Write> {
        let handle = self.handle.as_raw_handle();
        // SAFETY: All pointers may be null, and the event needs no name.
        let event = unsafe { CreateEventW(null(), 1, 0, null()) };
        if event.is_null() {
            return Err(io::Error::last_os_error());
        }
        // SAFETY: The call returned a new handle that nothing else owns.
        let event = unsafe { OwnedHandle::from_raw_handle(event) };
        let mut overlapped = OVERLAPPED { hEvent: event.as_raw_handle(), ..Default::default() };

        if start(handle, &mut overlapped) == 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(ERROR_IO_PENDING.cast_signed()) {
                return Err(error);
            }
        }
        let milliseconds = u32::try_from(deadline.as_millis()).unwrap_or(INFINITE - 1);
        // SAFETY: `event` is open.
        let cancelled = match unsafe { WaitForSingleObject(event.as_raw_handle(), milliseconds) } {
            WAIT_OBJECT_0 => None,
            WAIT_TIMEOUT => {
                println!("cancelling=yes");
                // SAFETY: `overlapped` belongs to this handle and is still in use.
                if unsafe { CancelIoEx(handle, &overlapped) } == 0 {
                    let error = io::Error::last_os_error();
                    // The operation ended by itself just before the call.
                    if error.raw_os_error() != Some(ERROR_NOT_FOUND.cast_signed()) {
                        println!("cancel_error=\"{error}\"");
                    }
                }
                Some(Instant::now())
            },
            _ => {
                println!("wait_error=\"{}\"", io::Error::last_os_error());
                Some(Instant::now())
            },
        };
        let mut count = 0;
        // SAFETY: `overlapped` belongs to this handle and lives through the call.
        let ended = unsafe { GetOverlappedResult(handle, &overlapped, &mut count, 1) } != 0;
        let error = io::Error::last_os_error();
        match cancelled {
            _ if ended => Ok(Write::Done(count as usize)),
            Some(at) if error.raw_os_error() == Some(ERROR_OPERATION_ABORTED.cast_signed()) => {
                Ok(Write::Cancelled { count: count as usize, after: at.elapsed() })
            },
            _ => Err(error),
        }
    }
}
