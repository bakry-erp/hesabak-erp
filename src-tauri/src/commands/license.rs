use rand::{rngs::OsRng, RngCore};
use serde::{Deserialize, Serialize};
use tauri::State;

use crate::{db::DbPool, errors::AppError};

const PRODUCT_APP_ID: &str = "hesabak-erp-local";
const ISSUER_KEY_ID: &str = "bakry-issuer-p256-v1";
const PUBLIC_KEY_BLOB_BASE64: &str = "RUNTMSAAAACa2pxiBG+JjkBAM7faqyHKhRV2OkP+7+Fsy7GKAg1AIgU54LE9LeMx3HBi6rYoPf8S5ePI+TiHoKSrwwijmSvb";
const CLOCK_TOLERANCE_SECONDS: i64 = 300;

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalLicenseDeviceInfo {
    pub installation_id: String,
    pub device_fingerprint: String,
    pub request_code: String,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LocalLicenseStatus {
    pub active: bool,
    pub state: String,
    pub message: String,
    pub customer_name: Option<String>,
    pub plan: Option<String>,
    pub plan_label: Option<String>,
    pub issued_at: Option<String>,
    pub expires_at: Option<String>,
    pub installation_id: String,
}

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct SignedLicensePayload {
    app: String,
    version: u32,
    license_id: String,
    installation_id: String,
    device_fingerprint: String,
    #[serde(default)]
    customer_name: String,
    plan: String,
    #[serde(default)]
    plan_label: String,
    issued_at: String,
    expires_at: Option<String>,
    nonce: String,
    issuer_key_id: String,
}

fn license_error(code: &str, ar: &str, en: &str) -> AppError {
    AppError::new(code, ar, en)
}

fn generate_installation_id() -> String {
    let mut bytes = [0u8; 16];
    OsRng.fill_bytes(&mut bytes);
    bytes[6] = (bytes[6] & 0x0f) | 0x40;
    bytes[8] = (bytes[8] & 0x3f) | 0x80;
    format!(
        "{:02x}{:02x}{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}-{:02x}{:02x}{:02x}{:02x}{:02x}{:02x}",
        bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5], bytes[6], bytes[7],
        bytes[8], bytes[9], bytes[10], bytes[11], bytes[12], bytes[13], bytes[14], bytes[15]
    )
}

fn is_uuid(value: &str) -> bool {
    value.len() == 36 && value.chars().enumerate().all(|(index, ch)| {
        if [8, 13, 18, 23].contains(&index) { ch == '-' } else { ch.is_ascii_hexdigit() }
    })
}

fn decode_base64(value: &str, url_safe: bool) -> Result<Vec<u8>, AppError> {
    let mut normalized = value.trim().to_owned();
    if url_safe { normalized = normalized.replace('-', "+").replace('_', "/"); }
    normalized.retain(|ch| !ch.is_ascii_whitespace());
    if normalized.len() % 4 == 1 {
        return Err(AppError::validation("صيغة كود التفعيل غير صحيحة."));
    }
    while normalized.len() % 4 != 0 { normalized.push('='); }
    let mut output = Vec::with_capacity(normalized.len() / 4 * 3);
    for group in normalized.as_bytes().chunks(4) {
        let mut chunk = [0u8; 4];
        let mut padding = 0usize;
        for (index, byte) in group.iter().enumerate() {
            chunk[index] = match *byte {
                b'A'..=b'Z' => *byte - b'A',
                b'a'..=b'z' => *byte - b'a' + 26,
                b'0'..=b'9' => *byte - b'0' + 52,
                b'+' => 62, b'/' => 63,
                b'=' => { padding += 1; 0 },
                _ => return Err(AppError::validation("صيغة كود التفعيل غير صحيحة.")),
            };
        }
        if padding > 2 { return Err(AppError::validation("صيغة كود التفعيل غير صحيحة.")); }
        let value = ((chunk[0] as u32) << 18) | ((chunk[1] as u32) << 12)
            | ((chunk[2] as u32) << 6) | chunk[3] as u32;
        output.push(((value >> 16) & 0xff) as u8);
        if padding < 2 { output.push(((value >> 8) & 0xff) as u8); }
        if padding == 0 { output.push((value & 0xff) as u8); }
    }
    Ok(output)
}

