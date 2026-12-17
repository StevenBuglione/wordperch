package com.wordperch.app;

import java.nio.charset.StandardCharsets;
import java.security.GeneralSecurityException;
import java.util.Arrays;
import java.util.Base64;

/** RFC 8291 Appendix A, also used by the original Android PushKeysTest. */
public class FlutterPushKeys {
    public static void main(String[] args) throws Exception {
        String pub = "BCVxsr7N_eNgVRqvHtD0zTZsEc6-VV-JvLexhqUzORcxaOzi6-AYWXvTBHm4bjyPjs7Vd8pZGH6SRpkNtoIAiw4";
        String priv = "q1dXpw3UpT5VOmu_cf_v6ih07Aems3njxI-JWgLcM94";
        String auth = "BTBZMqHH6r4Tts7J_aSIgg";
        PushKeys keys = PushKeys.restore(pub, priv, auth);
        Base64.Decoder decoder = Base64.getUrlDecoder();
        byte[] a = decoder.decode("DGv6ra1nlYgDCS1FRnbzlwAAEABBBP4z9KsN6nGRTbVYI_c7VJSPQTBtkgcy27mlmlMoZIIgDll6e3vCYLocInmYWAmS6TlzAC8wEqKK6PBru3jl7A8");
        byte[] b = decoder.decode("8pfeW0KbunFT06SuDKoJH9Ql87S1QUrdirN6GcG7sFz1y1sqLgVi1VhjVkHsUoEsbI_0LpXMuGvnzQ");
        byte[] body = Arrays.copyOf(a, a.length + b.length);
        System.arraycopy(b, 0, body, a.length, b.length);
        if (!"When I grow up, I want to be a watermelon".equals(
                new String(keys.open(body), StandardCharsets.UTF_8))) throw new AssertionError();
        PushKeys fresh = PushKeys.create();
        PushKeys restored = PushKeys.restore(PushKeys.encode(fresh.publicBytes()), PushKeys.encode(fresh.scalar()),
                PushKeys.encode(fresh.auth));
        if (!Arrays.equals(fresh.publicBytes(), restored.publicBytes())) throw new AssertionError();
        rejected(restored, body);
        rejected(PushKeys.restore(pub, priv, PushKeys.encode(new byte[16])), body);
        body[body.length - 1] ^= 1;
        rejected(keys, body);
        Arrays.fill(body, 22, 86, (byte) 0);
        rejected(keys, body);
        System.out.println("Push wire vector, key restoration and rejection checks passed");
    }

    private static void rejected(PushKeys keys, byte[] message) throws Exception {
        try { keys.open(message); }
        catch (GeneralSecurityException expected) { return; }
        throw new AssertionError("Accepted invalid push");
    }
}
