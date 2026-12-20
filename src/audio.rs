//! Windows Core Audio: list active endpoints, read and set defaults, report changes.

// The interface macro needs the COM method name as Windows spells it.
#![allow(non_snake_case)]

use crate::core::{Device, Flow};
use windows::Win32::Devices::FunctionDiscovery::PKEY_Device_FriendlyName;
use windows::Win32::Foundation::{LPARAM, PROPERTYKEY, WPARAM};
use windows::Win32::Media::Audio::*;
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree, STGM_READ};
use windows::Win32::UI::WindowsAndMessaging::PostMessageW;
use windows::core::{
    GUID, HRESULT, IUnknown, IUnknown_Vtbl, PCWSTR, PWSTR, Result, implement, interface,
};

// The undocumented interface the Sound control panel uses. SetDefaultEndpoint sits in
// slot 13; the ten methods before it are never called.
#[interface("f8679f50-850a-41cf-9c72-430f290290c8")]
unsafe trait IPolicyConfig: IUnknown {
    fn _0(&self) -> HRESULT;
    fn _1(&self) -> HRESULT;
    fn _2(&self) -> HRESULT;
    fn _3(&self) -> HRESULT;
    fn _4(&self) -> HRESULT;
    fn _5(&self) -> HRESULT;
    fn _6(&self) -> HRESULT;
    fn _7(&self) -> HRESULT;
    fn _8(&self) -> HRESULT;
    fn _9(&self) -> HRESULT;
    fn SetDefaultEndpoint(&self, id: PCWSTR, role: ERole) -> HRESULT;
}

const POLICY_CONFIG: GUID = GUID::from_u128(0x870af99c_171d_4f9e_af0d_e63df40c2bc9);

/// The adapter's device interface path ("{1}.USB\\VID_..."). Not in the Windows headers;
/// the same key AudioDeck's audioctl reads.
const ADAPTER: PROPERTYKEY = PROPERTYKEY {
    fmtid: GUID::from_u128(0xb3f8fa53_0004_438e_9003_51a46e139bfc),
    pid: 2,
};

pub struct Audio {
    enumerator: IMMDeviceEnumerator,
    policy: IPolicyConfig,
    watcher: Option<IMMNotificationClient>,
}

fn data_flow(flow: Flow) -> EDataFlow {
    match flow {
        Flow::Output => eRender,
        Flow::Mic => eCapture,
    }
}

fn take(text: PWSTR) -> String {
    // SAFETY: Windows allocated this string for us and we free it once.
    unsafe {
        let s = text.to_string().unwrap_or_default();
        CoTaskMemFree(Some(text.0 as *const _));
        s
    }
}

impl Audio {
    pub fn new() -> Result<Self> {
        // SAFETY: COM is initialised by the caller before this runs.
        unsafe {
            Ok(Self {
                enumerator: CoCreateInstance(&MMDeviceEnumerator, None, CLSCTX_ALL)?,
                policy: CoCreateInstance(&POLICY_CONFIG, None, CLSCTX_ALL)?,
                watcher: None,
            })
        }
    }

    pub fn list(&self) -> Result<Vec<Device>> {
        let mut out = Vec::new();
        for flow in [Flow::Output, Flow::Mic] {
            // SAFETY: plain COM calls on interfaces we own.
            unsafe {
                let all = self
                    .enumerator
                    .EnumAudioEndpoints(data_flow(flow), DEVICE_STATE_ACTIVE)?;
                for i in 0..all.GetCount()? {
                    let d = all.Item(i)?;
                    let store = d.OpenPropertyStore(STGM_READ)?;
                    let text = |key: *const PROPERTYKEY| {
                        store
                            .GetValue(key)
                            .map(|v| v.to_string())
                            .unwrap_or_default()
                    };
                    out.push(Device {
                        id: take(d.GetId()?),
                        name: text(&PKEY_Device_FriendlyName),
                        adapter: text(&ADAPTER),
                        flow,
                    });
                }
            }
        }
        Ok(out)
    }

    /// (main default id, calls default id); empty when there is none.
    pub fn defaults(&self, flow: Flow) -> (String, String) {
        (
            self.default(flow, eConsole),
            self.default(flow, eCommunications),
        )
    }

    pub fn default(&self, flow: Flow, role: ERole) -> String {
        // SAFETY: plain COM calls; no default is an error we turn into "".
        unsafe {
            self.enumerator
                .GetDefaultAudioEndpoint(data_flow(flow), role)
                .and_then(|d| d.GetId())
                .map(take)
                .unwrap_or_default()
        }
    }

    pub fn set_default(&self, id: &str, roles: &[ERole]) -> Result<()> {
        let wide: Vec<u16> = id.encode_utf16().chain([0]).collect();
        for &role in roles {
            // SAFETY: `wide` is a terminated string that outlives the call.
            unsafe {
                self.policy
                    .SetDefaultEndpoint(PCWSTR(wide.as_ptr()), role)
                    .ok()?
            };
        }
        Ok(())
    }

    /// Post `message` to `window` whenever devices or defaults change.
    pub fn watch(&mut self, window: isize, message: u32) -> Result<()> {
        let client: IMMNotificationClient = Watcher { window, message }.into();
        // SAFETY: the client is kept alive in `self` for as long as it is registered.
        unsafe {
            self.enumerator
                .RegisterEndpointNotificationCallback(&client)?
        };
        self.watcher = Some(client);
        Ok(())
    }
}

impl Drop for Audio {
    fn drop(&mut self) {
        if let Some(client) = &self.watcher {
            // SAFETY: registered in `watch` with the same object.
            unsafe {
                _ = self
                    .enumerator
                    .UnregisterEndpointNotificationCallback(client)
            };
        }
    }
}

#[implement(IMMNotificationClient)]
struct Watcher {
    window: isize,
    message: u32,
}

impl Watcher {
    fn poke(&self) -> Result<()> {
        let window = windows::Win32::Foundation::HWND(self.window as *mut _);
        // SAFETY: posting to a window handle is safe from any thread.
        unsafe { _ = PostMessageW(Some(window), self.message, WPARAM(0), LPARAM(0)) };
        Ok(())
    }
}

impl IMMNotificationClient_Impl for Watcher_Impl {
    fn OnDeviceStateChanged(&self, _: &PCWSTR, _: DEVICE_STATE) -> Result<()> {
        self.poke()
    }
    fn OnDeviceAdded(&self, _: &PCWSTR) -> Result<()> {
        self.poke()
    }
    fn OnDeviceRemoved(&self, _: &PCWSTR) -> Result<()> {
        self.poke()
    }
    fn OnDefaultDeviceChanged(&self, _: EDataFlow, _: ERole, _: &PCWSTR) -> Result<()> {
        self.poke()
    }
    // Fires constantly for volume and format properties; nothing here depends on it.
    fn OnPropertyValueChanged(&self, _: &PCWSTR, _: &PROPERTYKEY) -> Result<()> {
        Ok(())
    }
}