fn encode_base64_url(bytes: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut output = String::with_capacity((bytes.len() * 4 + 2) / 3);
    for chunk in bytes.chunks(3) {
        let a = chunk[0] as u32;
        let b = chunk.get(1).copied().unwrap_or(0) as u32;
        let c = chunk.get(2).copied().unwrap_or(0) as u32;
        let value = (a << 16) | (b << 8) | c;
        output.push(TABLE[((value >> 18) & 63) as usize] as char);
        output.push(TABLE[((value >> 12) & 63) as usize] as char);
        if chunk.len() > 1 { output.push(TABLE[((value >> 6) & 63) as usize] as char); }
        if chunk.len() > 2 { output.push(TABLE[(value & 63) as usize] as char); }
    }
    output
}

#[cfg(windows)]
mod windows_device {
    use super::*;
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};

    type Handle = *mut c_void;
    #[link(name = "advapi32")]
    extern "system" {
        fn RegOpenKeyExW(key: Handle, sub_key: *const u16, options: u32, access: u32, result: *mut Handle) -> i32;
        fn RegQueryValueExW(key: Handle, value_name: *const u16, reserved: *mut u32, value_type: *mut u32, data: *mut u8, data_size: *mut u32) -> i32;
        fn RegCloseKey(key: Handle) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn GetVolumeInformationW(root_path: *const u16, volume_name: *mut u16, volume_name_size: u32,
            serial_number: *mut u32, maximum_component_length: *mut u32, file_system_flags: *mut u32,
            file_system_name: *mut u16, file_system_name_size: u32) -> i32;
    }

    fn read_machine_guid() -> Result<String, AppError> {
        let hkey_local_machine: Handle = 0x8000_0002usize as Handle;
        const KEY_READ: u32 = 0x20019;
        const KEY_WOW64_64KEY: u32 = 0x0100;
        let sub_key: Vec<u16> = "SOFTWARE\\Microsoft\\Cryptography\0".encode_utf16().collect();
        let value_name: Vec<u16> = "MachineGuid\0".encode_utf16().collect();
        let mut handle: Handle = null_mut();
        let mut status = unsafe { RegOpenKeyExW(hkey_local_machine, sub_key.as_ptr(), 0, KEY_READ | KEY_WOW64_64KEY, &mut handle) };
        if status != 0 {
            status = unsafe { RegOpenKeyExW(hkey_local_machine, sub_key.as_ptr(), 0, KEY_READ, &mut handle) };
        }
        if status != 0 {
            return Err(license_error("DEVICE_ID_UNAVAILABLE", "تعذر قراءة معرّف تثبيت Windows.", "Unable to read Windows MachineGuid."));
        }
        let mut value_type = 0u32;
        let mut size = 0u32;
        let first = unsafe { RegQueryValueExW(handle, value_name.as_ptr(), null_mut(), &mut value_type, null_mut(), &mut size) };
        if first != 0 || value_type != 1 || size < 4 || size > 1024 {
            unsafe { RegCloseKey(handle); }
            return Err(license_error("DEVICE_ID_UNAVAILABLE", "قيمة MachineGuid غير متاحة.", "Windows MachineGuid is unavailable."));
        }
        let mut buffer = vec![0u8; size as usize];
        let read = unsafe { RegQueryValueExW(handle, value_name.as_ptr(), null_mut(), &mut value_type, buffer.as_mut_ptr(), &mut size) };
        unsafe { RegCloseKey(handle); }
        if read != 0 { return Err(license_error("DEVICE_ID_UNAVAILABLE", "تعذر قراءة معرّف Windows.", "Unable to read Windows machine identity.")); }
        let utf16: Vec<u16> = buffer[..size as usize].chunks_exact(2)
            .map(|bytes| u16::from_le_bytes([bytes[0], bytes[1]])).take_while(|value| *value != 0).collect();
        let guid = String::from_utf16(&utf16)
            .map_err(|_| license_error("DEVICE_ID_UNAVAILABLE", "معرّف Windows غير صالح.", "Invalid Windows machine identity."))?
            .trim().to_ascii_lowercase();
        if !is_uuid(&guid) {
            return Err(license_error("DEVICE_ID_UNAVAILABLE", "معرّف Windows غير صالح.", "Invalid Windows machine identity."));
        }
        Ok(guid)
    }

    fn read_volume_serial() -> Result<u32, AppError> {
        let mut root = std::env::var("SystemDrive").unwrap_or_else(|_| "C:".to_owned());
        if !root.ends_with('\\') { root.push('\\'); }
        let root: Vec<u16> = root.encode_utf16().chain(std::iter::once(0)).collect();
        let mut serial = 0u32;
        let ok = unsafe { GetVolumeInformationW(root.as_ptr(), null_mut(), 0, &mut serial, null_mut(), null_mut(), null_mut(), 0) };
        if ok == 0 || serial == 0 {
            return Err(license_error("DEVICE_ID_UNAVAILABLE", "تعذر قراءة رقم قرص Windows.", "Unable to read Windows system volume serial."));
        }
        Ok(serial)
    }

    pub fn fingerprint() -> Result<String, AppError> {
        let guid = read_machine_guid()?;
        let serial = read_volume_serial()?;
        let material = format!("BakryERP.DeviceBinding.v1|{}|{:08x}", guid, serial);
        let digest = super::sha256(material.as_bytes())?;
        Ok(digest.iter().map(|byte| format!("{byte:02x}")).collect())
    }
}

