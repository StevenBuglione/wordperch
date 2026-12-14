package wordperch.plugins.kavita

import java.nio.file.Files
import java.nio.file.Path
import java.security.KeyStore
import java.security.cert.CertificateFactory
import java.security.cert.X509Certificate
import javax.net.ssl.TrustManagerFactory
import javax.net.ssl.SSLContext

/** The TLS trust for a Kavita whose certificate comes from the owner's own CA bundle, or null for the system's. */
fun kavitaTrust(path: Path?): SSLContext? {
    if (path == null) return null
    require(Files.isRegularFile(path) && Files.size(path) in 1..65_536) { "Invalid Kavita CA bundle." }
    val certificates = Files.newInputStream(path).use {
        CertificateFactory.getInstance("X.509").generateCertificates(it)
    }
    require(certificates.size in 1..16) { "Use a bounded Kavita CA bundle." }
    val keys = KeyStore.getInstance("PKCS12").apply { load(null, null) }
    certificates.forEachIndexed { index, cert ->
        require(cert is X509Certificate && cert.basicConstraints >= 0) { "Use CA certificates in the Kavita CA bundle." }
        keys.setCertificateEntry("kavita-ca-$index", cert)
    }
    val trust = TrustManagerFactory.getInstance(TrustManagerFactory.getDefaultAlgorithm()).apply { init(keys) }
    return SSLContext.getInstance("TLS").apply { init(null, trust.trustManagers, null) }
}
