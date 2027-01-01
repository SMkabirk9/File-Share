//! Files of another device on the Windows clipboard, for pasting into any folder or program.
//! Windows asks for the names first and for the contents only when they are pasted.
use filezy_core::clip::{Clip, Reader};
use std::{cell::RefCell, io::Read, mem::ManuallyDrop, sync::{atomic::{AtomicBool, Ordering}, mpsc, Arc, OnceLock}};
use windows::{core::*, Win32::{Foundation::*, Storage::FileSystem::{FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_NORMAL}, System::{Com::*, DataExchange::*, Memory::*, Ole::*, Threading::GetCurrentThreadId}, UI::{Shell::*, WindowsAndMessaging::*}}};

fn format(name: PCWSTR) -> u16 { unsafe { RegisterClipboardFormatW(name) as u16 } }
fn names() -> u16 { static F: OnceLock<u16> = OnceLock::new(); *F.get_or_init(|| format(CFSTR_FILEDESCRIPTORW)) }
fn contents() -> u16 { static F: OnceLock<u16> = OnceLock::new(); *F.get_or_init(|| format(CFSTR_FILECONTENTS)) }
fn effect() -> u16 { static F: OnceLock<u16> = OnceLock::new(); *F.get_or_init(|| format(CFSTR_PREFERREDDROPEFFECT)) }

fn etc(f: u16, t: TYMED) -> FORMATETC { FORMATETC { cfFormat: f, ptd: std::ptr::null_mut(), dwAspect: DVASPECT_CONTENT.0, lindex: -1, tymed: t.0 as u32 } }

fn memory(b: &[u8]) -> Result<STGMEDIUM> {
    unsafe {
        let h = GlobalAlloc(GMEM_MOVEABLE, b.len())?;
        let p = GlobalLock(h) as *mut u8;
        if p.is_null() { return Err(E_OUTOFMEMORY.into()); }
        std::ptr::copy_nonoverlapping(b.as_ptr(), p, b.len());
        let _ = GlobalUnlock(h);
        Ok(STGMEDIUM { tymed: TYMED_HGLOBAL.0 as u32, u: STGMEDIUM_0 { hGlobal: h }, pUnkForRelease: ManuallyDrop::new(None) })
    }
}

/// Seconds since 1970 as Windows counts: tenths of microseconds since 1601.
fn stamp(s: u64) -> FILETIME { let v = (s + 11_644_473_600) * 10_000_000; FILETIME { dwLowDateTime: v as u32, dwHighDateTime: (v >> 32) as u32 } }

fn list(c: &Clip) -> Vec<u8> {
    let mut out = (c.items.len() as u32).to_le_bytes().to_vec();
    for i in &c.items {
        let mut d = FILEDESCRIPTORW::default();
        let mut flags = FD_ATTRIBUTES.0 | FD_PROGRESSUI.0 | FD_UNICODE.0;
        d.dwFileAttributes = if i.dir { FILE_ATTRIBUTE_DIRECTORY.0 } else { FILE_ATTRIBUTE_NORMAL.0 };
        if !i.dir {
            flags |= FD_FILESIZE.0 | FD_WRITESTIME.0;
            d.nFileSizeHigh = (i.size >> 32) as u32;
            d.nFileSizeLow = i.size as u32;
            d.ftLastWriteTime = stamp(i.mtime);
        }
        d.dwFlags = flags as u32;
        let mut name = [0u16; 260];
        for (a, b) in name.iter_mut().take(259).zip(i.rel.encode_utf16()) { *a = b; }
        d.cFileName = name;
        out.extend_from_slice(unsafe { std::slice::from_raw_parts(&d as *const _ as *const u8, std::mem::size_of::<FILEDESCRIPTORW>()) });
    }
    out
}

#[implement(IDataObject, IDataObjectAsyncCapability)]
struct Data { c: Arc<Clip>, busy: AtomicBool }