#[cfg(windows)]
fn sha256(bytes: &[u8]) -> Result<[u8; 32], AppError> {
    use std::ffi::c_void;
    use std::ptr::{null, null_mut};
    type Handle = *mut c_void;
    #[link(name = "bcrypt")]
    extern "system" {
        fn BCryptOpenAlgorithmProvider(handle: *mut Handle, algorithm: *const u16, implementation: *const u16, flags: u32) -> i32;
        fn BCryptGetProperty(handle: Handle, property: *const u16, output: *mut u8, output_len: u32, result_len: *mut u32, flags: u32) -> i32;
        fn BCryptCreateHash(handle: Handle, hash: *mut Handle, object: *mut u8, object_len: u32, secret: *mut u8, secret_len: u32, flags: u32) -> i32;
        fn BCryptHashData(hash: Handle, input: *mut u8, input_len: u32, flags: u32) -> i32;
        fn BCryptFinishHash(hash: Handle, output: *mut u8, output_len: u32, flags: u32) -> i32;
        fn BCryptDestroyHash(hash: Handle) -> i32;
        fn BCryptCloseAlgorithmProvider(handle: Handle, flags: u32) -> i32;
    }
    let algorithm_name: Vec<u16> = "SHA256\0".encode_utf16().collect();
    let property_name: Vec<u16> = "ObjectLength\0".encode_utf16().collect();
    let mut algorithm: Handle = null_mut();
    let mut hash_handle: Handle = null_mut();
    let mut object_len = 0u32;
    let mut result_len = 0u32;
    let mut digest = [0u8; 32];
    let open = unsafe { BCryptOpenAlgorithmProvider(&mut algorithm, algorithm_name.as_ptr(), null(), 0) };
    if open != 0 { return Err(license_error("LICENSE_CRYPTO_UNAVAILABLE", "تعذر تشغيل التحقق التشفيري في Windows.", "Windows SHA-256 provider unavailable.")); }
    let property_status = unsafe { BCryptGetProperty(algorithm, property_name.as_ptr(), &mut object_len as *mut u32 as *mut u8, 4, &mut result_len, 0) };
    if property_status != 0 || object_len == 0 {
        unsafe { BCryptCloseAlgorithmProvider(algorithm, 0); }
        return Err(license_error("LICENSE_CRYPTO_UNAVAILABLE", "تعذر تجهيز التحقق التشفيري.", "Unable to initialize SHA-256."));
    }
    let mut object = vec![0u8; object_len as usize];
    let create = unsafe { BCryptCreateHash(algorithm, &mut hash_handle, object.as_mut_ptr(), object_len, null_mut(), 0, 0) };
    if create != 0 {
        unsafe { BCryptCloseAlgorithmProvider(algorithm, 0); }
        return Err(license_error("LICENSE_CRYPTO_UNAVAILABLE", "تعذر إنشاء بصمة التحقق.", "Unable to create SHA-256 hash."));
    }
    let data_status = unsafe { BCryptHashData(hash_handle, bytes.as_ptr() as *mut u8, bytes.len() as u32, 0) };
    let finish = if data_status == 0 { unsafe { BCryptFinishHash(hash_handle, digest.as_mut_ptr(), 32, 0) } } else { data_status };
    unsafe { BCryptDestroyHash(hash_handle); BCryptCloseAlgorithmProvider(algorithm, 0); }
    if finish != 0 { return Err(license_error("LICENSE_CRYPTO_UNAVAILABLE", "تعذر حساب بصمة SHA-256.", "Unable to calculate SHA-256.")); }
    Ok(digest)
}

