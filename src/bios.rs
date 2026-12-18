//! Minimal client for the `root\wmi` `hpqBIntM` BIOS interface.

use std::mem::ManuallyDrop;

use windows::Win32::Foundation::{E_FAIL, RPC_E_TOO_LATE};
use windows::Win32::System::Com::*;
use windows::Win32::System::Ole::*;
use windows::Win32::System::Variant::*;
use windows::Win32::System::Wmi::*;
use windows::core::{BSTR, HRESULT, IUnknown, Interface, PCWSTR, Result, w};

use victushub::protocol::*;

pub struct Bios {
    services: IWbemServices,
    data_class: IWbemClassObject,
    methods_class: IWbemClassObject,
    instance_path: BSTR,
    policy: u8,
    /// A board with only max fan on or off, see `is_older_board`.
    older: bool,
}

fn fail(message: String) -> windows::core::Error {
    windows::core::Error::new(E_FAIL, message)
}

fn variant(vt: VARENUM, value: VARIANT_0_0_0) -> VARIANT {
    VARIANT {
        Anonymous: VARIANT_0 {
            Anonymous: ManuallyDrop::new(VARIANT_0_0 {
                vt,
                wReserved1: 0,
                wReserved2: 0,
                wReserved3: 0,
                Anonymous: value,
            }),
        },
    }
}

/// `Put` copies the value; dropping the VARIANT frees the temporary SAFEARRAY.
unsafe fn put_bytes(object: &IWbemClassObject, name: PCWSTR, bytes: &[u8]) -> Result<()> {
    let array = SafeArrayCreateVector(VT_UI1, 0, bytes.len() as u32);
    if array.is_null() {
        return Err(fail("SafeArrayCreateVector failed".into()));
    }
    for (index, byte) in bytes.iter().enumerate() {
        SafeArrayPutElement(array, &(index as i32), byte as *const u8 as *const _)?;
    }
    let value = variant(
        VARENUM(VT_ARRAY.0 | VT_UI1.0),
        VARIANT_0_0_0 { parray: array },
    );
    object.Put(name, 0, &value, 0)
}

unsafe fn put_u32(object: &IWbemClassObject, name: PCWSTR, number: u32) -> Result<()> {
    let value = variant(
        VT_I4,
        VARIANT_0_0_0 {
            lVal: number as i32,
        },
    );
    object.Put(name, 0, &value, 0)
}

unsafe fn get(object: &IWbemClassObject, name: PCWSTR) -> Result<VARIANT> {
    let mut value = VARIANT::default();
    object.Get(name, 0, &mut value, None, None)?;
    Ok(value)
}

unsafe fn read_bytes(value: &VARIANT) -> Result<Vec<u8>> {
    let inner = &value.Anonymous.Anonymous;
    if inner.vt.0 != VT_ARRAY.0 | VT_UI1.0 {
        return Err(fail("BIOS returned no data".into()));
    }
    let array = inner.Anonymous.parray;
    let upper = SafeArrayGetUBound(array, 1)?;
    let mut bytes = vec![0u8; (upper + 1).max(0) as usize];
    for (index, byte) in bytes.iter_mut().enumerate() {
        SafeArrayGetElement(array, &(index as i32), byte as *mut u8 as *mut _)?;
    }
    Ok(bytes)
}

/// A `root\\wmi` connection for the calling thread.
pub fn connect_wmi() -> Result<IWbemServices> {
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        // Process-wide: the second connection (sampling thread) finds it set.
        if let Err(error) = CoInitializeSecurity(
            None,
            -1,
            None,
            None,
            RPC_C_AUTHN_LEVEL_DEFAULT,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
            None,
        ) && error.code() != RPC_E_TOO_LATE
        {
            return Err(error);
        }
        let locator: IWbemLocator = CoCreateInstance(&WbemLocator, None, CLSCTX_INPROC_SERVER)?;
        let services = locator.ConnectServer(
            &BSTR::from("root\\wmi"),
            &BSTR::new(),
            &BSTR::new(),
            &BSTR::new(),
            0,
            &BSTR::new(),
            None,
        )?;
        // NTLM (10), no authorization service (0).
        CoSetProxyBlanket(
            &services,
            10,
            0,
            None,
            RPC_C_AUTHN_LEVEL_CALL,
            RPC_C_IMP_LEVEL_IMPERSONATE,
            None,
            EOAC_NONE,
        )?;
        Ok(services)
    }
}