impl IDataObject_Impl for Data_Impl {
    fn GetData(&self, f: *const FORMATETC) -> Result<STGMEDIUM> {
        let f = unsafe { &*f };
        if f.cfFormat == names() && f.tymed & TYMED_HGLOBAL.0 as u32 != 0 { return memory(&list(&self.c)); }
        if f.cfFormat == effect() && f.tymed & TYMED_HGLOBAL.0 as u32 != 0 { return memory(&DROPEFFECT_COPY.0.to_le_bytes()); }
        if f.cfFormat == contents() && f.tymed & TYMED_ISTREAM.0 as u32 != 0 {
            let i = f.lindex as usize;
            if f.lindex < 0 || i >= self.c.items.len() || self.c.items[i].dir { return Err(DV_E_LINDEX.into()); }
            let s: IStream = Stream(RefCell::new(self.c.open(i))).into();
            return Ok(STGMEDIUM { tymed: TYMED_ISTREAM.0 as u32, u: STGMEDIUM_0 { pstm: ManuallyDrop::new(Some(s)) }, pUnkForRelease: ManuallyDrop::new(None) });
        }
        Err(DV_E_FORMATETC.into())
    }
    fn GetDataHere(&self, _: *const FORMATETC, _: *mut STGMEDIUM) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn QueryGetData(&self, f: *const FORMATETC) -> HRESULT {
        let f = unsafe { &*f };
        let ok = (f.cfFormat == names() || f.cfFormat == effect()) && f.tymed & TYMED_HGLOBAL.0 as u32 != 0 || f.cfFormat == contents() && f.tymed & TYMED_ISTREAM.0 as u32 != 0;
        if ok { S_OK } else { DV_E_FORMATETC }
    }
    fn GetCanonicalFormatEtc(&self, _: *const FORMATETC, out: *mut FORMATETC) -> HRESULT { unsafe { (*out).ptd = std::ptr::null_mut() }; E_NOTIMPL }
    // Explorer reports how the paste went. There is nothing to do with it.
    fn SetData(&self, _: *const FORMATETC, _: *const STGMEDIUM, _: BOOL) -> Result<()> { Err(E_NOTIMPL.into()) }
    fn EnumFormatEtc(&self, way: u32) -> Result<IEnumFORMATETC> {
        if way != DATADIR_GET.0 as u32 { return Err(E_NOTIMPL.into()); }
        unsafe { SHCreateStdEnumFmtEtc(&[etc(names(), TYMED_HGLOBAL), etc(contents(), TYMED_ISTREAM), etc(effect(), TYMED_HGLOBAL)]) }
    }
    fn DAdvise(&self, _: *const FORMATETC, _: u32, _: Option<&IAdviseSink>) -> Result<u32> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn DUnadvise(&self, _: u32) -> Result<()> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
    fn EnumDAdvise(&self) -> Result<IEnumSTATDATA> { Err(OLE_E_ADVISENOTSUPPORTED.into()) }
}

/// Tells Explorer to copy in the background, so its window stays usable.
impl IDataObjectAsyncCapability_Impl for Data_Impl {
    fn SetAsyncMode(&self, _: BOOL) -> Result<()> { Ok(()) }
    fn GetAsyncMode(&self) -> Result<BOOL> { Ok(TRUE) }
    fn StartOperation(&self, _: Option<&IBindCtx>) -> Result<()> { self.busy.store(true, Ordering::Relaxed); Ok(()) }
    fn InOperation(&self) -> Result<BOOL> { Ok(self.busy.load(Ordering::Relaxed).into()) }
    fn EndOperation(&self, _: HRESULT, _: Option<&IBindCtx>, _: u32) -> Result<()> { self.busy.store(false, Ordering::Relaxed); Ok(()) }
}

#[implement(IStream)]
struct Stream(RefCell<Reader>);