#[cfg(not(windows))]
fn sha256(_bytes: &[u8]) -> Result<[u8; 32], AppError> {
    Err(license_error("WINDOWS_ONLY_LICENSE", "تفعيل الاشتراك المحلي متاح في نسخة Windows فقط.", "Local activation is available in the Windows desktop app only."))
}

#[cfg(not(windows))]
fn device_fingerprint() -> Result<String, AppError> {
    Err(license_error("WINDOWS_ONLY_LICENSE", "تفعيل الاشتراك المحلي متاح في نسخة Windows فقط.", "Device-bound activation is available in the Windows desktop app only."))
}

#[cfg(windows)]
fn device_fingerprint() -> Result<String, AppError> {
    windows_device::fingerprint()
}

async fn get_or_create_installation_id(pool: &DbPool) -> Result<String, AppError> {
    let existing: Option<String> = sqlx::query_scalar(
        "SELECT value FROM settings WHERE key='license_installation_id'"
    ).fetch_optional(pool).await?;
    if let Some(value) = existing.as_deref().filter(|value| is_uuid(value)) {
        return Ok(value.to_ascii_lowercase());
    }

    let candidate = generate_installation_id();
    if let Some(previous) = existing {
        // Compare-and-set prevents two simultaneous login-screen requests from
        // replacing one another's newly created installation identity.
        sqlx::query(
            "UPDATE settings SET value=?,updated_at=datetime('now')
             WHERE key='license_installation_id' AND value=?"
        ).bind(&candidate).bind(previous).execute(pool).await?;
    } else {
        sqlx::query(
            "INSERT OR IGNORE INTO settings(key,value,updated_at)
             VALUES('license_installation_id',?,datetime('now'))"
        ).bind(&candidate).execute(pool).await?;
    }

    let final_value: Option<String> = sqlx::query_scalar(
        "SELECT value FROM settings WHERE key='license_installation_id'"
    ).fetch_optional(pool).await?;
    final_value.filter(|value| is_uuid(value)).map(|value| value.to_ascii_lowercase())
        .ok_or_else(|| AppError::new(
            "LICENSE_INSTALLATION_ID_ERROR",
            "تعذر تثبيت معرّف هذا التثبيت داخل قاعدة البيانات المحلية.",
            "Unable to persist the local installation identifier.",
        ))
}

#[tauri::command]
pub async fn get_local_license_device_info(pool: State<'_, DbPool>) -> Result<LocalLicenseDeviceInfo, AppError> {
    let installation_id = get_or_create_installation_id(&pool).await?;
    let fingerprint = device_fingerprint()?;
    let request = serde_json::json!({
        "app": PRODUCT_APP_ID, "version": 1,
        "installationId": installation_id, "deviceFingerprint": fingerprint
    });
    let request_bytes = serde_json::to_vec(&request)
        .map_err(|_| AppError::new("LICENSE_REQUEST_ERROR", "تعذر تجهيز كود الجهاز.", "Unable to build device request."))?;
    Ok(LocalLicenseDeviceInfo {
        installation_id, device_fingerprint: fingerprint,
        request_code: format!("BKRYREQ1.{}", encode_base64_url(&request_bytes)),
    })
}

