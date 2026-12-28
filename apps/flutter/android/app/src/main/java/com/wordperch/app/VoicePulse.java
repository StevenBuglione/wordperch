package com.wordperch.app;

final class VoicePulse {
    static final long ANSWERS = 6_000;
    private static final long NOTHING = -1;
    private long asked = NOTHING;

    boolean asks(long now) {
        if (asked != NOTHING) return false;
        asked = now;
        return true;
    }

    void answered() { asked = NOTHING; }

    boolean stuck(long now) { return asked != NOTHING && now - asked >= ANSWERS; }
}
