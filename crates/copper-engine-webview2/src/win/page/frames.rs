//! Frames for agents (`PageView::frames`, `PageView::call_async_in_frame`;
//! Mac `Frames.swift`).
//!
//! Every frame is reached over CDP. One in the page's own process is a
//! frame of the page's session; one in another process (a cross-site frame,
//! under site isolation) is a target of its own: the first time an agent
//! asks for frames, `Target.setAutoAttach` (flatten, frames only, nothing
//! paused) attaches every such frame now and later, and each attached
//! frame's session is reached with `CallDevToolsProtocolMethodForSession`.
//! [`crate::frame_tree::places`] says which session holds which frame.
//!
//! A call runs as `Runtime.evaluate` in the frame's isolated world
//! (`Page.createIsolatedWorld` in its session). The page's own world of a
//! frame (`browser_evaluate`) has no context id without `Runtime.enable`,
//! which a page can notice, so the call goes through the frame's document
//! instead: read in an isolated world, its node is resolved in the main
//! world (`DOM.describeNode` + `DOM.resolveNode`) and the function is
//! called on it (`Runtime.callFunctionOn`).
//!
//! What it can't do: a frame the browser hasn't committed a document to
//! yet answers nothing; nothing here pauses a frame or enables a domain.

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::time::Duration;

use copper_engine::{EngineError, JsonMap, JsonValue, Result, World};
use serde_json::json;

use super::PageInner;
use crate::cdp as build;
use crate::frame_tree::{self, Numbers, Place};
use crate::win::cdp;
use crate::win::controller::Wv;

/// How long a call in a frame may run (as long as one in the page).
const CALL_LIMIT: Duration = Duration::from_secs(600);
/// A CDP step that is no script of the page's.
const STEP_LIMIT: Duration = Duration::from_secs(15);
/// The world a page-world call reads its frame's document from.
const READER_WORLD: &str = "CopperAgent";
/// The object group a page-world call's handles go in (released after).
const GROUP: &str = "copper-frames";

/// What only frames make: auto-attach `Target.setAutoAttach` for frames only.
fn auto_attach() -> JsonValue {
    json!({
        "autoAttach": true,
        "waitForDebuggerOnStart": false,
        "flatten": true,
        "filter": [{ "type": "iframe" }, { "exclude": true }],
    })
}

/// The page's frames as agents know them.
#[derive(Default)]
pub(crate) struct AgentFrames {
    numbers: RefCell<Numbers>,
    /// Where each numbered frame was at the last listing.
    places: RefCell<HashMap<u32, Place>>,
    /// Attached frame targets' sessions on the current webview.
    sessions: RefCell<Vec<String>>,
    /// The webview generation auto-attach is on for (0: none).
    attached: Cell<u64>,
}

impl PageInner {
    /// `Target.attachedToTarget`: a frame in another process to reach (and
    /// its own cross-site frames, attached the same way).
    pub(super) fn frame_target_attached(self: &Rc<Self>, params: &JsonValue) {
        let is_frame = params
            .pointer("/targetInfo/type")
            .and_then(JsonValue::as_str)
            == Some("iframe");
        let Some(session) = params.get("sessionId").and_then(JsonValue::as_str) else {
            return;
        };
        if !is_frame || self.agent_frames.attached.get() != self.generation.get() {
            return;
        }
        let session = session.to_owned();
        {
            let mut sessions = self.agent_frames.sessions.borrow_mut();
            if !sessions.contains(&session) {
                sessions.push(session.clone());
            }
        }
        let Some(wv) = self.wv() else { return };
        copper_win_rt::spawn_local(async move {
            let attach = cdp::call_in(
                &wv.view,
                Some(&session),
                "Target.setAutoAttach",
                auto_attach(),
                STEP_LIMIT,
            );
            if let Err(e) = attach.await {
                tracing::debug!("frame session {session}: auto-attach: {e}");
            }
        });
    }

    /// `Target.detachedFromTarget`.
    pub(super) fn frame_target_detached(&self, params: &JsonValue) {
        if let Some(session) = params.get("sessionId").and_then(JsonValue::as_str) {
            self.agent_frames
                .sessions
                .borrow_mut()
                .retain(|s| s != session);
        }
    }
}

/// Turn auto-attach on for the current webview, once.
async fn attach(page: &Rc<PageInner>, wv: &Wv) {
    let generation = page.generation.get();
    if page.agent_frames.attached.replace(generation) == generation {
        return;
    }
    page.agent_frames.sessions.borrow_mut().clear();
    match cdp::call_in(
        &wv.view,
        None,
        "Target.setAutoAttach",
        auto_attach(),
        STEP_LIMIT,
    )
    .await
    {
        // The frames there are now are announced with the reply; a beat
        // for their events to be handled.
        Ok(_) => copper_win_rt::sleep(Duration::from_millis(50)).await,
        Err(e) => tracing::debug!("frames: auto-attach: {e}"),
    }
}