fn verify_bakry_signature(payload_part: &str, signature: &[u8]) -> Result<(), AppError> {
    if signature.len() != 64 { return Err(AppError::validation("توقيع كود الاشتراك غير صالح.")); }
    let public_blob = decode_base64(PUBLIC_KEY_BLOB_BASE64, false)?;
    if public_blob.len() != 72 {
        return Err(AppError::new("LICENSE_PUBLIC_KEY_ERROR", "مفتاح التحقق غير صالح.", "Invalid issuer public key."));
    }
    let digest = sha256(payload_part.as_bytes())?;
    #[cfg(windows)]
    {
        use std::ffi::c_void;
        use std::ptr::{null, null_mut};
        type Handle = *mut c_void;
        #[link(name = "bcrypt")]
        extern "system" {
            fn BCryptOpenAlgorithmProvider(handle: *mut Handle, algorithm: *const u16, implementation: *const u16, flags: u32) -> i32;
            fn BCryptImportKeyPair(algorithm: Handle, import_key: Handle, blob_type: *const u16, key: *mut Handle, input: *mut u8, input_len: u32, flags: u32) -> i32;
            fn BCryptVerifySignature(key: Handle, padding: *mut c_void, hash: *mut u8, hash_len: u32, signature: *mut u8, signature_len: u32, flags: u32) -> i32;
            fn BCryptDestroyKey(key: Handle) -> i32;
            fn BCryptCloseAlgorithmProvider(handle: Handle, flags: u32) -> i32;
        }
        let algorithm_name: Vec<u16> = "ECDSA_P256\0".encode_utf16().collect();
        let blob_name: Vec<u16> = "ECCPUBLICBLOB\0".encode_utf16().collect();
        let mut algorithm: Handle = null_mut();
        let mut key: Handle = null_mut();
        let open = unsafe { BCryptOpenAlgorithmProvider(&mut algorithm, algorithm_name.as_ptr(), null(), 0) };
        if open != 0 { return Err(license_error("LICENSE_CRYPTO_UNAVAILABLE", "مزود ECDSA غير متاح على Windows.", "Windows ECDSA provider unavailable.")); }
        let import = unsafe { BCryptImportKeyPair(algorithm, null_mut(), blob_name.as_ptr(), &mut key, public_blob.as_ptr() as *mut u8, public_blob.len() as u32, 0) };
        if import != 0 {
            unsafe { BCryptCloseAlgorithmProvider(algorithm, 0); }
            return Err(license_error("LICENSE_PUBLIC_KEY_ERROR", "تعذر تحميل مفتاح التحقق.", "Unable to import issuer public key."));
        }
        let verified = unsafe {
            BCryptVerifySignature(key, null_mut(), digest.as_ptr() as *mut u8, digest.len() as u32,
                signature.as_ptr() as *mut u8, signature.len() as u32, 0)
        };
        unsafe { BCryptDestroyKey(key); BCryptCloseAlgorithmProvider(algorithm, 0); }
        if verified != 0 {
            return Err(AppError::new("INVALID_LICENSE_SIGNATURE", "توقيع كود الاشتراك غير صحيح أو تم العبث به.", "License signature verification failed."));
        }
        Ok(())
    }
    #[cfg(not(windows))]
    {
        let _ = digest;
        Err(license_error("WINDOWS_ONLY_LICENSE", "التحقق من كود الاشتراك يتطلب نسخة Windows المحلية.", "License verification requires the Windows desktop app."))
    }
}

fn parse_and_verify_license(token: &str) -> Result<SignedLicensePayload, AppError> {
    let token = token.trim();
    if token.len() > 12_000 { return Err(AppError::validation("كود التفعيل أطول من الحد المسموح.")); }
    let parts: Vec<&str> = token.split('.').collect();
    if parts.len() != 3 || parts[0] != "BKRY1" {
        return Err(AppError::validation("صيغة كود التفعيل غير صحيحة. استخدم كود BKRY1 الصادر من أداة البكري المشتركة."));
    }
    let payload_bytes = decode_base64(parts[1], true)?;
    let signature = decode_base64(parts[2], true)?;
    let payload: SignedLicensePayload = serde_json::from_slice(&payload_bytes)
        .map_err(|_| AppError::validation("بيانات كود التفعيل غير قابلة للقراءة."))?;
    if payload.app != PRODUCT_APP_ID || payload.version != 1 || !is_uuid(&payload.license_id)
        || !is_uuid(&payload.installation_id) || !is_uuid(&payload.nonce)
        || payload.device_fingerprint.len() != 64
        || !payload.device_fingerprint.bytes().all(|byte| byte.is_ascii_hexdigit())
        || !matches!(payload.plan.as_str(), "permanent" | "annual" | "semiannual" | "quarterly" | "custom")
        || payload.issuer_key_id != ISSUER_KEY_ID
    {
        return Err(AppError::validation("الكود لا يخص حسابك ERP أو يحتوي على بيانات ترخيص غير صالحة."));
    }
    let issued = chrono::DateTime::parse_from_rfc3339(&payload.issued_at)
        .map_err(|_| AppError::validation("تاريخ إصدار كود التفعيل غير صحيح."))?;
    let now = chrono::Utc::now();
    if issued.timestamp() > now.timestamp() + 24 * 60 * 60 {
        return Err(AppError::validation("تاريخ إصدار الترخيص يقع في المستقبل."));
    }
    if let Some(expiry) = payload.expires_at.as_deref() {
        let expires = chrono::DateTime::parse_from_rfc3339(expiry)
            .map_err(|_| AppError::validation("تاريخ انتهاء كود التفعيل غير صحيح."))?;
        if expires <= issued || expires <= now {
            return Err(AppError::validation("انتهت صلاحية كود الاشتراك أو تاريخ انتهائه غير صحيح."));
        }
    } else if payload.plan != "permanent" {
        return Err(AppError::validation("هذا النوع من الاشتراك يجب أن يحتوي على تاريخ انتهاء."));
    }
    verify_bakry_signature(parts[1], &signature)?;
    Ok(payload)
}

