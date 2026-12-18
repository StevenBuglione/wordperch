// Signs WordPerch plugin packages for a registry (#95) with only a JDK 17 or later. The usual tool is the
// `wordperch-plugin` command (plugins/sdk/cli, #269), which makes and reads the same key files and prints the same lines,
// and checks a package before it signs it:
//
//   wordperch-plugin keygen publisher.key
//   wordperch-plugin sign publisher.key my-plugin.wasm
//
// This tool stays as the cross-check that wrote the signature vectors (tests/fixtures/crypto/plugin-signatures.json),
// and it signs any file:
//
//   java tools/plugins/SignPluginPackage.java keygen publisher.key
//       Makes an ed25519 key pair. Writes the private key to publisher.key (owner-only) and prints the public key
//       that server owners add in Admin -> Plugins -> Registries, and its key id.
//
//   java tools/plugins/SignPluginPackage.java sign publisher.key my-plugin.wasm
//       Prints the "package" digest and size and the "signature" object for the package's index entry.
//
// The signed message is "wordperch-plugin-package-v1:" followed by the package's SHA-256 in lowercase hex.
// See docs/v2.0/platform/plugin-publishing.md.

import java.nio.charset.StandardCharsets;
import java.nio.file.Files;
import java.nio.file.Path;
import java.nio.file.attribute.PosixFilePermissions;
import java.security.KeyFactory;
import java.security.KeyPairGenerator;
import java.security.MessageDigest;
import java.security.PrivateKey;
import java.security.PublicKey;
import java.security.Signature;
import java.security.spec.PKCS8EncodedKeySpec;
import java.util.Arrays;
import java.util.Base64;
import java.util.HexFormat;

public class SignPluginPackage {
    private static final String DOMAIN = "wordperch-plugin-package-v1:";

    public static void main(String[] args) throws Exception {
        if (args.length == 2 && args[0].equals("keygen")) keygen(Path.of(args[1]));
        else if (args.length == 3 && args[0].equals("sign")) sign(Path.of(args[1]), Path.of(args[2]));
        else {
            System.err.println("usage: SignPluginPackage keygen <private-key-file> | sign <private-key-file> <package.wasm>");
            System.err.println("wordperch-plugin keygen|sign (plugins/sdk/cli) does the same and checks the package first.");
            System.exit(2);
        }
    }

    private static void keygen(Path file) throws Exception {
        if (Files.exists(file)) throw new IllegalStateException(file + " already exists; not overwriting a key.");
        var pair = KeyPairGenerator.getInstance("Ed25519").generateKeyPair();
        byte[] raw = raw(pair.getPublic());
        String pub = Base64.getEncoder().encodeToString(raw);
        Files.createFile(file, PosixFilePermissions.asFileAttribute(PosixFilePermissions.fromString("rw-------")));
        Files.writeString(file, "private " + Base64.getEncoder().encodeToString(pair.getPrivate().getEncoded()) + "\npublic " + pub + "\n");
        System.out.println("Public key (add this in Admin): " + pub);
        System.out.println("Key id: " + keyId(raw));
        System.out.println("Keep " + file + " private. Anyone with it can sign packages as you.");
    }

    private static void sign(Path keyFile, Path packageFile) throws Exception {
        String privateText = null, publicText = null;
        for (String line : Files.readAllLines(keyFile)) {
            if (line.startsWith("private ")) privateText = line.substring(8).trim();
            if (line.startsWith("public ")) publicText = line.substring(7).trim();
        }
        if (privateText == null || publicText == null) throw new IllegalArgumentException(keyFile + " isn't a key file made by keygen.");
        PrivateKey key = KeyFactory.getInstance("Ed25519").generatePrivate(new PKCS8EncodedKeySpec(Base64.getDecoder().decode(privateText)));
        byte[] bytes = Files.readAllBytes(packageFile);
        String sha = HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(bytes));
        var signer = Signature.getInstance("Ed25519");
        signer.initSign(key);
        signer.update((DOMAIN + sha).getBytes(StandardCharsets.UTF_8));
        String signature = Base64.getEncoder().encodeToString(signer.sign());
        System.out.println("\"package\": {\"url\": \"" + packageFile.getFileName() + "\", \"sha256\": \"" + sha + "\", \"size\": " + bytes.length + "},");
        System.out.println("\"signature\": {\"key\": \"" + keyId(Base64.getDecoder().decode(publicText)) + "\", \"ed25519\": \"" + signature + "\"}");
    }

    private static byte[] raw(PublicKey key) {
        byte[] encoded = key.getEncoded();
        return Arrays.copyOfRange(encoded, encoded.length - 32, encoded.length);
    }

    private static String keyId(byte[] raw) throws Exception {
        return HexFormat.of().formatHex(MessageDigest.getInstance("SHA-256").digest(raw)).substring(0, 16);
    }
}
