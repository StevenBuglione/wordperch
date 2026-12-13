package wordperch.ui.tokens

/** Springs shared across native, desktop and browser controls. */
object Motion {
    const val SETTLE = 0.92f
    const val RESPONSIVE = 0.82f
    const val BOOK_IN = 490
    const val BOOK_OUT = 390
    const val SCREEN = 310f
    const val PLAYER = 350f
    const val SELECTION = 460f
    const val PRESS = 980f

    // Position first, then context. Exit is faster so reading resumes immediately.
    const val TRACK_IN = 145
    const val TOOLS_DELAY = 78
    const val TOOLS_IN = 205
    const val EXIT = 135
    const val FOCUS = 180
    const val IDLE_MS = 4_500L
}
