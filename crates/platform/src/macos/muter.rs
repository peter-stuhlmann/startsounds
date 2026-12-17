//! Mutes other apps with Core Audio process taps (macOS 14.2+): a private tap with the
//! "muted" behaviour keeps the process's audio away from the speakers until the tap is
//! destroyed. Taps die with SoundStarter, so neither a crash nor an app that quits while
//! muted can leave anything muted.

use std::collections::BTreeMap;
use std::ffi::{CStr, c_void};
use std::ptr::{self, NonNull};

use objc2::AnyThread;
use objc2::rc::Retained;
use objc2::runtime::AnyClass;
use objc2_core_audio::{
    AudioObjectGetPropertyData, AudioObjectGetPropertyDataSize, AudioObjectID,
    AudioObjectPropertyAddress, AudioObjectPropertySelector, CATapDescription, CATapMuteBehavior,
    kAudioHardwarePropertyProcessObjectList, kAudioObjectPropertyElementMain,
    kAudioObjectPropertyScopeGlobal, kAudioObjectSystemObject, kAudioProcessPropertyBundleID,
    kAudioProcessPropertyPID,
};
use objc2_core_foundation::{CFRetained, CFString};
use objc2_foundation::{NSArray, NSNumber};
use soundstarter_core::ports::{Muter, PortError, Restored};
use soundstarter_core::process::ProgramId;

use crate::app_bundle::bundle_matches;

const SYSTEM_OBJECT: AudioObjectID = kAudioObjectSystemObject as AudioObjectID;

fn check(status: i32) -> Result<(), PortError> {
    if status == 0 {
        Ok(())
    } else {
        Err(PortError(format!(
            "Core Audio meldet Fehler {status}. Bitte SoundStarter die Audioaufnahme erlauben."
        )))
    }
}

fn address(selector: AudioObjectPropertySelector) -> AudioObjectPropertyAddress {
    AudioObjectPropertyAddress {
        mSelector: selector,
        mScope: kAudioObjectPropertyScopeGlobal,
        mElement: kAudioObjectPropertyElementMain,
    }
}

/// Reads a fixed-size property value of an audio object.
fn read_property<T: Copy>(
    object: AudioObjectID,
    selector: AudioObjectPropertySelector,
    mut value: T,
) -> Option<T> {
    let mut address = address(selector);
    let mut size = u32::try_from(size_of::<T>()).ok()?;
    // SAFETY: all pointers refer to live locals; `size` matches the storage of `value`.
    let status = unsafe {
        AudioObjectGetPropertyData(
            object,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::from(&mut value).cast::<c_void>(),
        )
    };
    (status == 0).then_some(value)
}

/// All process objects Core Audio knows about.
fn process_objects() -> Result<Vec<AudioObjectID>, PortError> {
    let mut address = address(kAudioHardwarePropertyProcessObjectList);
    let mut size = 0u32;
    // SAFETY: pointers to live locals; no qualifier.
    check(unsafe {
        AudioObjectGetPropertyDataSize(
            SYSTEM_OBJECT,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
        )
    })?;
    let mut objects: Vec<AudioObjectID> = vec![0; size as usize / size_of::<AudioObjectID>()];
    if objects.is_empty() {
        return Ok(objects);
    }
    // SAFETY: `objects` provides `size` bytes of writable storage.
    check(unsafe {
        AudioObjectGetPropertyData(
            SYSTEM_OBJECT,
            NonNull::from(&mut address),
            0,
            ptr::null(),
            NonNull::from(&mut size),
            NonNull::new_unchecked(objects.as_mut_ptr().cast::<c_void>()),
        )
    })?;
    objects.truncate(size as usize / size_of::<AudioObjectID>());
    Ok(objects)
}

/// Bundle identifier of an audio process object, if it has one.
fn bundle_id(object: AudioObjectID) -> Option<String> {
    let raw = read_property::<*const CFString>(object, kAudioProcessPropertyBundleID, ptr::null())?;
    // SAFETY: Core Audio returns the string retained (+1); `CFRetained` releases it.
    let string = unsafe { CFRetained::from_raw(NonNull::new(raw.cast_mut())?) };
    Some(string.to_string())
}

/// `AudioHardwareCreateProcessTap(CATapDescription *, AudioObjectID *) -> OSStatus`
type CreateTap = unsafe extern "C" fn(*const CATapDescription, *mut AudioObjectID) -> i32;
/// `AudioHardwareDestroyProcessTap(AudioObjectID) -> OSStatus`
type DestroyTap = unsafe extern "C" fn(AudioObjectID) -> i32;

/// The process-tap API, looked up at run time: it exists from macOS 14.2 on, and linking
/// it directly would keep SoundStarter from starting on older systems.
#[derive(Debug, Clone, Copy)]
struct TapApi {
    create: CreateTap,
    destroy: DestroyTap,
}

