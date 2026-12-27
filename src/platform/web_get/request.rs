//! One GET request through WinHTTP, in its synchronous form. The proxy is the
//! one Windows is set to use. A handle of a synchronous request must not be
//! closed while a call on it runs, so nothing here is closed from another
//! thread.

// -- Std Imports --
use std::ffi::c_void;

// -- Windows Imports --
use windows::Win32::Networking::WinHttp::{
    ERROR_WINHTTP_CANNOT_CONNECT, ERROR_WINHTTP_CONNECTION_ERROR, ERROR_WINHTTP_NAME_NOT_RESOLVED,
    ERROR_WINHTTP_SECURE_FAILURE, ERROR_WINHTTP_TIMEOUT, WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, WINHTTP_DISABLE_COOKIES,
    WINHTTP_FLAG_SECURE, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3,
    WINHTTP_OPEN_REQUEST_FLAGS, WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS,
    WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, WINHTTP_OPTION_REDIRECT_POLICY,
    WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP, WINHTTP_OPTION_SECURE_PROTOCOLS,
    WINHTTP_QUERY_CONTENT_LENGTH, WINHTTP_QUERY_FLAG_NUMBER, WINHTTP_QUERY_FLAG_NUMBER64, WINHTTP_QUERY_STATUS_CODE,
    WinHttpCloseHandle, WinHttpConnect, WinHttpOpen, WinHttpOpenRequest, WinHttpQueryHeaders, WinHttpReadData,
    WinHttpReceiveResponse, WinHttpSendRequest, WinHttpSetOption, WinHttpSetTimeouts,
};
use windows::core::{Error, HSTRING, PCWSTR, w};

// -- Crate Imports --
use super::{Halt, WebGetError};
use super::address::Address;

/// Finding the server, reaching it, and sending: milliseconds for each.
const REACH_TIMEOUT: i32 = 10_000;
/// Waiting for the answer's head, then for each read of its body.
const RECEIVE_TIMEOUT: i32 = 15_000;
const MOST_REDIRECTS: u32 = 5;
const STATUS_OK: u32 = 200;
const STATUS_PROXY_PASSWORD: u32 = 407;

/// A WinHTTP handle, closed on drop.
struct Handle(*mut c_void);

impl Handle {
    /// The handle a call returned; null means it failed.
    fn made(handle: *mut c_void) -> Result<Handle, WebGetError> {
        if handle.is_null() { Err(reach_error(&Error::from_thread())) } else { Ok(Handle(handle)) }
    }

    fn set(&self, option: u32, value: u32) -> Result<(), Error> {
        // SAFETY: every option set here takes one u32, copied by the call; the
        // handle is open.
        unsafe { WinHttpSetOption(Some(self.0), option, Some(&value.to_ne_bytes())) }
    }
}

impl Drop for Handle {
    fn drop(&mut self) {
        // SAFETY: the handle a WinHTTP call made, closed once, by the only
        // thread that uses it.
        let _ = unsafe { WinHttpCloseHandle(self.0) };
    }
}

/// A server's answer with status 200, its body not yet read. The handles close
/// in this order, each before the one it was made from.
pub(super) struct Answer {
    request: Handle,
    _connection: Handle,
    _session: Handle,
}

impl Answer {
    /// Ask for `address` and wait for the head of the answer.
    pub(super) fn open(address: &Address, halt: Halt<'_>) -> Result<Answer, WebGetError> {
        let go_on = || if halt() { Err(WebGetError::Stopped) } else { Ok(()) };
        go_on()?;
        let session = open_session()?;
        // SAFETY: the session is open and the host outlives the call.
        let connection = unsafe { WinHttpConnect(session.0, &HSTRING::from(&address.host), address.port, 0) };
        let connection = Handle::made(connection)?;
        let flags = if address.secure { WINHTTP_FLAG_SECURE } else { WINHTTP_OPEN_REQUEST_FLAGS(0) };
        let path = HSTRING::from(&address.path);
        // SAFETY: the connection is open and the strings outlive the call; no
        // version, no referrer and no accepted types.
        let request = unsafe {
            WinHttpOpenRequest(connection.0, w!("GET"), &path, PCWSTR::null(), PCWSTR::null(), std::ptr::null(), flags)
        };
        let request = Handle::made(request)?;
        request.set(WINHTTP_OPTION_DISABLE_FEATURE, WINHTTP_DISABLE_COOKIES).map_err(|error| reach_error(&error))?;
        // SAFETY: the request is open; it carries no header and no body.
        unsafe { WinHttpSendRequest(request.0, None, None, 0, 0, 0) }.map_err(|error| reach_error(&error))?;
        go_on()?;
        // SAFETY: the request was sent; the reserved pointer is null.
        unsafe { WinHttpReceiveResponse(request.0, std::ptr::null_mut()) }.map_err(|error| reach_error(&error))?;
        go_on()?;
        let answer = Answer { request, _connection: connection, _session: session };
        let mut status = 0u32;
        // SAFETY: the flag makes the status a u32, which `status` holds.
        unsafe { answer.query(WINHTTP_QUERY_STATUS_CODE | WINHTTP_QUERY_FLAG_NUMBER, &mut status) }
            .map_err(|error| reach_error(&error))?;
        match status {
            STATUS_OK => Ok(answer),
            STATUS_PROXY_PASSWORD => Err(WebGetError::ProxyPassword),
            other => Err(WebGetError::Status(other)),
        }
    }

