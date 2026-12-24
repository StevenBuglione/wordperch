import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'data/api.dart';
import 'data/app_lock.dart';
import 'data/biometrics.dart';
import 'data/diagnostics/reports.dart';
import 'data/diagnostics/store_host.dart';
import 'data/lock_device.dart';
import 'data/native_session.dart';
import 'data/offline/book_files_host.dart';
import 'data/offline/platform_store.dart';
import 'data/offline/storage.dart';
import 'data/this_device.dart';
import 'kit.dart';
import 'native/account_preview.dart';
import 'native/background_inbox.dart';
import 'native/installation.dart';
import 'native/server_field.dart';
import 'native/start_over.dart';
import 'reader/application.dart';
import 'reader/device_style.dart';
import 'reader/diagnostics/start.dart';
import 'reader/i18n/language.dart';
import 'reader/lock/gate.dart';
import 'reader/perch/director.dart';
import 'reader/perch/page.dart';
import 'reader/perch/server_step.dart';
import 'reader/server_step.dart';
import 'reader/television.dart';
import 'ui/steady_semantics.dart';

@pragma('vm:entry-point')
Future<void> checkInbox() async {
  WidgetsFlutterBinding.ensureInitialized();
  await pollInbox();
}

var _tv = false;

void main() {
  SteadyBinding.ensureInitialized();
  final reports = watchThisDevice(tv: () => _tv);
  final vault = Vault();
  const device = PhoneLockDevice();
  runApp(
    AppLockGate(
      keeper: AppLockKeeper(vault, device, deviceBiometrics()),
      erase: StartOver(
        installations: Installations(vault, allowLoopback: kDebugMode),
        device: device,
        removeSaved: () async {
          await reports.signedOut();
          await DeviceFiles().clear();
          await PlatformReports().clear();
        },
        clearVault: vault.clear,
      ).run,
      app: (style) => NativeReader(style: style, reports: reports),
    ),
  );
}

class NativeReader extends StatefulWidget {
  const NativeReader({
    required this.style,
    this.reports,
    this.installations,
    this.transport = http.Client.new,
    super.key,
  });
  final Installations? installations;
  final http.Client Function() transport;
  final DeviceStyle style;
  final DeviceReports? reports;
  @override
  State<NativeReader> createState() => _NativeReader();
}

class _NativeReader extends State<NativeReader> {
  late final installations =
      widget.installations ??
      Installations(
        Vault(),
        allowLoopback: kDebugMode,
        householdTv:
            kReleaseMode &&
            defaultTargetPlatform == TargetPlatform.android &&
            const bool.fromEnvironment('WORDPERCH_HOUSEHOLD_TV'),
      );
  final server = TextEditingController();
  late final perch = PerchDirector(() => style.settings);
  Api? api;
  String? waiting, invitation, setupCode;
  DeviceStyle get style => widget.style;
  bool tv = false, busy = true, locked = false, restored = false;
  String Function(ReaderStrings)? error;
  @override
  void initState() {
    super.initState();
    unawaited(restore());
  }

  @override
  void dispose() {
    server.dispose();
    perch.dispose();
    super.dispose();
  }