impl TapApi {
    fn load() -> Option<Self> {
        AnyClass::get(c"CATapDescription")?;
        let create = symbol(c"AudioHardwareCreateProcessTap")?;
        let destroy = symbol(c"AudioHardwareDestroyProcessTap")?;
        // SAFETY: both symbols come from the CoreAudio framework, and the types above
        // match their C declarations in <CoreAudio/AudioHardware.h>.
        unsafe {
            Some(Self {
                create: std::mem::transmute::<*mut c_void, CreateTap>(create.as_ptr()),
                destroy: std::mem::transmute::<*mut c_void, DestroyTap>(destroy.as_ptr()),
            })
        }
    }

    fn create_muting_tap(self, object: AudioObjectID) -> Result<AudioObjectID, PortError> {
        let processes = NSArray::from_retained_slice(&[NSNumber::numberWithUnsignedInt(object)]);
        // SAFETY: standard allocation and initialisation of a Foundation object; `load`
        // made sure the class exists.
        let description = unsafe {
            CATapDescription::initStereoMixdownOfProcesses(CATapDescription::alloc(), &processes)
        };
        let mut tap: AudioObjectID = 0;
        // SAFETY: plain setters on a live object; the description outlives the call and
        // `tap` is a valid out pointer.
        check(unsafe {
            description.setPrivate(true);
            description.setMuteBehavior(CATapMuteBehavior::Muted);
            (self.create)(Retained::as_ptr(&description), &raw mut tap)
        })?;
        Ok(tap)
    }

    fn destroy_tap(self, tap: AudioObjectID) -> Result<(), PortError> {
        // SAFETY: `tap` was created by `create_muting_tap` and is destroyed once.
        check(unsafe { (self.destroy)(tap) })
    }
}

/// Address of an exported function in the loaded libraries.
fn symbol(name: &CStr) -> Option<NonNull<c_void>> {
    // SAFETY: `RTLD_DEFAULT` searches all loaded images; `name` is NUL-terminated.
    NonNull::new(unsafe { libc::dlsym(libc::RTLD_DEFAULT, name.as_ptr()) })
}

/// [`Muter`] for macOS; mutes on macOS 14.2 and newer.
#[derive(Debug)]
pub struct TapMuter {
    api: Option<TapApi>,
    /// Audio process object → tap that mutes it.
    taps: BTreeMap<AudioObjectID, AudioObjectID>,
}

impl Default for TapMuter {
    fn default() -> Self {
        Self { api: TapApi::load(), taps: BTreeMap::new() }
    }
}

impl Muter for TapMuter {
    fn is_available(&self) -> bool {
        self.api.is_some()
    }

    fn mute(&mut self, program: &ProgramId, pids: &[u32]) -> Result<(), PortError> {
        let Some(api) = self.api else {
            return Ok(());
        };
        for object in process_objects()? {
            if self.taps.contains_key(&object) {
                continue;
            }
            let by_pid = read_property::<i32>(object, kAudioProcessPropertyPID, 0)
                .and_then(|pid| u32::try_from(pid).ok())
                .is_some_and(|pid| pids.contains(&pid));
            if by_pid || bundle_id(object).is_some_and(|id| bundle_matches(&id, program)) {
                self.taps.insert(object, api.create_muting_tap(object)?);
            }
        }
        Ok(())
    }

    fn restore(&mut self) -> Result<Restored, PortError> {
        let taps = std::mem::take(&mut self.taps);
        let Some(api) = self.api else {
            return Ok(Restored::All);
        };
        let mut result = Ok(Restored::All);
        for tap in taps.into_values() {
            if let Err(error) = api.destroy_tap(tap)
                && result.is_ok()
            {
                result = Err(error);
            }
        }
        result
    }

    fn unmute(&mut self, _pids: &[u32]) -> Result<bool, PortError> {
        // Taps vanish with the process that created them; macOS remembers nothing.
        Ok(true)
    }
}

impl Drop for TapMuter {
    fn drop(&mut self) {
        if let Err(error) = self.restore() {
            log::warn!("Taps konnten nicht entfernt werden: {error}");
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lists_audio_processes_and_restores_cleanly() {
        let mut muter = TapMuter::default();
        assert_eq!(muter.is_available(), TapApi::load().is_some());
        if muter.is_available() {
            assert!(process_objects().is_ok());
        }
        muter.mute(&ProgramId::new("invalid.nothing"), &[]).unwrap();
        assert_eq!(muter.restore(), Ok(Restored::All));
        assert_eq!(muter.unmute(&[1]), Ok(true));
    }

    #[test]
    fn without_the_tap_api_nothing_happens() {
        let mut muter = TapMuter { api: None, taps: BTreeMap::new() };
        assert!(!muter.is_available());
        assert_eq!(muter.mute(&ProgramId::new("a"), &[1]), Ok(()));
        assert_eq!(muter.restore(), Ok(Restored::All));
    }

    #[test]
    fn looks_up_exported_functions_only() {
        assert!(symbol(c"AudioObjectGetPropertyData").is_some());
        assert!(symbol(c"NoSuchFunctionAnywhere").is_none());
    }
}
