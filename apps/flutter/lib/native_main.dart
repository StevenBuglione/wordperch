import 'dart:async';

import 'package:flutter/foundation.dart';
import 'package:http/http.dart' as http;
import 'package:material_ui/material_ui.dart';

import 'data/access.dart' show serverPlace;
import 'data/adding/files_device.dart';
import 'data/api.dart';
import 'data/app_lock.dart';
import 'data/biometrics.dart';
import 'data/device_screen.dart';
import 'data/diagnostics/reports.dart';
import 'data/diagnostics/store_host.dart';
import 'data/left_server.dart';
import 'data/lock_device.dart';
import 'data/native_session.dart';
import 'data/offline/book_files_host.dart';
import 'data/offline/kept_covers.dart';
import 'data/offline/platform_store.dart';
import 'data/offline/sound_files_host.dart';
import 'data/offline/storage.dart';
import 'data/reach.dart';
import 'data/reader_link.dart';
import 'data/this_device.dart';
import 'data/tv_people.dart';
import 'kit.dart';
import 'native/background_inbox.dart';
import 'native/code_scanner.dart';
import 'native/installation.dart';
import 'native/server_field.dart';
import 'native/start_over.dart';
import 'native/tv_vault.dart';
import 'reader/application.dart';
import 'reader/awake.dart';
import 'reader/cover_wall.dart';
import 'reader/device_style.dart';
import 'reader/diagnostics/start.dart';
import 'reader/front/couch/unreached.dart';
import 'reader/i18n/language.dart';
import 'reader/lock/gate.dart';
import 'reader/perch/director.dart';
import 'reader/perch/fresh_step.dart';
import 'reader/perch/look.dart';
import 'reader/perch/scan_page.dart';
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
  final vault = DeviceVault();
  const device = PhoneLockDevice();
  runApp(
    AwakeScope(
      screen: DeviceScreen(),
      child: AppLockGate(
        keeper: AppLockKeeper(vault, device, deviceBiometrics()),
        erase: StartOver(
          installations: Installations(vault, allowLoopback: kDebugMode),
          device: device,
          removeSaved: () async {
            await reports.signedOut();
            await DeviceFiles().clear();
            await DeviceSounds().clear();
            await forgetKeptCovers();
            await forgetAddingFiles();
            await PlatformReports().clear();
          },
          clearVault: vault.clear,
        ).run,
        app: (style) => NativeReader(style: style, reports: reports),
      ),
    ),
  );
}

class NativeReader extends StatefulWidget {
  const NativeReader({
    required this.style,
    this.reports,
    this.installations,
    this.transport = http.Client.new,
    this.scanner = const PhoneCodeScanner(),
    super.key,
  });
  final Installations? installations;
  final http.Client Function() transport;
  final CodeScanner scanner;
  final DeviceStyle style;
  final DeviceReports? reports;
  @override
  State<NativeReader> createState() => _NativeReader();
}

@immutable
class _Arrival {
  const _Arrival(this.destination, this.state, this.name);
  final Destination destination;
  final ServerState state;
  final String? name;
  bool get fresh => state == ServerState.fresh;
}

class _NativeReader extends State<NativeReader> {
  late final installations =
      widget.installations ??
      Installations(
        DeviceVault(),
        allowLoopback: kDebugMode,
        householdTv:
            kReleaseMode &&
            defaultTargetPlatform == TargetPlatform.android &&
            const bool.fromEnvironment('WORDPERCH_HOUSEHOLD_TV'),
      );
  final server = TextEditingController();
  final typing = FocusNode();
  _Arrival? fresh;
  bool perched = false, begun = false;
  late final perch = PerchDirector(() => style.settings);
  Api? api;
  TvPeople? people;
  int _shown = 0;
  String? waiting, invitation, setupCode;
  DeviceStyle get style => widget.style;
  bool tv = false, busy = true, locked = false, restored = false, calm = false;
  String Function(ReaderStrings)? error;
  @override
  void initState() {
    super.initState();
    unawaited(restore());
  }

  @override
  void dispose() {
    server.dispose();
    typing.dispose();
    perch.dispose();
    _leavePeople();
    super.dispose();
  }