impl Bios {
    pub fn connect() -> Result<Self> {
        let services = connect_wmi()?;
        unsafe {
            let class = |name: &str| -> Result<IWbemClassObject> {
                let mut object = None;
                services.GetObject(
                    &BSTR::from(name),
                    WBEM_FLAG_RETURN_WBEM_COMPLETE,
                    None,
                    Some(&mut object),
                    None,
                )?;
                object.ok_or_else(|| fail(format!("WMI class {name} not found")))
            };
            let data_class = class("hpqBDataIn")?;
            let methods_class = class("hpqBIntM")?;

            let instances = services.CreateInstanceEnum(
                &BSTR::from("hpqBIntM"),
                WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY,
                None,
            )?;
            let mut slot = [None];
            let mut count = 0;
            instances.Next(WBEM_INFINITE, &mut slot, &mut count).ok()?;
            let instance = slot[0]
                .take()
                .ok_or_else(|| fail("hpqBIntM instance not found (HP BIOS driver?)".into()))?;
            let path = get(&instance, w!("__PATH"))?;
            let instance_path = (*path.Anonymous.Anonymous.Anonymous.bstrVal).clone();

            let mut bios = Bios {
                services,
                data_class,
                methods_class,
                instance_path,
                policy: 0,
                older: crate::sensors::hardware_text(r"\BIOS", "BaseBoardProduct")
                    .is_some_and(|board| is_older_board(&board)),
            };
            bios.policy = *bios
                .call(TYPE_DESIGN_DATA, &[], 128)?
                .get(3)
                .ok_or_else(|| fail("BIOS design data too short".into()))?;
            Ok(bios)
        }
    }

    fn call(&self, command_type: u32, input: &[u8], out_size: u32) -> Result<Vec<u8>> {
        self.send(CMD_GAMING, command_type, input, out_size)
    }

    fn send(
        &self,
        command: u32,
        command_type: u32,
        input: &[u8],
        out_size: u32,
    ) -> Result<Vec<u8>> {
        unsafe {
            let data = self.data_class.SpawnInstance(0)?;
            put_bytes(&data, w!("Sign"), b"SECU")?;
            put_u32(&data, w!("Command"), command)?;
            put_u32(&data, w!("CommandType"), command_type)?;
            put_u32(&data, w!("Size"), input.len() as u32)?;
            if !input.is_empty() {
                put_bytes(&data, w!("hpqBData"), input)?;
            }

            let method = BSTR::from(format!("hpqBIOSInt{out_size}"));
            let mut signature = None;
            let mut unused = None;
            self.methods_class.GetMethod(
                PCWSTR(method.as_ptr()),
                0,
                &mut signature,
                &mut unused,
            )?;
            let params = signature
                .ok_or_else(|| fail("BIOS method has no input".into()))?
                .SpawnInstance(0)?;
            let embedded = variant(
                VT_UNKNOWN,
                VARIANT_0_0_0 {
                    punkVal: ManuallyDrop::new(Some(data.cast::<IUnknown>()?)),
                },
            );
            params.Put(w!("InData"), 0, &embedded, 0)?;

            let mut output = None;
            self.services.ExecMethod(
                &self.instance_path,
                &method,
                WBEM_FLAG_RETURN_WBEM_COMPLETE,
                None,
                &params,
                Some(&mut output),
                None,
            )?;
            let output = output.ok_or_else(|| fail("BIOS call returned nothing".into()))?;
            let out_data = get(&output, w!("OutData"))?;
            let result: IWbemClassObject = out_data
                .Anonymous
                .Anonymous
                .Anonymous
                .punkVal
                .as_ref()
                .ok_or_else(|| fail("BIOS call returned no OutData".into()))?
                .cast()?;
            let code = get(&result, w!("rwReturnCode"))?;
            let code = code.Anonymous.Anonymous.Anonymous.lVal;
            if code != 0 {
                return Err(windows::core::Error::new(
                    HRESULT(E_FAIL.0),
                    format!("BIOS error {code} (command type {command_type:#x})"),
                ));
            }
            if out_size == 0 {
                return Ok(Vec::new());
            }
            read_bytes(&get(&result, w!("Data"))?)
        }
    }

