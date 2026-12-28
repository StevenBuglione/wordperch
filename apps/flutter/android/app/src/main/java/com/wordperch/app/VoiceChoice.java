package com.wordperch.app;

import java.util.ArrayList;
import java.util.Collection;
import java.util.Comparator;
import java.util.List;
import java.util.Locale;

final class VoiceChoice {
    static final class Offer {
        final String name;
        final Locale locale;
        final int quality;
        private final boolean online, missing;

        Offer(String name, Locale locale, int quality, boolean online, boolean missing) {
            this.name = name;
            this.locale = locale;
            this.quality = quality;
            this.online = online;
            this.missing = missing;
        }

        boolean onDevice() { return !online && !missing; }
    }

    private VoiceChoice() { }

    static List<Offer> listed(Collection<Offer> offers, Locale reader) {
        List<Offer> list = installed(offers, reader);
        list.removeIf(offer -> !offer.locale.getLanguage().equals(reader.getLanguage()));
        return list;
    }

    static Offer instead(Offer usual, Collection<Offer> offers, Locale reader) {
        if (usual != null && usual.onDevice()) return usual;
        List<Offer> list = installed(offers, reader);
        return list.isEmpty() ? null : list.get(0);
    }

    private static List<Offer> installed(Collection<Offer> offers, Locale reader) {
        List<Offer> list = new ArrayList<>(offers);
        list.removeIf(offer -> !offer.onDevice());
        list.sort(Comparator.<Offer>comparingInt(offer -> distance(offer.locale, reader))
            .thenComparingInt(offer -> -offer.quality).thenComparing(offer -> offer.name));
        return list;
    }

    private static int distance(Locale voice, Locale reader) {
        if (voice.equals(reader)) return 0;
        if (voice.getLanguage().equals(reader.getLanguage())) return 1;
        return voice.getLanguage().equals("en") ? 2 : 3;
    }
}