  Api buildApi(Uri address, {SessionCookies? cookies}) {
    final session =
        cookies ?? NativeSession(address.origin, installations.vault);
    return Api(
      address,
      client: widget.transport(),
      isDisplay: tv,
      cookies: session,
      device: _device(address, session),
      watch: widget.reports,
    );
  }

  Future<Map<String, String>> _device(
    Uri address,
    SessionCookies session,
  ) async {
    final described = await thisDevice(tv: tv);
    if (tv) return described;
    final left = LeftServer(installations.vault, address, session);
    return {...described, ...await left.headers()};
  }

  Future<void> enter(Uri address) async {
    _leavePeople();
    if (!tv) {
      api = buildApi(address);
      return;
    }
    final found = people = TvPeople(
      installations.vault,
      address,
      open: (cookies) => buildApi(address, cookies: cookies),
      clear: () async {
        if (platformStore() case final store?) await rememberOwner(store, null);
        style.settings.rememberHome(null);
      },
    );
    await found.restore();
    _shown = found.place;
    api = buildApi(address, cookies: found.cookies(found.place));
    found.addListener(_turned);
  }

  void _turned() {
    final found = people;
    if (!mounted || found == null || found.place == _shown) return;
    setState(() {
      _shown = found.place;
      api = buildApi(api!.server, cookies: found.cookies(found.place));
    });
  }

  void _leavePeople() {
    people?.removeListener(_turned);
    people?.dispose();
    people = null;
  }