    fn gpu_state(&self) -> Result<[u8; 4]> {
        let data = self.call(TYPE_GET_GPU, &[0; 4], 4)?;
        data.get(..4)
            .and_then(|bytes| bytes.try_into().ok())
            .ok_or_else(|| fail("GPU state too short".into()))
    }

    pub fn set_mode(&self, mode: Mode) -> Result<()> {
        // Read first: the slowdown temperature must be written back unchanged.
        let [_, _, _, slowdown_temp] = self.gpu_state()?;
        self.call(TYPE_SET_FAN_MODE, &fan_mode_payload(mode, self.policy), 0)?;
        self.call(TYPE_SET_GPU, &gpu_payload(mode, slowdown_temp), 0)?;
        Ok(())
    }

    pub fn set_max_fan(&self, on: bool) -> Result<()> {
        if on && !self.older {
            // Same unlock as for manual levels.
            self.call(TYPE_FAN_COUNT, &[0; 4], 4)?;
        }
        // Four bytes: the BIOS silently ignores a shorter value.
        self.call(TYPE_SET_MAX_FAN, &[on as u8, 0, 0, 0], 0)
            .map(|_| ())
    }

    /// Whether the fans take levels, or only max on and off.
    pub fn has_fan_levels(&self) -> bool {
        !self.older
    }

    /// (CPU, GPU) fan speed in RPM.
    pub fn fan_rpm(&self) -> Result<(u32, u32)> {
        if self.older {
            let speed = |fan: u8| {
                fan_speed_rpm(&self.call(TYPE_FAN_SPEED, &[fan], 128)?)
                    .ok_or_else(|| fail("fan data too short".into()))
            };
            return Ok((speed(0)?, speed(1)?));
        }
        let data = self.call(TYPE_GET_FAN_LEVEL, &[0; 4], 128)?;
        match data.get(..2) {
            Some(&[cpu, gpu]) => Ok((u32::from(cpu) * 100, u32::from(gpu) * 100)),
            _ => Err(fail("fan data too short".into())),
        }
    }

    /// Levels in hundreds of RPM. `[0, 0]` stops the fans, it does not hand
    /// control back: the BIOS takes over about 2 minutes after the last command.
    pub fn set_fan_levels(&self, levels: [u8; 2]) -> Result<()> {
        // The fan count query unlocks manual control (see Linux `hp-wmi`).
        self.call(TYPE_FAN_COUNT, &[0; 4], 4)?;
        self.set_max_fan(false)?;
        self.call(TYPE_SET_FAN_LEVEL, &levels, 0).map(|_| ())
    }

    pub fn fan_max_level(&self) -> Option<u8> {
        fan_table_max(&self.call(TYPE_FAN_TABLE, &[0; 4], 128).ok()?)
    }

    /// Slow chassis sensor in Celsius; it is not the CPU core temperature.
    pub fn sensor_temp(&self) -> Result<u32> {
        let data = self.call(TYPE_SENSOR, &[1, 0, 0, 0], 4)?;
        data.first()
            .map(|&t| u32::from(t))
            .ok_or_else(|| fail("no sensor data".into()))
    }

