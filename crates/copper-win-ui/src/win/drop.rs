//! Drag and drop from Windows onto a page: files, links and text from other
//! apps, and what a page drags within itself. The window is the only thing
//! OLE can drop on (a page is a visual, not a window), so it is the drop
//! target, and each step goes to the page slot under the pointer.

use std::cell::{Cell, RefCell};

use windows::Win32::Foundation::{HWND, POINT, POINTL};
use windows::Win32::System::Com::IDataObject;
use windows::Win32::System::Ole::{
    DROPEFFECT, DROPEFFECT_NONE, IDropTarget, IDropTarget_Impl, RegisterDragDrop, RevokeDragDrop,
};
use windows::Win32::System::SystemServices::MODIFIERKEYS_FLAGS;
use windows::core::{Ref, Result, implement};

use super::window::host_of;
use crate::tree::NodeId;

/// Take drops on `hwnd` (one of this toolkit's windows) until [`revoke`].
pub(super) fn register(hwnd: HWND) {
    let target: IDropTarget = Target {
        hwnd,
        data: RefCell::default(),
        over: Cell::default(),
    }
    .into();
    // SAFETY: our own window, on its thread, with OLE initialised.
    let _ = unsafe { RegisterDragDrop(hwnd, &target) };
}

pub(super) fn revoke(hwnd: HWND) {
    // SAFETY: as above; the window still exists.
    let _ = unsafe { RevokeDragDrop(hwnd) };
}

#[implement(IDropTarget)]
struct Target {
    hwnd: HWND,
    /// What is being dragged, for a page the pointer reaches later.
    data: RefCell<Option<IDataObject>>,
    /// The slot last told of the drag.
    over: Cell<Option<NodeId>>,
}

impl Target {
    /// Move the drag to screen point `at` (`None`: gone), or `drop` it
    /// there. Returns what the page under it takes.
    fn step(&self, at: Option<&POINTL>, keys: u32, effect: u32, drop: bool) -> DROPEFFECT {
        let data = self.data.borrow().clone();
        // SAFETY: the target is revoked before the window goes.
        let host = unsafe { host_of(self.hwnd) };
        let taken = host.and_then(|h| {
            h.with_ui(|ui| {
                let under = at.and_then(|p| ui.slot_under(POINT { x: p.x, y: p.y }));
                let now = under.map(|(slot, _)| slot);
                let before = self.over.replace(now);
                if before != now
                    && let Some((page, _)) = before.and_then(|s| ui.slots.get(&s))
                {
                    page.drag_leave();
                }
                let ((slot, at), data) = under.zip(data.as_ref())?;
                let (page, _) = ui.slots.get(&slot)?;
                let entering = (before != now).then_some(data);
                let taken = page.drag_over(entering, keys, at, effect);
                Some(if drop {
                    page.drag_drop(data, keys, at, effect)
                } else {
                    taken
                })
            })
        });
        DROPEFFECT(taken.flatten().unwrap_or(DROPEFFECT_NONE.0))
    }
}

impl IDropTarget_Impl for Target_Impl {
    fn DragEnter(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        *self.data.borrow_mut() = data.cloned();
        self.DragOver(keys, at, effect)
    }

    fn DragOver(
        &self,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        // SAFETY: OLE's in-out parameter, valid for the call.
        unsafe { *effect = self.step(Some(at), keys.0, (*effect).0, false) };
        Ok(())
    }

    fn DragLeave(&self) -> Result<()> {
        self.step(None, 0, 0, false);
        *self.data.borrow_mut() = None;
        Ok(())
    }

    fn Drop(
        &self,
        data: Ref<IDataObject>,
        keys: MODIFIERKEYS_FLAGS,
        at: &POINTL,
        effect: *mut DROPEFFECT,
    ) -> Result<()> {
        *self.data.borrow_mut() = data.cloned();
        // SAFETY: as in `DragOver`.
        unsafe { *effect = self.step(Some(at), keys.0, (*effect).0, true) };
        *self.data.borrow_mut() = None;
        self.over.set(None);
        Ok(())
    }
}