#[tauri::command]
pub async fn activate_local_license(pool: State<'_, DbPool>, token: String) -> Result<LocalLicenseStatus, AppError> {
    let payload = parse_and_verify_license(&token)?;
    let installation_id = get_or_create_installation_id(&pool).await?;
    let fingerprint = device_fingerprint()?;
    if payload.installation_id.to_ascii_lowercase() != installation_id || payload.device_fingerprint.to_ascii_lowercase() != fingerprint {
        return Err(AppError::new("LICENSE_DEVICE_MISMATCH", "كود التفعيل غير مطابق لهذا الجهاز أو لهذا التثبيت.", "License is not bound to this device or installation."));
    }
    let digest = sha256(token.trim().as_bytes())?;
    let token_fingerprint = digest.iter().map(|byte| format!("{byte:02x}")).collect::<String>();
    let mut tx = pool.begin().await?;
    sqlx::query("UPDATE local_licenses SET status='replaced' WHERE status='active'")
        .execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO local_licenses(license_id,token,token_fingerprint,installation_id,device_fingerprint,
            customer_name,plan,plan_label,issued_at,expires_at,issuer_key_id,status)
         VALUES(?,?,?,?,?,?,?,?,?,?,?,'active')"
    )
    .bind(&payload.license_id).bind(token.trim()).bind(&token_fingerprint)
    .bind(&installation_id).bind(&fingerprint).bind(payload.customer_name.trim()).bind(&payload.plan)
    .bind(if payload.plan_label.trim().is_empty() { &payload.plan } else { &payload.plan_label })
    .bind(&payload.issued_at).bind(&payload.expires_at).bind(&payload.issuer_key_id)
    .execute(&mut *tx).await?;
    sqlx::query(
        "INSERT INTO local_license_history(license_id,token_fingerprint,installation_id,customer_name,plan,
            issued_at,expires_at,activated_at,event)
         VALUES(?,?,?,?,?,?,?,datetime('now'),'activated')"
    )
    .bind(&payload.license_id).bind(&token_fingerprint).bind(&installation_id)
    .bind(payload.customer_name.trim()).bind(&payload.plan).bind(&payload.issued_at).bind(&payload.expires_at)
    .execute(&mut *tx).await?;
    sqlx::query("INSERT OR REPLACE INTO local_license_runtime_state(id,installation_id,last_seen_utc,updated_at) VALUES(1,?,?,datetime('now'))")
        .bind(&installation_id).bind(chrono::Utc::now().to_rfc3339()).execute(&mut *tx).await?;
    tx.commit().await?;
    get_local_license_status_inner(&pool, &installation_id, &fingerprint).await
}