    /// 0 = hybrid, 1 = discrete.
    pub fn graphics_mode(&self) -> Result<u8> {
        let data = self.send(CMD_BIOS_READ, TYPE_GRAPHICS_MODE, &[], 4)?;
        data.first()
            .copied()
            .ok_or_else(|| fail("no graphics data".into()))
    }

    /// Takes effect after a restart.
    pub fn set_graphics_mode(&self, mode: u8) -> Result<()> {
        self.send(CMD_BIOS_WRITE, TYPE_GRAPHICS_MODE, &[mode, 0, 0, 0], 0)
            .map(|_| ())
    }

    pub fn backlight_on(&self) -> Result<bool> {
        let data = self.send(CMD_KEYBOARD, TYPE_GET_BACKLIGHT, &[0], 128)?;
        data.first()
            .map(|&v| v == BACKLIGHT_ON)
            .ok_or_else(|| fail("no backlight data".into()))
    }

    pub fn set_backlight(&self, on: bool) -> Result<()> {
        let value = if on { BACKLIGHT_ON } else { BACKLIGHT_OFF };
        self.send(CMD_KEYBOARD, TYPE_SET_BACKLIGHT, &[value, 0, 0, 0], 0)
            .map(|_| ())
    }

    pub fn keyboard_color(&self) -> Result<[u8; 3]> {
        let table = self.send(CMD_KEYBOARD, TYPE_GET_COLORS, &[0], 128)?;
        zone_colors(&table)
            .map(|zones| zones[0])
            .ok_or_else(|| fail("colour table too short".into()))
    }

    /// The keyboard's colour table, to be passed to `write_color`.
    pub fn color_table(&self) -> Result<Vec<u8>> {
        self.send(CMD_KEYBOARD, TYPE_GET_COLORS, &[0], 128)
    }

    pub fn set_keyboard_color(&self, rgb: [u8; 3]) -> Result<()> {
        self.write_color(&self.color_table()?, rgb)
    }

    /// Writes one colour using an already read table: one BIOS call.
    pub fn write_color(&self, table: &[u8], rgb: [u8; 3]) -> Result<()> {
        let updated = with_zone_colors(table, [rgb; ZONES])
            .ok_or_else(|| fail("colour table too short".into()))?;
        self.send(CMD_KEYBOARD, TYPE_SET_COLORS, &updated, 0)
            .map(|_| ())
    }

    pub fn adapter_status(&self) -> Result<u8> {
        let data = self.send(CMD_BIOS_READ, TYPE_ADAPTER, &[0; 4], 4)?;
        data.first()
            .copied()
            .ok_or_else(|| fail("no adapter data".into()))
    }

    /// First numeric `property` of a `root\wmi` class, such as battery data.
    pub fn wmi_number(&self, class: &str, property: &str) -> Option<i64> {
        unsafe {
            let query = BSTR::from(format!("SELECT {property} FROM {class}"));
            let flags = WBEM_FLAG_FORWARD_ONLY | WBEM_FLAG_RETURN_IMMEDIATELY;
            let rows = self
                .services
                .ExecQuery(&BSTR::from("WQL"), &query, flags, None)
                .ok()?;
            let mut slot = [None];
            let mut count = 0;
            rows.Next(WBEM_INFINITE, &mut slot, &mut count).ok().ok()?;
            let row = slot[0].take()?;
            let name = windows::core::HSTRING::from(property);
            let value = get(&row, PCWSTR(name.as_ptr())).ok()?;
            let inner = &value.Anonymous.Anonymous;
            match inner.vt {
                VT_I4 => Some(i64::from(inner.Anonymous.lVal)),
                VT_UI4 => Some(i64::from(inner.Anonymous.ulVal)),
                VT_I2 => Some(i64::from(inner.Anonymous.iVal)),
                VT_UI1 => Some(i64::from(inner.Anonymous.bVal)),
                VT_BOOL => Some(i64::from(inner.Anonymous.boolVal.as_bool())),
                _ => None,
            }
        }
    }
}