impl ISequentialStream_Impl for Stream_Impl {
    fn Read(&self, to: *mut core::ffi::c_void, n: u32, got: *mut u32) -> HRESULT {
        let b = unsafe { std::slice::from_raw_parts_mut(to as *mut u8, n as usize) };
        let (mut r, mut k) = (self.0.borrow_mut(), 0);
        while k < b.len() {
            match r.read(&mut b[k..]) { Ok(0) => break, Ok(x) => k += x, Err(_) => return STG_E_READFAULT }
        }
        if !got.is_null() { unsafe { *got = k as u32 } }
        if k == b.len() { S_OK } else { S_FALSE }
    }
    fn Write(&self, _: *const core::ffi::c_void, _: u32, _: *mut u32) -> HRESULT { STG_E_ACCESSDENIED }
}
impl IStream_Impl for Stream_Impl {
    fn Seek(&self, d: i64, from: STREAM_SEEK, now: *mut u64) -> Result<()> {
        let mut r = self.0.borrow_mut();
        let base = match from { STREAM_SEEK_SET => 0, STREAM_SEEK_CUR => r.at() as i64, _ => r.size() as i64 };
        let to = base.checked_add(d).filter(|x| *x >= 0).ok_or(Error::from(STG_E_INVALIDFUNCTION))? as u64;
        r.seek(to);
        if !now.is_null() { unsafe { *now = to } }
        Ok(())
    }
    fn SetSize(&self, _: u64) -> Result<()> { Err(STG_E_ACCESSDENIED.into()) }
    fn CopyTo(&self, to: Option<&IStream>, n: u64, got: *mut u64, put: *mut u64) -> Result<()> {
        let to = to.ok_or(Error::from(E_POINTER))?;
        let (mut r, mut b, mut done) = (self.0.borrow_mut(), vec![0u8; 1 << 20], 0u64);
        while done < n {
            let want = (n - done).min(b.len() as u64) as usize;
            let k = r.read(&mut b[..want]).map_err(|_| Error::from(STG_E_READFAULT))?;
            if k == 0 { break; }
            let mut w = 0;
            while w < k { let mut x = 0u32; unsafe { to.Write(b[w..].as_ptr() as *const _, (k - w) as u32, Some(&mut x)).ok()? }; if x == 0 { return Err(STG_E_MEDIUMFULL.into()); } w += x as usize; }
            done += k as u64;
        }
        unsafe { if !got.is_null() { *got = done } if !put.is_null() { *put = done } }
        Ok(())
    }
    fn Commit(&self, _: &STGC) -> Result<()> { Ok(()) }
    fn Revert(&self) -> Result<()> { Ok(()) }
    fn LockRegion(&self, _: u64, _: u64, _: &LOCKTYPE) -> Result<()> { Err(STG_E_INVALIDFUNCTION.into()) }
    fn UnlockRegion(&self, _: u64, _: u64, _: u32) -> Result<()> { Err(STG_E_INVALIDFUNCTION.into()) }
    fn Stat(&self, s: *mut STATSTG, _: &STATFLAG) -> Result<()> {
        unsafe { *s = STATSTG { r#type: STGTY_STREAM.0 as u32, cbSize: self.0.borrow().size(), ..Default::default() } };
        Ok(())
    }
    fn Clone(&self) -> Result<IStream> { Err(E_NOTIMPL.into()) }
}

type Job = (Arc<Clip>, mpsc::Sender<bool>);

/// One thread owns the clipboard data and answers for it as long as the program runs.
fn owner() -> &'static (u32, parking_lot::Mutex<mpsc::Sender<Job>>) {
    static T: OnceLock<(u32, parking_lot::Mutex<mpsc::Sender<Job>>)> = OnceLock::new();
    T.get_or_init(|| {
        let (tx, rx) = mpsc::channel::<Job>();
        let (id_tx, id_rx) = mpsc::channel();
        std::thread::spawn(move || unsafe {
            let _ = OleInitialize(None);
            let mut m = MSG::default();
            // Makes the queue exist before anybody posts to it.
            let _ = PeekMessageW(&mut m, None, WM_USER, WM_USER, PM_NOREMOVE);
            let _ = id_tx.send(GetCurrentThreadId());
            while GetMessageW(&mut m, None, 0, 0).as_bool() {
                if m.message == WM_APP && m.hwnd.is_invalid() {
                    while let Ok((c, done)) = rx.try_recv() {
                        let d: IDataObject = Data { c, busy: AtomicBool::new(false) }.into();
                        // Another program may hold the clipboard for a moment.
                        let ok = (0..20).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(50)); } OleSetClipboard(&d).is_ok() });
                        let _ = done.send(ok);
                    }
                    continue;
                }
                let _ = TranslateMessage(&m);
                DispatchMessageW(&m);
            }
        });
        (id_rx.recv().unwrap_or(0), parking_lot::Mutex::new(tx))
    })
}

pub fn put(c: Arc<Clip>) -> bool {
    let (id, tx) = owner();
    let (a, b) = mpsc::channel();
    if tx.lock().send((c, a)).is_err() || unsafe { PostThreadMessageW(*id, WM_APP, WPARAM(0), LPARAM(0)) }.is_err() { return false; }
    b.recv_timeout(std::time::Duration::from_secs(5)).unwrap_or(false)
}

/// Full paths of the files that were copied in Explorer.
pub fn take() -> Vec<String> {
    unsafe {
        if IsClipboardFormatAvailable(CF_HDROP.0 as u32).is_err() || !(0..10).any(|i| { if i > 0 { std::thread::sleep(std::time::Duration::from_millis(30)); } OpenClipboard(None).is_ok() }) { return vec![]; }
        let v = GetClipboardData(CF_HDROP.0 as u32).map(|h| {
            let h = HDROP(h.0);
            (0..DragQueryFileW(h, u32::MAX, None)).map(|i| {
                let mut b = vec![0u16; DragQueryFileW(h, i, None) as usize + 1];
                let k = DragQueryFileW(h, i, Some(&mut b)) as usize;
                String::from_utf16_lossy(&b[..k])
            }).filter(|p| !p.is_empty()).collect()
        }).unwrap_or_default();
        let _ = CloseClipboard();
        v
    }
}
