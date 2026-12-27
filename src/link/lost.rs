//! Why there is no atmosd to talk to.

#[derive(Clone, PartialEq, Eq, Debug)]
pub enum Lost {
    /// Nobody answers at its socket.
    Absent,
    /// There is one, and it says nothing any more.
    Hangs,
    /// It ended the connection.
    Stopped,
    /// This window was open while another version was installed, which only a new one gets on with.
    Updated,
    /// It is of another build, for a reason that isn't known.
    Mismatched,
    /// Anything else, in words that go on after a colon.
    Failed(String),
}

impl Lost {
    /// For an atmosd of another build, which may have said that the program of this window was `replaced`.
    pub(super) fn mismatched(replaced: bool) -> Lost {
        if replaced { Lost::Updated } else { Lost::Mismatched }
    }
}