async fn get_local_license_status_inner(pool: &DbPool, installation_id: &str, fingerprint: &str) -> Result<LocalLicenseStatus, AppError> {
    let record: Option<(String,String,String,String,Option<String>,String)> = sqlx::query_as(
        "SELECT customer_name,plan,plan_label,issued_at,expires_at,license_id
         FROM local_licenses WHERE status='active' ORDER BY activated_at DESC LIMIT 1"
    ).fetch_optional(pool).await?;
    let Some((customer_name,plan,plan_label,issued_at,expiry,license_id)) = record else {
        return Ok(LocalLicenseStatus { active:false,state:"unlicensed".to_owned(),message:"لم يتم تفعيل اشتراك هذا الجهاز بعد.".to_owned(),
            customer_name:None,plan:None,plan_label:None,issued_at:None,expires_at:None,installation_id:installation_id.to_owned() });
    };
    let bound: Option<(String,String)> = sqlx::query_as(
        "SELECT installation_id,device_fingerprint FROM local_licenses WHERE license_id=? AND status='active'"
    ).bind(&license_id).fetch_optional(pool).await?;
    if !bound.map(|(id,fp)| id == installation_id && fp == fingerprint).unwrap_or(false) {
        return Ok(LocalLicenseStatus { active:false,state:"device_mismatch".to_owned(),message:"بيانات الاشتراك لا تطابق بصمة هذا الجهاز.".to_owned(),
            customer_name:Some(customer_name),plan:Some(plan),plan_label:Some(plan_label),issued_at:Some(issued_at),
            expires_at:expiry,installation_id:installation_id.to_owned() });
    }
    let current = chrono::Utc::now();
    let previous: Option<String> = sqlx::query_scalar(
        "SELECT last_seen_utc FROM local_license_runtime_state WHERE id=1 AND installation_id=?"
    ).bind(installation_id).fetch_optional(pool).await?;
    if let Some(previous) = previous {
        if let Ok(previous_time) = chrono::DateTime::parse_from_rfc3339(&previous) {
            if current.timestamp() + CLOCK_TOLERANCE_SECONDS < previous_time.timestamp() {
                return Ok(LocalLicenseStatus { active:false,state:"clock_rollback".to_owned(),
                    message:"تم رصد رجوع ساعة Windows للخلف. راجع التاريخ والوقت قبل استخدام الاشتراك.".to_owned(),
                    customer_name:Some(customer_name),plan:Some(plan),plan_label:Some(plan_label),issued_at:Some(issued_at),
                    expires_at:expiry,installation_id:installation_id.to_owned() });
            }
        }
    }
    if let Some(expiry_value) = expiry.as_deref() {
        let expires = chrono::DateTime::parse_from_rfc3339(expiry_value)
            .map_err(|_| AppError::validation("تاريخ انتهاء الترخيص المحفوظ غير صالح."))?;
        if expires <= current {
            return Ok(LocalLicenseStatus { active:false,state:"expired".to_owned(),
                message:"انتهت صلاحية الاشتراك. أصدر كود تجديد من أداة التراخيص المشتركة.".to_owned(),
                customer_name:Some(customer_name),plan:Some(plan),plan_label:Some(plan_label),issued_at:Some(issued_at),
                expires_at:expiry,installation_id:installation_id.to_owned() });
        }
    }
    sqlx::query("INSERT OR REPLACE INTO local_license_runtime_state(id,installation_id,last_seen_utc,updated_at) VALUES(1,?,?,datetime('now'))")
        .bind(installation_id).bind(current.to_rfc3339()).execute(pool).await?;
    Ok(LocalLicenseStatus { active:true,state:"active".to_owned(),message:"الاشتراك المحلي مفعل على هذا الجهاز.".to_owned(),
        customer_name:Some(customer_name),plan:Some(plan),plan_label:Some(plan_label),issued_at:Some(issued_at),
        expires_at:expiry,installation_id:installation_id.to_owned() })
}

#[tauri::command]
pub async fn get_local_license_status(pool: State<'_, DbPool>) -> Result<LocalLicenseStatus, AppError> {
    let installation_id = get_or_create_installation_id(&pool).await?;
    let fingerprint = device_fingerprint()?;
    get_local_license_status_inner(&pool, &installation_id, &fingerprint).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn base64_url_roundtrip_handles_padding() {
        for value in [b"BKRY1".as_slice(), b"license-payload", b"1234567890"] {
            let encoded = encode_base64_url(value);
            assert_eq!(decode_base64(&encoded, true).expect("decode"), value);
        }
    }

    #[test]
    fn uuid_validation_rejects_invalid_values() {
        assert!(is_uuid("d9428888-122b-4c5a-8b0c-7b5a5a5a5a5a"));
        assert!(!is_uuid("not-a-valid-installation-id"));
    }

    #[test]
    fn shared_bakry_public_key_blob_is_the_expected_p256_size() {
        let blob = decode_base64(PUBLIC_KEY_BLOB_BASE64, false).expect("decode public key");
        assert_eq!(blob.len(), 72);
        assert_eq!(&blob[..8], &[0x45, 0x43, 0x53, 0x31, 0x20, 0x00, 0x00, 0x00]);
    }
}
