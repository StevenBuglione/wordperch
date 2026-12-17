package com.wordperch.app;

import java.math.BigInteger;
import java.nio.ByteBuffer;
import java.nio.charset.StandardCharsets;
import java.security.AlgorithmParameters;
import java.security.GeneralSecurityException;
import java.security.KeyFactory;
import java.security.KeyPair;
import java.security.KeyPairGenerator;
import java.security.SecureRandom;
import java.security.interfaces.ECPrivateKey;
import java.security.interfaces.ECPublicKey;
import java.security.spec.ECFieldFp;
import java.security.spec.ECGenParameterSpec;
import java.security.spec.ECParameterSpec;
import java.security.spec.ECPoint;
import java.security.spec.ECPrivateKeySpec;
import java.security.spec.ECPublicKeySpec;
import java.util.Arrays;
import java.util.Base64;
import javax.crypto.Cipher;
import javax.crypto.KeyAgreement;
import javax.crypto.Mac;
import javax.crypto.spec.GCMParameterSpec;
import javax.crypto.spec.SecretKeySpec;

/** Same persisted uncompressed P-256 point, scalar and authentication secret
 * as the installed reader. The local private key never crosses the bridge. */
final class PushKeys {
    final KeyPair pair;
    final byte[] auth;

    private PushKeys(KeyPair pair, byte[] auth) {
        this.pair = pair;
        this.auth = auth;
    }

    static PushKeys create() throws GeneralSecurityException {
        KeyPairGenerator generator = KeyPairGenerator.getInstance("EC");
        generator.initialize(new ECGenParameterSpec("secp256r1"));
        byte[] auth = new byte[16];
        new SecureRandom().nextBytes(auth);
        return new PushKeys(generator.generateKeyPair(), auth);
    }

    private static ECParameterSpec curve() throws GeneralSecurityException {
        AlgorithmParameters parameters = AlgorithmParameters.getInstance("EC");
        parameters.init(new ECGenParameterSpec("secp256r1"));
        return parameters.getParameterSpec(ECParameterSpec.class);
    }

    static String encode(byte[] bytes) {
        return Base64.getUrlEncoder().withoutPadding().encodeToString(bytes);
    }

    private static ECPublicKey point(byte[] raw) throws GeneralSecurityException {
        if (raw.length != 65 || raw[0] != 4) throw new GeneralSecurityException();
        BigInteger x = new BigInteger(1, Arrays.copyOfRange(raw, 1, 33));
        BigInteger y = new BigInteger(1, Arrays.copyOfRange(raw, 33, 65));
        ECParameterSpec spec = curve();
        BigInteger p = ((ECFieldFp) spec.getCurve().getField()).getP();
        if (x.signum() == 0 || x.compareTo(p) >= 0 || y.signum() == 0 || y.compareTo(p) >= 0 ||
                !y.pow(2).mod(p).equals(x.pow(3).add(spec.getCurve().getA().multiply(x))
                        .add(spec.getCurve().getB()).mod(p))) throw new GeneralSecurityException();
        return (ECPublicKey) KeyFactory.getInstance("EC")
                .generatePublic(new ECPublicKeySpec(new ECPoint(x, y), spec));
    }

    static PushKeys restore(String pub, String priv, String auth) throws GeneralSecurityException {
        Base64.Decoder decoder = Base64.getUrlDecoder();
        ECPrivateKeySpec spec = new ECPrivateKeySpec(new BigInteger(1, decoder.decode(priv)), curve());
        return new PushKeys(new KeyPair(point(decoder.decode(pub)),
                KeyFactory.getInstance("EC").generatePrivate(spec)), decoder.decode(auth));
    }

    private static byte[] fixed(BigInteger value) {
        byte[] raw = value.toByteArray();
        byte[] result = new byte[32];
        int length = Math.min(raw.length, 32);
        System.arraycopy(raw, raw.length - length, result, 32 - length, length);
        return result;
    }

    byte[] publicBytes() {
        ECPoint point = ((ECPublicKey) pair.getPublic()).getW();
        return ByteBuffer.allocate(65).put((byte) 4).put(fixed(point.getAffineX()))
                .put(fixed(point.getAffineY())).array();
    }

    byte[] scalar() { return fixed(((ECPrivateKey) pair.getPrivate()).getS()); }

    private static byte[] hmac(byte[] key, byte[]... parts) throws GeneralSecurityException {
        Mac mac = Mac.getInstance("HmacSHA256");
        mac.init(new SecretKeySpec(key, "HmacSHA256"));
        for (byte[] part : parts) mac.update(part);
        return mac.doFinal();
    }

    /** RFC 8291 aes128gcm single-record payload from the WordPerch server. */
    byte[] open(byte[] body) throws GeneralSecurityException {
        if (body.length <= 102 || body[20] != 65) throw new GeneralSecurityException();
        byte[] sender = Arrays.copyOfRange(body, 21, 86);
        KeyAgreement agreement = KeyAgreement.getInstance("ECDH");
        agreement.init(pair.getPrivate());
        agreement.doPhase(point(sender), true);
        byte[] sharedKey = hmac(auth, agreement.generateSecret());
        byte[] ikm = hmac(sharedKey, "WebPush: info\0".getBytes(StandardCharsets.US_ASCII),
                publicBytes(), sender, new byte[]{1});
        byte[] prk = hmac(Arrays.copyOf(body, 16), ikm);
        byte[] key = Arrays.copyOf(hmac(prk,
                "Content-Encoding: aes128gcm\0\1".getBytes(StandardCharsets.US_ASCII)), 16);
        byte[] nonce = Arrays.copyOf(hmac(prk,
                "Content-Encoding: nonce\0\1".getBytes(StandardCharsets.US_ASCII)), 12);
        Cipher cipher = Cipher.getInstance("AES/GCM/NoPadding");
        cipher.init(Cipher.DECRYPT_MODE, new SecretKeySpec(key, "AES"), new GCMParameterSpec(128, nonce));
        byte[] plain = cipher.doFinal(body, 86, body.length - 86);
        int end = plain.length - 1;
        while (end >= 0 && plain[end] == 0) end--;
        if (end < 0 || plain[end] != 2) throw new GeneralSecurityException();
        return Arrays.copyOf(plain, end);
    }
}
