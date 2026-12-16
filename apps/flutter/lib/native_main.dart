import 'native/account_preview.dart';
import 'native/background_inbox.dart';
import 'data/reading_settings.dart';
import 'reader/device_style.dart';
import 'data/access.dart';
import 'reader/access_page.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'package:http/http.dart' as http;
import 'data/api.dart';
import 'data/native_session.dart';
import 'kit.dart';
import 'native/installation.dart';
import 'reader/application.dart';
import 'reader/components.dart';

@pragma('vm:entry-point')
Future<void> checkInbox() async {
  WidgetsFlutterBinding.ensureInitialized();
  await pollInbox();
}

void main() {
  WidgetsFlutterBinding.ensureInitialized();
  runApp(const NativeReader());
}

class NativeReader extends StatefulWidget {
  const NativeReader({super.key});
  @override
  State<NativeReader> createState() => _NativeReader();
}

class _NativeReader extends State<NativeReader> {
  final installations = Installations(Vault(), allowLoopback: kDebugMode);
  final server = TextEditingController();
  Api? api, waiting;
  DeviceStyle? style;
  bool tv = false, busy = true, locked = false;
  String? error;
  @override
  void initState() {
    super.initState();
    restore();
  }

  @override
  void dispose() {
    waiting?.close();
    style?.dispose();
    server.dispose();
    super.dispose();
  }

  Api buildApi(Uri address) => Api(
    address,
    client: http.Client(),
    isDisplay: tv,
    personal: accountPreview(address, tv: tv),
    cookies: NativeSession(address.origin, installations.vault),
  );
  Future<void> restore() async {
    if (!busy) {
      setState(() {
        busy = true;
        error = null;
        locked = false;
      });
    }
    try {
      final install = await installations.restore();
      if (!mounted) return;
      style ??= DeviceStyle(await ReadingSettings.open(null));
      if (!mounted) return;
      tv = install.tv;
      if (tv) {
        FocusManager.instance.highlightStrategy =
            FocusHighlightStrategy.alwaysTraditional;
      }
      if (install.server != null) {
        server.text = install.server.toString();
        api = buildApi(install.server!);
      }
    } catch (e) {
      locked = true;
      error =
          'Unable to restore this installation. Unlock your device and try again.';
      if (kDebugMode) {
        error = '$error (${e is PlatformException ? e.code : e.runtimeType})';
      }
    } finally {
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> connect() async {
    if (busy) return;
    setState(() {
      busy = true;
      error = null;
    });
    Api? pending;
    try {
      final address = normalizeServer(server.text, allowLoopback: kDebugMode);
      pending = buildApi(address);
      final caps = await pending.get(Operation.capabilities);
      if (caps['apiMajor'] != 2) {
        throw const FormatException(
          'This server needs a compatible WordPerch version.',
        );
      }
      waiting?.close();
      waiting = null;
      if (caps['libraryConfigured'] != true) {
        error = 'Setup isn’t finished yet.';
        waiting = pending;
        pending = null;
        return;
      }
      await installations.remember(address);
      api = pending;
      pending = null;
    } on FormatException catch (e) {
      error = e.message;
    } catch (e) {
      error = humanError(e);
    } finally {
      pending?.close();
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> change() async {
    try {
      await installations.vault.write(api!.server.origin, null);
      await installations.remember(null);
    } catch (_) {
      if (mounted) {
        setState(() {
          api = null;
          locked = true;
          error = "Unlock your device and try again.";
        });
      }
      return;
    }
    if (mounted) {
      setState(() {
        api = null;
        server.clear();
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    if (api case final client?) {
      return ReaderApplication(client, style: style, changeServer: change);
    }
    if (waiting case final client?) {
      return MaterialApp(
        debugShowCheckedModeBanner: false,
        theme: ThemeData.dark().copyWith(scaffoldBackgroundColor: base),
        home: Scaffold(
          body: SafeArea(
            child: AccessPage(
              Access(client, browser: false),
              const Entrance(form: AccessForm.wait),
              (_) {},
              retrySetup: connect,
              setupMessage: busy ? null : error,
              changeServer: busy
                  ? null
                  : () {
                      client.close();
                      setState(() => waiting = null);
                    },
            ),
          ),
        ),
      );
    }
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      theme: ThemeData.dark().copyWith(scaffoldBackgroundColor: base),
      home: Scaffold(
        body: SafeArea(
          child: Center(
            child: SingleChildScrollView(
              padding: const EdgeInsets.all(24),
              child: ConstrainedBox(
                constraints: const BoxConstraints(maxWidth: 480),
                child: Column(
                  children: [
                    text(
                      'Connect to your library',
                      35,
                      book: true,
                      align: TextAlign.center,
                    ),
                    gap(24),
                    TextField(
                      controller: server,
                      autocorrect: false,
                      keyboardType: TextInputType.url,
                      textInputAction: TextInputAction.go,
                      onSubmitted: (_) => connect(),
                      enabled: !busy && !locked,
                      decoration: const InputDecoration(
                        labelText: 'Server address',
                        hintText: 'https://books.example.org',
                        border: OutlineInputBorder(),
                      ),
                    ),
                    gap(22),
                    if (error != null) ...[
                      text(error!, 16, color: gold),
                      gap(14),
                    ],
                    if (busy)
                      const CircularProgressIndicator.adaptive()
                    else if (locked)
                      action("Try again", Icons.refresh, restore, primary: true)
                    else
                      action(
                        'Connect',
                        Icons.arrow_forward,
                        connect,
                        primary: true,
                      ),
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}
