package wordperch.connector

/** Run only under the private DBus session created by linux_accounts.py. */
internal object AccountRecoveryLab {
    @JvmStatic fun main(args: Array<String>) {
        val home = requireNotNull(System.getenv("HOME"))
        check(System.getenv("XDG_RUNTIME_DIR") == "$home/runtime")
        check(System.getenv("XDG_DATA_HOME") == "$home/data")
        check(System.getenv("DBUS_SESSION_BUS_ADDRESS")?.startsWith("unix:") == true)
        checkRecovery(SecretService(), args.single())
    }
}
