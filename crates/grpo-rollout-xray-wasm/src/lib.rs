use std::cell::RefCell;

thread_local! {
    static RESULT_BUF: RefCell<Vec<u8>> = const { RefCell::new(Vec::new()) };
}

fn set_result(bytes: Vec<u8>) {
    RESULT_BUF.with(|buf| {
        *buf.borrow_mut() = bytes;
    });
}

#[no_mangle]
pub extern "C" fn alloc(len: usize) -> *mut u8 {
    let mut buf = Vec::<u8>::with_capacity(len);
    let ptr = buf.as_mut_ptr();
    std::mem::forget(buf);
    ptr
}

/// # Safety
/// `ptr` must have been allocated by `alloc(len)`.
#[no_mangle]
pub unsafe extern "C" fn dealloc(ptr: *mut u8, len: usize) {
    if !ptr.is_null() && len > 0 {
        drop(Vec::from_raw_parts(ptr, 0, len));
    }
}

#[no_mangle]
pub extern "C" fn result_ptr() -> *const u8 {
    RESULT_BUF.with(|buf| buf.borrow().as_ptr())
}

#[no_mangle]
pub extern "C" fn result_len() -> usize {
    RESULT_BUF.with(|buf| buf.borrow().len())
}

/// Returns 0 on success (AnalysisReport JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn analyze_rollouts(ptr: *const u8, len: usize) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match grpo_rollout_xray_core::analyze_str(input) {
        Ok(rep) => {
            set_result(rep.to_json().into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Returns 0 on success (DiffReport JSON stored in result buffer), 1 on error.
/// # Safety
/// `ptr_a`/`len_a` and `ptr_b`/`len_b` must point to valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn diff_rollouts(
    ptr_a: *const u8,
    len_a: usize,
    ptr_b: *const u8,
    len_b: usize,
) -> u32 {
    let slice_a = std::slice::from_raw_parts(ptr_a, len_a);
    let slice_b = std::slice::from_raw_parts(ptr_b, len_b);
    let (Ok(a), Ok(b)) = (std::str::from_utf8(slice_a), std::str::from_utf8(slice_b)) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match grpo_rollout_xray_core::diff_rollouts(a, b, 10.0) {
        Ok(rep) => {
            set_result(rep.to_json().into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

/// Returns 0 on success (SVG bytes stored in result buffer), 1 on error.
/// # Safety
/// `ptr` must point to `len` valid UTF-8 bytes.
#[no_mangle]
pub unsafe extern "C" fn render_chart(ptr: *const u8, len: usize, width: u32) -> u32 {
    let slice = std::slice::from_raw_parts(ptr, len);
    let Ok(input) = std::str::from_utf8(slice) else {
        set_result(b"invalid UTF-8 input".to_vec());
        return 1;
    };
    match grpo_rollout_xray_core::analyze_str(input) {
        Ok(rep) => {
            let svg = grpo_rollout_xray_core::render_chart_svg(&rep, width);
            set_result(svg.into_bytes());
            0
        }
        Err(e) => {
            set_result(e.into_bytes());
            1
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wasm_abi_roundtrip_works() {
        let sample = "{\"uid\":\"p1\",\"output\":\"ok\",\"reward\":1.0}\n{\"uid\":\"p1\",\"output\":\"no\",\"reward\":0.0}\n{\"uid\":\"p2\",\"output\":\"no\",\"reward\":0.0}\n{\"uid\":\"p2\",\"output\":\"no\",\"reward\":0.0}";
        let ptr = alloc(sample.len());
        unsafe {
            std::ptr::copy_nonoverlapping(sample.as_ptr(), ptr, sample.len());
            let rc = analyze_rollouts(ptr, sample.len());
            assert_eq!(rc, 0);
            let out_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let json_out = std::str::from_utf8(out_slice).unwrap();
            assert!(json_out.contains("\"effective_batch_pct\":50.00"));

            let rc_svg = render_chart(ptr, sample.len(), 1100);
            assert_eq!(rc_svg, 0);
            let svg_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let svg_out = std::str::from_utf8(svg_slice).unwrap();
            assert!(svg_out.starts_with("<svg "));

            let rc_diff = diff_rollouts(ptr, sample.len(), ptr, sample.len());
            dealloc(ptr, sample.len());
            assert_eq!(rc_diff, 0);
            let diff_slice = std::slice::from_raw_parts(result_ptr(), result_len());
            let diff_out = std::str::from_utf8(diff_slice).unwrap();
            assert!(diff_out.contains("\"regression_detected\":false"));
        }
    }
}
