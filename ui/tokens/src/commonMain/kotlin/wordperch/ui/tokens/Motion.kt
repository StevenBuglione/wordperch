package wordperch.ui.tokens

/**
 * Durations (milliseconds) and springs shared across native, desktop and browser controls.
 * Every animation takes its timing from here. See docs/tv-redesign/motion-standard.md (#75).
 */
object Motion {
    // Springs. A damping ratio of at least 0.82 overshoots by about 1% at most, so nothing bounces.
    const val SETTLE = 0.92f
    const val RESPONSIVE = 0.82f
    const val SCREEN = 310f
    const val SELECTION = 460f
    const val PRESS = 980f

    // The duration scale. Pick the step that matches the size of the change.
    /** An icon or label swap. */
    const val MICRO = 90
    /** A small fade, or a sheet settling out of the way. */
    const val QUICK = 145
    /** Every fade under Reduce Motion, and entering the reader. */
    const val FADE = 180
    /** Content arriving in place, such as a card or answer. */
    const val STANDARD = 240
    /** A score or progress sweep, or a slow breathing indicator. */
    const val EMPHASIS = 520
    /** One turn of a busy indicator. Like a system activity indicator, it keeps turning under Reduce Motion. */
    const val SPIN = 1400

    // The cover moving between the shelf and the book. Return is faster than opening.
    const val BOOK_IN = 490
    const val BOOK_OUT = 390
    /** How long a cover waits for its destination before the move becomes a fade. */
    const val BOOK_MATCH = 460
    /** The opening's first step, kept apart so a cold first layout cannot skip the lift. */
    const val PICKUP = 64

    // Position first, then context. Exit is faster so reading resumes immediately.
    const val TRACK_IN = 145
    const val TOOLS_DELAY = 78
    const val TOOLS_IN = 205
    const val EXIT = 135
    const val FOCUS = 180
    const val IDLE_MS = 4_500L
}