    /// The length the server states, if it does.
    pub(super) fn length(&self) -> Option<u64> {
        let mut length = 0u64;
        // SAFETY: the flag makes the length a u64, which `length` holds.
        unsafe { self.query(WINHTTP_QUERY_CONTENT_LENGTH | WINHTTP_QUERY_FLAG_NUMBER64, &mut length) }.ok()?;
        Some(length)
    }

    /// The next bytes of the body; none at its end.
    pub(super) fn read(&self, buffer: &mut [u8]) -> Result<usize, WebGetError> {
        let room = u32::try_from(buffer.len()).unwrap_or(u32::MAX);
        let mut count = 0u32;
        // SAFETY: the call writes at most `room` bytes, no more than the
        // buffer has, before it returns; the request is open.
        unsafe { WinHttpReadData(self.request.0, buffer.as_mut_ptr().cast(), room, &mut count) }
            .map_err(|_| WebGetError::Cut)?;
        Ok(count as usize)
    }

    /// Read the header `what` into `value`.
    ///
    /// # Safety
    /// The flags in `what` must make the answer a number of `Value`'s size.
    unsafe fn query<Value>(&self, what: u32, value: &mut Value) -> Result<(), Error> {
        let mut size = std::mem::size_of::<Value>() as u32;
        // SAFETY: the buffer is `value`, its size passed with it; the first
        // such header is asked for, and the request is open.
        unsafe {
            let value = std::ptr::from_mut(value).cast();
            WinHttpQueryHeaders(self.request.0, what, PCWSTR::null(), Some(value), &mut size, std::ptr::null_mut())
        }
    }
}

/// A session with Hexway's name and every limit set.
fn open_session() -> Result<Handle, WebGetError> {
    // SAFETY: the name is a constant string, and no proxy is named.
    let session = unsafe {
        WinHttpOpen(w!("Hexway"), WINHTTP_ACCESS_TYPE_AUTOMATIC_PROXY, PCWSTR::null(), PCWSTR::null(), 0)
    };
    let session = Handle::made(session)?;
    // SAFETY: the session is open.
    let timeouts =
        unsafe { WinHttpSetTimeouts(session.0, REACH_TIMEOUT, REACH_TIMEOUT, REACH_TIMEOUT, RECEIVE_TIMEOUT) };
    let set = timeouts
        .and_then(|()| session.set(WINHTTP_OPTION_RECEIVE_RESPONSE_TIMEOUT, RECEIVE_TIMEOUT as u32))
        .and_then(|()| session.set(WINHTTP_OPTION_MAX_HTTP_AUTOMATIC_REDIRECTS, MOST_REDIRECTS))
        .and_then(|()| {
            session.set(WINHTTP_OPTION_REDIRECT_POLICY, WINHTTP_OPTION_REDIRECT_POLICY_DISALLOW_HTTPS_TO_HTTP)
        })
        .and_then(|()| {
            let newest = WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2 | WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_3;
            // A Windows without TLS 1.3 refuses the pair.
            session
                .set(WINHTTP_OPTION_SECURE_PROTOCOLS, newest)
                .or_else(|_| session.set(WINHTTP_OPTION_SECURE_PROTOCOLS, WINHTTP_FLAG_SECURE_PROTOCOL_TLS1_2))
        });
    set.map_err(|error| reach_error(&error))?;
    Ok(session)
}

/// What an error before the body says.
fn reach_error(error: &Error) -> WebGetError {
    // The low half of an HRESULT made from a Win32 error is that error.
    let code = error.code().0 as u32 & 0xFFFF;
    match code {
        ERROR_WINHTTP_NAME_NOT_RESOLVED
        | ERROR_WINHTTP_CANNOT_CONNECT
        | ERROR_WINHTTP_CONNECTION_ERROR
        | ERROR_WINHTTP_TIMEOUT => WebGetError::NoNetwork(code),
        ERROR_WINHTTP_SECURE_FAILURE => WebGetError::NotSecure(code),
        _ => WebGetError::Failed(code),
    }
}
