use crate::named::named_enum;

named_enum! {
    /// Where a key is pressed; names the `[keys.<context>]` config tables.
    Context {
        Global => "global",
        Projects => "projects",
        Sessions => "sessions",
        Session => "session",
        Terminal => "terminal",
        Popup => "popup",
        Copy => "copy",
        CopyObject => "copy_object",
    }
}
