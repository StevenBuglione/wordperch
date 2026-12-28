package com.wordperch.app;

public class VoicePulseTest {
    public static void main(String[] args) {
        VoicePulse pulse = new VoicePulse();
        holds("nothing is stuck before it is asked", !pulse.stuck(90_000));
        holds("the first look asks", pulse.asks(1_000));
        holds("a second look waits for the answer", !pulse.asks(2_000));
        holds("a slow answer is waited for", !pulse.stuck(1_000 + VoicePulse.ANSWERS - 1));
        holds("no answer for the whole time is stuck", pulse.stuck(1_000 + VoicePulse.ANSWERS));
        pulse.answered();
        holds("an answer clears it", !pulse.stuck(90_000));
        holds("then the next look asks again", pulse.asks(91_000));
    }

    private static void holds(String what, boolean so) {
        if (!so) throw new AssertionError(what);
        System.out.println("ok " + what);
    }
}