  Future<void> restore() async {
    if (!busy) {
      setState(() {
        busy = true;
        error = null;
        locked = calm = false;
      });
    }
    try {
      final install = await installations.restore();
      if (!mounted) return;
      _tv = tv = install.tv;
      if (!tv) {
        unawaited(
          widget.scanner.available().then((found) {
            if (mounted && found) setState(() => perch.scans = true);
          }),
        );
      }
      if (tv) {
        FocusManager.instance.highlightStrategy =
            FocusHighlightStrategy.alwaysTraditional;
      }
      if (install.server != null) {
        server.text = install.server.toString();
        await enter(install.server!);
      } else if (installations.lost(lastServer)) {
        calm = true;
        error = (w) => w.tvSignInLostAddress;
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

  Future<_Arrival> ask(Destination destination) async {
    final address = destination.server;
    final naming = tv ? null : serverNamed(address, widget.transport());
    final state = await serverState(address, widget.transport());
    return _Arrival(destination, state, await naming);
  }

  Future<void> open(_Arrival arrival) async {
    final address = arrival.destination.server;
    if (platformStore() case final store?) await rememberOwner(store, null);
    await installations.remember(address);
    if (!mounted) return;
    waiting = fresh = null;
    style.settings.nameServer(arrival.name);
    server.text = address.toString();
    invitation = arrival.destination.invitation;
    setupCode = arrival.destination.setupCode;
    begun = perched && arrival.fresh;
    await enter(address);
  }

  Future<void> connect() async {
    Uri? address;
    await attempt(() async {
      final destination = enteredDestination(
        server.text,
        tv: tv,
        installations: installations,
      );
      address = destination.server;
      perch
        ..address = server.text.trim()
        ..flurry(address!.host.split('').take(16), every: .045);
      final arrival = await ask(destination);
      if (!mounted) return;
      if (tv && arrival.state != ServerState.ready) {
        if (waiting != null) error = (w) => w.setupFinishWebNotYet;
        waiting = readerPage(address!, fragment: '/setup').toString();
      } else {
        await arrive(arrival);
      }
    }, () => address);
  }

  Future<void> arrive(_Arrival arrival) async {
    if (perched && arrival.fresh) {
      fresh = arrival;
    } else {
      await open(arrival);
    }
    perch.flurry(List.filled(arrival.fresh ? 22 : 10, null), every: .03);
  }

  Future<void> attempt(
    Future<void> Function() work,
    Uri? Function() address,
  ) async {
    if (busy) return;
    setState(() {
      busy = true;
      error = null;
      calm = false;
    });
    try {
      await work();
    } on Object catch (e) {
      final barrier = await _barrier(e, address());
      calm = barrier != null;
      error = barrier ?? trouble(e, address());
    } finally {
      if (error != null) perch.refuse();
      if (mounted) setState(() => busy = false);
    }
  }

  Future<String Function(ReaderStrings)?> _barrier(
    Object problem,
    Uri? address,
  ) async {
    if (!tv || address == null || !CouchFailure.silent(problem)) return null;
    final found = await Reach().barrier(address);
    if (found == null) return null;
    return (ReaderStrings words) =>
        '${found.title(words)}. ${found.note(words)}';
  }

  String Function(ReaderStrings) trouble(Object problem, Uri? address) =>
      switch (problem) {
        FormatException() => (w) => w.appConnectEnterAddress,
        ApiFailure(status: 0, code: 'untrusted') =>
          (w) => w.appConnectUntrusted(address),
        ApiFailure(status: 0) => (w) => w.appConnectUnreachable(address),
        ApiFailure() => (w) => w.appConnectNotWordperch,
        _ => (w) => w.optionsStatusStorage,
      };

  Future<void> scan(BuildContext context) async {
    if (busy) return;
    FocusManager.instance.primaryFocus?.unfocus();
    perch.finish();
    setState(() => error = null);
    _Arrival? arrival;
    Destination? asked;
    Object? problem;
    final end = await showPerchScan(
      context,
      scanner: widget.scanner,
      read: (text) {
        final code = scannedCode(text, installations: installations);
        final destination = code.destination;
        if (destination == null) {
          return ScanReading.refused(
            (w) => code.insecure ? w.perchScanPlain : w.perchScanWrong,
          );
        }
        return ScanReading.known(() async {
          asked = destination;
          try {
            final found = arrival = await ask(destination);
            return (ReaderStrings w) => found.fresh
                ? w.perchScanFoundNew
                : destination.invitation != null
                ? w.perchScanFoundInvitation
                : found.name == null
                ? w.perchScanFoundServer
                : w.perchScanFound(found.name);
          } on Object catch (e) {
            problem = e;
            return null;
          }
        });
      },
    );
    if (!mounted) return;
    switch (end) {
      case ScanEnd.found:
        final found = arrival!;
        perch.address = serverPlace(found.destination.server);
        await attempt(() => arrive(found), () => found.destination.server);
      case ScanEnd.unanswered:
        setState(() {
          server.text = asked!.server.toString();
          error = trouble(problem!, asked!.server);
        });
        perch.refuse();
      case ScanEnd.typing:
        typing.requestFocus();
      case null:
    }
  }

  Future<void> change({bool unreached = false}) async {
    final client = api;
    if (client == null) return;
    final left = client.server.host;
    try {
      await forgetKeptCovers();
      if (people case final all?) {
        await all.forget();
      } else {
        final vault = installations.vault, server = client.server;
        if (unreached) {
          final session = NativeSession(server.origin, vault);
          await LeftServer(vault, server, session).remember();
        }
        await vault.write(server.origin, null);
      }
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
        _leavePeople();
        invitation = null;
        setupCode = null;
        begun = false;
        server.clear();
        calm = unreached;
        error = unreached ? (w) => w.settingsChangeServerUnreached(left) : null;
        style.settings.nameServer(null);
      });
    }
  }

  @override
  Widget build(BuildContext context) {
    if (api case final client?) {
      return ReaderApplication(
        client,
        key: ObjectKey(client),
        people: people,
        invitation: invitation,
        setupCode: setupCode,
        setupBegun: begun,
        style: style,
        changeServer: change,
        signInLost: () =>
            installations.lost(people?.secret ?? client.server.origin),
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
      theme: readerTheme(tones, phone: !tv),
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
    perched = !tv && perchSignIn(context);
    if (restored && waiting == null && perched) {
      if (fresh case final arrival?) {
        return PerchFreshStep(
          perch,
          address: serverPlace(arrival.destination.server),
          busy: busy,
          problem: error?.call(w),
          begin: () =>
              attempt(() => open(arrival), () => arrival.destination.server),
          another: () => setState(() {
            fresh = null;
            error = null;
            server.clear();
          }),
        );
      }
      return PerchServerStep(
        perch,
        focus: typing,
        scan: perch.scans ? () => unawaited(scan(context)) : null,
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
    return tv ? CoverWall(null, plain(w)) : SafeArea(child: plain(w));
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
      typed: locked ? null : server,
      content: ServerField(server, tv: tv, go: busy || locked ? null : connect),
      problem: error?.call(w),
      calm: calm,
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