/// The frames below the main frame now, numbered (see `PageView::frames`).
pub(super) async fn list(page: &Rc<PageInner>) -> Result<Vec<u32>> {
    page.view().await?;
    page.first_document().await;
    let wv = page.view().await?;
    attach(page, &wv).await;
    let mut trees = vec![(
        None,
        cdp::call_in(&wv.view, None, "Page.getFrameTree", json!({}), STEP_LIMIT).await?,
    )];
    let sessions = page.agent_frames.sessions.borrow().clone();
    for session in sessions {
        match cdp::call_in(
            &wv.view,
            Some(&session),
            "Page.getFrameTree",
            json!({}),
            STEP_LIMIT,
        )
        .await
        {
            Ok(tree) => trees.push((Some(session), tree)),
            Err(e) => tracing::debug!("frame session {session}: {e}"),
        }
    }
    let places = frame_tree::places(&trees, frame_tree::MOST);
    let ids: Vec<String> = places.iter().map(|p| p.frame.clone()).collect();
    let numbers = page.agent_frames.numbers.borrow_mut().assign(&ids);
    *page.agent_frames.places.borrow_mut() = numbers.iter().copied().zip(places).collect();
    Ok(numbers)
}

/// `call_async` in frame `number` (see `PageView::call_async_in_frame`).
pub(super) async fn call(
    page: &Rc<PageInner>,
    number: u32,
    body: &str,
    args: &JsonMap,
    world: &World,
) -> Result<JsonValue> {
    let expression = build::call_async_expression(body, args)?;
    let known = page.agent_frames.places.borrow().get(&number).cloned();
    let place = match known {
        Some(place) => place,
        None => {
            list(page).await?;
            page.agent_frames
                .places
                .borrow()
                .get(&number)
                .cloned()
                .ok_or_else(|| gone(number))?
        }
    };
    let wv = page.view().await?;
    match world.name() {
        Some(name) => {
            let context = context(&wv, &place, name, number).await?;
            let params = build::evaluate(&expression, Some(context), true);
            let reply = cdp::call_in(
                &wv.view,
                place.session.as_deref(),
                "Runtime.evaluate",
                params,
                CALL_LIMIT,
            )
            .await?;
            build::remote_value(reply)
        }
        None => in_page_world(&wv, &place, &expression, number).await,
    }
}

fn gone(number: u32) -> EngineError {
    EngineError::NotFound(format!("frame f{number}"))
}

/// The frame's isolated world `name` (made if its document has none yet).
async fn context(wv: &Wv, place: &Place, name: &str, number: u32) -> Result<i64> {
    let params = json!({ "frameId": place.frame, "worldName": name, "grantUniveralAccess": false });
    let made = cdp::call_in(
        &wv.view,
        place.session.as_deref(),
        "Page.createIsolatedWorld",
        params,
        STEP_LIMIT,
    )
    .await
    .map_err(|_| gone(number))?;
    made.get("executionContextId")
        .and_then(JsonValue::as_i64)
        .ok_or_else(|| gone(number))
}

/// The call in the frame's own world: on its document, resolved there.
async fn in_page_world(wv: &Wv, place: &Place, expression: &str, number: u32) -> Result<JsonValue> {
    let session = place.session.as_deref();
    let step = |method: &'static str, params: JsonValue| {
        cdp::call_in(&wv.view, session, method, params, STEP_LIMIT)
    };
    let reader = context(wv, place, READER_WORLD, number).await?;
    let document = step(
        "Runtime.evaluate",
        json!({ "expression": "document", "contextId": reader, "objectGroup": GROUP, "returnByValue": false }),
    )
    .await?;
    let answer = async {
        let object = document
            .pointer("/result/objectId")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| gone(number))?;
        let node = step("DOM.describeNode", json!({ "objectId": object })).await?;
        let backend = node
            .pointer("/node/backendNodeId")
            .and_then(JsonValue::as_i64)
            .ok_or_else(|| gone(number))?;
        // No executionContextId: the main world of the node's frame.
        let main = step(
            "DOM.resolveNode",
            json!({ "backendNodeId": backend, "objectGroup": GROUP }),
        )
        .await?;
        let on = main
            .pointer("/object/objectId")
            .and_then(JsonValue::as_str)
            .ok_or_else(|| gone(number))?;
        let params = json!({
            "functionDeclaration": format!("function () {{ return {expression}; }}"),
            "objectId": on,
            "awaitPromise": true,
            "returnByValue": true,
            "userGesture": false,
        });
        let reply = cdp::call_in(
            &wv.view,
            session,
            "Runtime.callFunctionOn",
            params,
            CALL_LIMIT,
        )
        .await?;
        build::remote_value(reply)
    }
    .await;
    // Both handles are in GROUP, in their own worlds' sessions (one session).
    let _ = step(
        "Runtime.releaseObjectGroup",
        json!({ "objectGroup": GROUP }),
    )
    .await;
    answer
}
