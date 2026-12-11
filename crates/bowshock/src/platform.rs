//! Per-OS glue around the application icon, the console and documents the OS opens in the app. Everything here is a no-op on the
//! other platforms.

/// macOS: shows the Bowshock logo in the Dock and the Cmd-Tab switcher of a process that is not in an app bundle (`cargo run`,
/// a bare binary); inside `Bowshock.app` the bundle's `.icns` does that and nothing is set. Call on the main thread once the event
/// loop exists (iced boots the program after winit has created the `NSApplication`).
#[cfg(target_os = "macos")]
pub fn set_dock_icon() {
    use objc2::AnyThread;
    use objc2_app_kit::{NSApplication, NSImage};
    use objc2_foundation::{MainThreadMarker, NSData};

    let in_bundle = std::env::current_exe().is_ok_and(|exe| exe.to_string_lossy().contains(".app/Contents/MacOS/"));
    let Some(mtm) = MainThreadMarker::new() else { return };
    if in_bundle {
        return;
    }
    let data = NSData::with_bytes(&bowshock_ui::icons::png(1024));
    let Some(image) = NSImage::initWithData(NSImage::alloc(), &data) else { return };
    // SAFETY: on the main thread (`mtm`) with a valid, retained image.
    unsafe { NSApplication::sharedApplication(mtm).setApplicationIconImage(Some(&image)) };
}

/// Not macOS: the window icon (`logo::window_icon`) and the embedded resource (`build.rs`) cover it.
#[cfg(not(target_os = "macos"))]
pub fn set_dock_icon() {}

/// The documents macOS has asked the app to open (a double-click in Finder, `open -a Bowshock file`, a drop on the Dock icon) that
/// the app has not taken yet, and the waker of the stream that hands them over.
#[cfg(target_os = "macos")]
mod opened {
    use std::collections::VecDeque;
    use std::path::PathBuf;
    use std::sync::{Mutex, PoisonError};
    use std::task::Poll;

    use iced::futures::task::AtomicWaker;
    use objc2::ffi::class_addMethod;
    use objc2::runtime::{AnyClass, AnyObject, Imp, Sel};
    use objc2::sel;
    use objc2_foundation::{NSArray, NSURL};

    static QUEUE: Mutex<VecDeque<PathBuf>> = Mutex::new(VecDeque::new());
    static WAKER: AtomicWaker = AtomicWaker::new();

    /// `-[NSObject application:openURLs:]`, what `NSApplication` sends its delegate for the documents of an Apple Event `odoc`.
    /// Runs on the main thread, during launch for a cold start; queues the file URLs and wakes the stream of [`files`].
    /// Must not panic: it is called from Objective-C.
    extern "C" fn open_urls(_this: &AnyObject, _cmd: Sel, _app: &AnyObject, urls: &NSArray<NSURL>) {
        let mut queue = QUEUE.lock().unwrap_or_else(PoisonError::into_inner);
        for index in 0..urls.count() {
            let url = urls.objectAtIndex(index);
            if let Some(path) = url.isFileURL().then(|| url.to_file_path()).flatten() {
                queue.push_back(path);
            }
        }
        drop(queue);
        WAKER.wake();
    }

    pub fn accept() {
        // winit installs its own `NSApplicationDelegate` when the event loop is created and does not implement this message, so
        // macOS refuses the document ("cannot open files in the format"). The delegate class does not exist yet, and `NSApplication`
        // sends the launch documents before `applicationDidFinishLaunching:`, so the method goes onto `NSObject`, which every
        // delegate inherits from; nothing else sends `application:openURLs:` to other objects.
        let Some(class) = AnyClass::get(c"NSObject") else { return };
        // SAFETY: `open_urls` has the signature of the message (`v@:@@`: void, self, _cmd, the application, the array of URLs);
        // the Objective-C runtime only reads the class and is thread-safe.
        let added = unsafe {
            let imp = std::mem::transmute::<extern "C" fn(&AnyObject, Sel, &AnyObject, &NSArray<NSURL>), Imp>(open_urls);
            class_addMethod(std::ptr::from_ref(class).cast_mut(), sel!(application:openURLs:), imp, c"v@:@@".as_ptr())
        };
        if !added.as_bool() {
            eprintln!("bowshock: cannot receive documents opened from Finder");
        }
    }

    pub fn files() -> impl iced::futures::Stream<Item = PathBuf> {
        iced::futures::stream::poll_fn(|cx| {
            // Registered before the queue is read: a file queued in between wakes the task.
            WAKER.register(cx.waker());
            match QUEUE.lock().unwrap_or_else(PoisonError::into_inner).pop_front() {
                Some(path) => Poll::Ready(Some(path)),
                None => Poll::Pending,
            }
        })
    }
}

/// macOS: makes the app receive the documents Finder opens with it (`application:openURLs:`; they are not command-line arguments
/// there). Call before the event loop is created, at the start of the program.
#[cfg(target_os = "macos")]
pub fn accept_opened_files() {
    opened::accept();
}

/// Not macOS: the path of a document opened with the app is its first command-line argument.
#[cfg(not(target_os = "macos"))]
pub fn accept_opened_files() {}

/// macOS: the documents opened from Finder, in order, as they arrive (the ones that started the app are already waiting).
#[cfg(target_os = "macos")]
pub fn opened_files() -> impl iced::futures::Stream<Item = std::path::PathBuf> {
    opened::files()
}

/// Not macOS: nothing is ever opened from outside.
#[cfg(not(target_os = "macos"))]
pub fn opened_files() -> impl iced::futures::Stream<Item = std::path::PathBuf> {
    iced::futures::stream::pending()
}

/// Windows: release builds use the GUI subsystem (no console window), so a command-line run (`drive`, `import`, `--help`) would
/// lose its output. Attach to the console of the parent process, if there is one, and point unset standard handles at it.
#[cfg(windows)]
pub fn attach_console() {
    use std::ffi::c_void;
    use std::os::windows::io::AsRawHandle;

    #[link(name = "kernel32")]
    extern "system" {
        fn AttachConsole(process_id: u32) -> i32;
        fn GetStdHandle(std_handle: u32) -> *mut c_void;
        fn SetStdHandle(std_handle: u32, handle: *mut c_void) -> i32;
    }
    const ATTACH_PARENT_PROCESS: u32 = u32::MAX;
    const STD_OUTPUT_HANDLE: u32 = -11i32 as u32;
    const STD_ERROR_HANDLE: u32 = -12i32 as u32;
    const INVALID_HANDLE_VALUE: isize = -1;

    // SAFETY: plain kernel32 calls; the handle given to `SetStdHandle` is leaked so it stays open for the life of the process.
    unsafe {
        if AttachConsole(ATTACH_PARENT_PROCESS) == 0 {
            return;
        }
        for which in [STD_OUTPUT_HANDLE, STD_ERROR_HANDLE] {
            let current = GetStdHandle(which);
            if current.is_null() || current as isize == INVALID_HANDLE_VALUE {
                if let Ok(console) = std::fs::OpenOptions::new().write(true).open("CONOUT$") {
                    SetStdHandle(which, console.as_raw_handle());
                    std::mem::forget(console);
                }
            }
        }
    }
}

/// Not Windows: there is no GUI-subsystem split.
#[cfg(not(windows))]
pub fn attach_console() {}