  Api buildApi(Uri address) => Api(
    address,
    client: widget.transport(),
    isDisplay: tv,
    personal: accountPreview(address, tv: tv),
    cookies: NativeSession(address.origin, installations.vault),
    device: thisDevice(tv: tv),
    watch: widget.reports,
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
      _tv = tv = install.tv;
      if (tv) {
        FocusManager.instance.highlightStrategy =
            FocusHighlightStrategy.alwaysTraditional;
      }
      if (install.server != null) {
        server.text = install.server.toString();
        api = buildApi(install.server!);
      }
    } on Object catch (_) {
      locked = true;
      error = (w) => w.optionsStatusStorage;
    } finally {
      if (mounted) {
        setState(() {
          busy = false;
          restored = true;
        });
      }
    }
  }

  Future<void> connect() async {
    if (busy) return;
    setState(() {
      busy = true;
      error = null;
    });
    Uri? address;
    try {
      final destination = enteredDestination(
        server.text,
        tv: tv,
        installations: installations,
      );
      address = destination.server;
      perch.address = server.text.trim();
      final naming = tv ? null : serverNamed(address, widget.transport());
      final link = await setupLink(address, widget.transport());
      if (!mounted) return;
      if (link != null && tv) {
        if (waiting != null) error = (w) => w.setupFinishWebNotYet;
        waiting = link;
        return;
      }
      if (platformStore() case final store?) await rememberOwner(store, null);
      await installations.remember(address);
      if (!mounted) return;
      waiting = null;
      style.settings.nameServer(await naming);
      server.text = address.toString();
      invitation = destination.invitation;
      setupCode = destination.setupCode;
      api = buildApi(address);
    } on FormatException {
      error = (w) => w.appConnectEnterAddress;
    } on ApiFailure catch (e) {
      error = (w) => e.status == 0
          ? w.appConnectUnreachable(address)
          : w.appConnectNotWordperch;
    } on Object catch (_) {
      error = (w) => w.optionsStatusStorage;
    } finally {
      if (error != null) perch.refuse();
      if (mounted) setState(() => busy = false);
    }
  }

  Future<void> change() async {
    try {
      await installations.vault.write(api!.server.origin, null);
      await installations.remember(null);
    } on Object catch (_) {
      if (mounted) {
        setState(() {
          api = null;
          locked = true;
          error = (w) => w.optionsStatusStorage;
        });
      }
      return;
    }
    if (mounted) {
      setState(() {
        api = null;
        invitation = null;
        setupCode = null;
        server.clear();
        style.settings.nameServer(null);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    if (api case final client?) {
      return ReaderApplication(
        client,
        invitation: invitation,
        setupCode: setupCode,
        style: style,
        changeServer: change,
        perch: perch,
      );
    }
    final tones = interfaceTones(context, style, tv: tv);
    return MaterialApp(
      debugShowCheckedModeBanner: false,
      supportedLocales: readerLocales,
      locale: languageLocale(style.language),
      localizationsDelegates: const [
        ReaderStringsDelegate(),
        ...GlobalMaterialLocalizations.delegates,
      ],
      theme: readerTheme(tones),
      builder: (_, child) => StyleScope(
        style,
        child: AccessibleInterface(
          ToneScope(tones, child: tv ? Television(child: child!) : child!),
        ),
      ),
      home: Scaffold(body: Builder(builder: entry)),
    );
  }

  Widget entry(BuildContext context) {
    final w = context.words;
    if (restored && !tv && waiting == null && perchSignIn(context)) {
      return PerchServerStep(
        perch,
        server: server,
        busy: busy,
        locked: locked,
        problem: error?.call(w),
        connect: connect,
        retry: restore,
        edited: () {
          if (error != null) setState(() => error = null);
        },
      );
    }
    return SafeArea(child: plain(w));
  }

  Widget plain(ReaderStrings w) {
    if (!restored) {
      return Center(
        child: CircularProgressIndicator(semanticsLabel: w.appLoading),
      );
    }
    if (waiting case final link?) {
      return FinishOnWeb(
        tv: tv,
        link: link,
        retry: connect,
        busy: busy,
        problem: error?.call(w),
        another: () => setState(() {
          waiting = null;
          error = null;
        }),
      );
    }
    return ServerStep(
      tv: tv,
      title: w.setupConnectTitle,
      body: w.setupConnectBody,
      content: ServerField(server, tv: tv, go: busy || locked ? null : connect),
      problem: error?.call(w),
      button: locked
          ? w.commonTryAgain
          : busy
          ? w.setupConnecting
          : w.setupContinue,
      submit: busy
          ? null
          : locked
          ? restore
          : connect,
    );
  }
}
