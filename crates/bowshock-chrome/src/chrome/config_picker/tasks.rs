use super::*;

fn to_chrome(message: Message) -> Action<ChromeMessage> {
    Action::Own(ChromeMessage::Picker(message))
}

/// Live search `generation` for `text` on a worker thread: answers [`Message::Results`].
pub fn search(generation: u64, text: String, api_base: Option<String>) -> Task<Action<ChromeMessage>> {
    app::worker::perform(
        move || client(api_base.as_deref()).search_text(&text),
        move |result| to_chrome(Message::Results(generation, result.unwrap_or_else(|| Err(TcError::Unreachable("the search stopped".into()))))),
    )
}

/// Downloads `motor`'s curve on a worker thread: answers [`Message::Downloaded`].
pub fn download(motor: Box<RemoteMotor>, api_base: Option<String>) -> Task<Action<ChromeMessage>> {
    let id = motor.motor_id.clone();
    let fetch = move || {
        let found = client(api_base.as_deref()).download(std::slice::from_ref(&*motor))?;
        found.into_iter().next().map(Box::new).ok_or(TcError::NoData(motor.designation.clone()))
    };
    app::worker::perform(fetch, move |result| {
        to_chrome(Message::Downloaded(id, result.unwrap_or_else(|| Err(TcError::Unreachable("the download stopped".into())))))
    })
}

/// Flies `batch` on a worker thread: answers [`Message::Quick`].
pub fn quick_task(batch: Box<quick::Batch>) -> Task<Action<ChromeMessage>> {
    let keys = batch.keys();
    app::worker::perform(
        move || quick::fly(*batch),
        move |result| to_chrome(Message::Quick(result.unwrap_or_else(|| keys.into_iter().map(|k| (k, None)).collect()))),
    )
}

/// Puts the keyboard in the search field.
pub fn focus_search() -> Task<Action<ChromeMessage>> {
    iced::widget::operation::focus(SEARCH_ID)
}

/// Scrolls the results table to `offset` px.
pub fn scroll_table(offset: f32) -> Task<Action<ChromeMessage>> {
    use iced::advanced::widget::operation::Animation;
    use iced::widget::operation::scrollable::{scroll_to, AbsoluteOffset};
    scroll_to(TABLE_ID, AbsoluteOffset { x: None, y: Some(offset) }, Animation::Instant)
}
