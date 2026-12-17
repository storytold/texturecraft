/// What the watcher heard from the app
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Heard {
    /// The first frame is on screen
    Ok,
    /// The app ended in a way it reported itself
    Handled,
    /// The pipe closed without a word: the app died
    Closed,
    /// Nothing within the wait
    Nothing,
}
