package wordperch.intelligence.sandbox

/**
 * What became of a refreshed sign-in after a read-only agent run (#175, #170): Claude's credentials file or Codex's
 * `auth.json`. Each is checked against the copy the run started from: its shape and account, then a compare-and-swap,
 * so the losing copy is dropped. Only the outcome and when it happened are ever recorded: never the file, a token or
 * an account.
 */
enum class CredentialsOutcome {
    /** Written back to where the reader's sign-in is kept. */
    REFRESHED,
    /** Another run or a new sign-in changed it first; this run's copy was dropped. */
    DISCARDED,
    /** Not the expected shape, or another account's: dropped, and the kept sign-in is unchanged. */
    REJECTED,
    /** The write did not finish; the kept sign-in is the one it had. */
    FAILED,
}
