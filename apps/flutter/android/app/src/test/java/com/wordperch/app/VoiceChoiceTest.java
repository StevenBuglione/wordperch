package com.wordperch.app;

import com.wordperch.app.VoiceChoice.Offer;
import java.util.List;
import java.util.Locale;
import java.util.Objects;
import java.util.stream.Collectors;

public class VoiceChoiceTest {
    private static final Offer CLOUD = new Offer("cloud", Locale.US, 500, true, false);
    private static final Offer INSTALLED = new Offer("installed", Locale.US, 300, false, false);
    private static final Offer MISSING = new Offer("missing", Locale.US, 400, false, true);
    private static final Offer BRITISH = new Offer("british", Locale.UK, 400, false, false);
    private static final Offer BETTER = new Offer("better", Locale.UK, 500, false, false);
    private static final Offer SPANISH = new Offer("spanish", new Locale("es", "ES"), 500, false, false);
    private static final Offer CZECH = new Offer("czech", new Locale("cs", "CZ"), 500, false, false);
    private static final Locale ICELANDIC = new Locale("is", "IS");

    public static void main(String[] args) {
        reads("an installed voice reads when the usual one is online", INSTALLED, CLOUD, Locale.US, CLOUD, INSTALLED);
        reads("the usual voice reads when it is installed", INSTALLED, INSTALLED, Locale.US, BETTER, INSTALLED);
        reads("nothing is asked when the only voice is online", null, CLOUD, Locale.US, CLOUD);
        reads("nothing is asked when the engine names no usual voice and has only an online one", null, null, ICELANDIC, CLOUD);
        reads("nothing is asked when there is no voice", null, null, Locale.US);
        reads("a voice that isn't downloaded yet doesn't count", null, MISSING, Locale.US, MISSING, CLOUD);
        reads("the reader's own country comes first", INSTALLED, CLOUD, Locale.US, BETTER, INSTALLED);
        reads("then the best voice of the language", BETTER, CLOUD, Locale.CANADA, SPANISH, BRITISH, BETTER);
        reads("then English", BRITISH, null, ICELANDIC, CZECH, SPANISH, BRITISH);
        reads("then whatever is installed", CZECH, null, ICELANDIC, SPANISH, CZECH);

        List<Offer> every = List.of(CLOUD, SPANISH, BRITISH, MISSING, INSTALLED);
        String shown = VoiceChoice.listed(every, Locale.US).stream().map(offer -> offer.name).collect(Collectors.joining(" "));
        same("the list shows installed voices of the reader's language", "installed british", shown);
    }

    private static void reads(String what, Offer wanted, Offer usual, Locale reader, Offer... offers) {
        Offer found = VoiceChoice.instead(usual, List.of(offers), reader);
        same(what, wanted == null ? null : wanted.name, found == null ? null : found.name);
    }

    private static void same(String what, String wanted, String found) {
        if (!Objects.equals(wanted, found)) throw new AssertionError(what + ": expected " + wanted + ", got " + found);
        System.out.println("ok " + what);
    }
}
