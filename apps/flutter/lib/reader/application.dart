import 'dart:async';
import 'dart:math' as math;

import 'package:appflowy_editor/appflowy_editor.dart'
    show AppFlowyEditorLocalizations;
import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../data/diagnostics/reports.dart';
import '../data/offline/kept_covers.dart';
import '../data/offline/storage.dart' show ownerKey;
import '../data/page_opening.dart';
import '../data/reader_account.dart';
import '../data/system_shelf.dart';
import '../data/tv_people.dart';
import '../domain/ai_account.dart';
import '../domain/device_report.dart' show screenName;
import '../kit.dart';
import '../ui/clear_top.dart';
import '../ui/clock_ink.dart';
import '../ui/glass_ink.dart';
import '../ui/ground.dart';
import '../ui/keyboard_drag.dart';
import '../ui/page_edge.dart';
import '../ui/shades.dart';
import '../ui/system_ink.dart';
import 'access_page.dart';
import 'climb.dart';
import 'components.dart';
import 'couch/people.dart';
import 'device_style.dart';
import 'devices/approval_watch.dart';
import 'diagnostics/mark.dart';
import 'empty_library.dart';
import 'finish_account.dart';
import 'front/couch/unreached.dart';
import 'home_outline.dart';
import 'i18n/language.dart';
import 'offline_home.dart';
import 'opening_curtain.dart';
import 'owner_page.dart' if (dart.library.js_interop) 'owner_web.dart';
import 'page_arrival.dart';
import 'pair_screen.dart';
import 'perch/director.dart';
import 'perch/farewell.dart';
import 'perch/ghost.dart';
import 'perch/look.dart';
import 'portrait_dock.dart';
import 'quiet_warm_up.dart';
import 'session_host.dart';
import 'setup_page.dart';
import 'signed_in_check.dart';
import 'sound_host.dart';
import 'sound_room.dart';
import 'television.dart';
import 'watch/film_room.dart';
import 'welcome.dart';
import 'wide/escape.dart';
import 'workspace.dart';

String? invitationFrom(Uri here) {
  final fragment = Uri.tryParse(here.fragment);
  final name =
      here.queryParameters['invite'] ?? fragment?.queryParameters['invite'];
  return name == null || name.trim().isEmpty ? null : name;
}

class ReaderApplication extends StatefulWidget {
  const ReaderApplication(
    this.api, {
    super.key,
    this.navigate,
    this.wearPage,
    this.systemBlur = false,
    this.invitation,
    this.takePair,
    this.takeAgent,
    this.takeHandoff,
    this.startPath = const [],
    this.history,
    this.style,
    this.signInCode,
    this.setupCode,
    this.setupBegun = false,
    this.changeServer,
    this.signInLost,
    this.perch,
    this.people,
    this.browser = kIsWeb,
    this.opening,
  });
  final PageOpening? opening;
  final PerchDirector? perch;
  final TvPeople? people;
  final Api api;
  final String? invitation, signInCode, setupCode;
  final String? Function()? takePair, takeAgent;
  final SignInLink? Function()? takeHandoff;
  final List<String> startPath;
  final BrowserHistory? history;
  final DeviceStyle? style;
  final ValueChanged<Uri>? navigate;
  final ValueChanged<Color>? wearPage;
  final bool systemBlur, browser, setupBegun;
  final ServerChange? changeServer;
  final bool Function()? signInLost;
  @override
  State<ReaderApplication> createState() => _ReaderApplication();
}

_Start _known(ReaderIdentity reader) =>
    (reader: reader, entrance: null, offline: null, who: false);

typedef _Start = ({
  Entrance? entrance,
  ReaderIdentity? reader,
  OfflineLibrary? offline,
  bool who,
});

class _ReaderApplication extends State<ReaderApplication>
    with WidgetsBindingObserver {
  late final access = Access(
    widget.api,
    browser: widget.browser,
    navigate: widget.navigate,
    result: widget.signInCode,
  );
  late final PerchDirector? _ownPerch = widget.perch == null
      ? PerchDirector(() => widget.style?.settings)
      : null;
  PerchDirector get perch => widget.perch ?? _ownPerch!;
  late Future<_Start> start;
  int generation = 0;
  late ReaderNavigation routes = _navigation();
  late Shades? shades = _shades();
  late final reports = DeviceReports.of(widget.api);
  late ReaderLocation link = ReaderLocation(widget.startPath);
  bool entered = false, setupLater = false, finishAsked = false;
  SignedInCheck? _check;
  @override
  void initState() {
    super.initState();
    WidgetsBinding.instance.addObserver(this);
    widget.style?.addListener(_restyle);
    if (widget.opening case final opening?) {
      dropInk.led = true;
      perch
        ..plain = opening.plain
        ..meet(() => opening.clock);
    }
    start = _restore();
  }

  Widget _curtained(Widget child) => switch (widget.opening) {
    final opening? => OpeningCurtain(
      opening,
      carriesOn: () => perch.onStage && perch.waiting,
      handOver: perch.takeOver,
      child: QuietWarmUp(opening, child: child),
    ),
    _ => QuietWarmUp(null, child: child),
  };

  Widget _edged(Color canvas, Widget child) {
    final page = SystemBlur(
      widget.systemBlur,
      child: widget.systemBlur ? BelowSystemBlur(child: child) : child,
    );
    return switch (widget.wearPage) {
      final wear? => PageEdge(
        canvas: canvas,
        wear: wear,
        shades: shades,
        child: page,
      ),
      _ => page,
    };
  }

  Shades? _shades() => widget.wearPage == null ? null : Shades();

  @override
  Future<bool> didPopRoute() async => routes.uncover();

  ReaderNavigation _navigation() =>
      ReaderNavigation(widget.history)..shown = reports == null ? null : _shown;

  void _shown(ReaderLocation place) => scheduleMicrotask(
    () => reports?.shows(
      screenName(place.parts, tv: widget.api.isDisplay),
      book: const {'book', 'reader'}.contains(place.key) ? place.id : null,
    ),
  );

  void _belongs(String? reader) {
    final reports = this.reports;
    if (reports == null) return;
    final api = widget.api;
    unawaited(
      reader == null
          ? reports.signedOut()
          : reports.signedIn(
              api,
              ownerKey(api.server, reader, display: api.isDisplay),
            ),
    );
    WidgetsBinding.instance.addPostFrameCallback((_) => reports.started());
  }

  void _language(int version) {
    if (!mounted || version != generation) return;
    unawaited(
      widget.style?.restoreLanguage(
        ReaderAccount(widget.api),
        () => mounted && generation == version,
      ),
    );
  }

  Future<_Start> _restore() async {
    final version = generation;
    ReaderIdentity? identity;
    try {
      identity = await access.restore();
      if (identity != null || widget.api.isDisplay) _language(version);
    } on ApiFailure catch (e) {
      if (!e.unavailable || link.key == 'admin' || link.key == 'setup') rethrow;
      final offline = await offlineLibrary(widget.api);
      if (offline == null) rethrow;
      _belongs(offline.reader);
      return (reader: null, entrance: null, offline: offline, who: false);
    }
    var who = false;
    if (widget.people case final people?) {
      (identity, who) = await people.whoIsHere(identity, access.restore);
    }
    _belongs(identity?.id);
    if (identity == null) {
      final empty = widget.people?.all.isEmpty ?? true;
      if (widget.api.isDisplay && empty) await forgetKeptCovers();
      unawaited(const SystemShelf().clear());
      widget.style?.settings.rememberHome(null);
    }
    return (
      reader: identity,
      offline: null,
      who: who,
      entrance: identity == null && !widget.api.isDisplay
          ? await access.entrance()
          : null,
    );
  }

  void reset([ReaderIdentity? identity]) {
    _unwatch();
    if (!mounted) return;
    _forgetPictures();
    setState(() {
      generation++;
      if (identity != null) {
        _belongs(identity.id);
        _language(generation);
      }
      if (entered || const {'setup', 'admin', 'signin'}.contains(link.key)) {
        link = ReaderLocation.home;
      }
      routes.close();
      routes = _navigation();
      shades = _shades();
      start = identity == null ? _restore() : Future.value(_known(identity));
    });
  }

  void _forgetPictures() => PaintingBinding.instance.imageCache
    ..clear()
    ..clearLiveImages();

  bool _firstFinish() {
    final first = !finishAsked;
    finishAsked = true;
    return first;
  }

  Widget _finishing(ReaderIdentity reader, Widget child) =>
      FinishAccountOnOpening(
        widget.api,
        reader,
        first: _firstFinish,
        child: child,
      );

  void _watch(ReaderIdentity reader) {
    if (_check?.reader.id != reader.id) {
      _check?.close();
      _check = SignedInCheck(reader, ask: access.restore, left: reset);
    }
    widget.api.onUnauthorized = _check!.refused;
  }

  void _unwatch() {
    widget.api.onUnauthorized = null;
    _check?.close();
    _check = null;
  }

  void postponeSetup() {
    setupLater = true;
    reset();
  }

  @override
  void dispose() {
    WidgetsBinding.instance.removeObserver(this);
    _unwatch();
    routes.close();
    widget.style?.removeListener(_restyle);
    widget.api.close();
    if (widget.people != null) _forgetPictures();
    _ownPerch?.dispose();
    super.dispose();
  }

  Tones get tones =>
      interfaceTones(context, widget.style, tv: widget.api.isDisplay);

  void _restyle() => setState(() {});
  @override
  Widget build(BuildContext context) => Stack(
    fit: StackFit.expand,
    textDirection: TextDirection.ltr,
    children: [_application(context), PerchFarewell(perch)],
  );

  Widget _application(BuildContext context) => MaterialApp(
    key: ValueKey(generation),
    debugShowCheckedModeBanner: false,
    navigatorObservers: [routes, ?shades],
    onGenerateInitialRoutes: (_) {
      final path = widget.browser && generation == 0
          ? widget.startPath
          : const <String>[];
      return [
        MaterialPageRoute<void>(
          settings: RouteSettings(
            name: '/${path.map(Uri.encodeComponent).join('/')}',
          ),
          builder: _entry,
        ),
      ];
    },
    onGenerateRoute: (_) => null,
    builder: (c, child) => StyleScope(
      widget.style,
      child: AccessibleInterface(
        ToneScope(
          tones,
          child: SessionHost(
            reset,
            changeServer: widget.changeServer,
            people: widget.people,
            child: widget.api.isDisplay
                ? Television(
                    child: EscapeCloses(
                      pages: () => routes.navigator,
                      child: child!,
                    ),
                  )
                : ClockInk(
                    resting: tones == Tones.paper
                        ? Brightness.dark
                        : Brightness.light,
                    show: SystemInk.show,
                    child: _edged(
                      tones.navigationCanvas,
                      ClockTap(
                        child: DevelopmentMark(
                          widget.api,
                          child: _curtained(
                            EscapeCloses(
                              pages: () => routes.navigator,
                              child: KeyboardDrag(
                                widget.api.isDisplay
                                    ? child!
                                    : FilmRoom(child: SoundHost(child: child!)),
                              ),
                            ),
                          ),
                        ),
                      ),
                    ),
                  ),
          ),
        ),
      ),
    ),
    title: 'WordPerch',
    supportedLocales: readerLocales,
    locale: languageLocale(widget.style?.language ?? deviceLanguage),
    localizationsDelegates: const [
      ReaderStringsDelegate(),
      AppFlowyEditorLocalizations.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    theme: readerTheme(tones, phone: displayOf(context).mobile),
  );

  Widget _entry(BuildContext context) {
    final phone = displayOf(context).mobile;
    return _screen(
      !phone
          ? 0
          : displayOf(context).short
          ? math.max(10, MediaQuery.paddingOf(context).bottom)
          : PortraitDock.floor(
              MediaQuery.paddingOf(context).bottom,
              keyboard: MediaQuery.viewInsetsOf(context).bottom > 0,
            ),
      phone ? MediaQuery.viewInsetsOf(context) : null,
    );
  }

  Widget? _opening() {
    if (widget.api.isDisplay) {
      return Unreached(
        widget.api,
        reset,
        other: widget.changeServer,
        asking: true,
      );
    }
    if (!HomeOutline.fits(context)) return null;
    final shape = widget.style?.settings.homeShape;
    return shape == null || link.key != 'home'
        ? const OpeningMark()
        : ToneGround(tones.navigationCanvas, child: HomeOutline(shape));
  }

  Widget _arriving(_Start s, WidgetBuilder page) {
    final library =
        (s.reader?.libraryAvailable ?? false) &&
        (widget.style?.settings.welcomed ?? true);
    final toHome = library && link.key == 'home' && s.offline == null;
    final shown = Builder(builder: page);
    return toHome ? shown : Arrived(library: library, child: shown);
  }

  Widget _screen(double safeBottom, EdgeInsets? phoneInsets) {
    final phone = phoneInsets != null;
    final sides = MediaQuery.paddingOf(context).horizontal;
    Widget inside(Widget page, {required bool kept}) => SafeArea(
      left: kept,
      top: kept,
      right: kept,
      bottom: kept && !phone,
      minimum: EdgeInsets.only(bottom: kept ? safeBottom : 0),
      child: Builder(
        builder: (context) => MediaQuery.removePadding(
          context: context,
          removeBottom: kept && phone,
          child: kept ? BetweenSides(sides, child: page) : page,
        ),
      ),
    );
    return Scaffold(
      body: inside(
        kept: !phone && !widget.api.isDisplay,
        Pending(
          start,
          (s) => _arriving(s, (context) {
            if (s.offline case final saved?) {
              return OfflineHome(widget.api.server, saved, reset);
            }
            if (!widget.api.isDisplay) {
              final route = generation == 0
                  ? widget.startPath
                  : const <String>[];
              final ownerPath = route.firstOrNull == 'admin';
              final setup =
                  route.firstOrNull == 'setup' ||
                  (s.entrance?.resumeSetup == true &&
                      !setupLater &&
                      phoneSetup(context, access)) ||
                  s.entrance?.form == AccessForm.claim;
              if (setup ||
                  (ownerPath &&
                      s.reader == null &&
                      s.entrance?.admin != true)) {
                routes.root(ReaderLocation.setup);
                perch.step = null;
                return SetupPage(
                  access,
                  reading: s.reader != null,
                  code: generation == 0 ? widget.setupCode : null,
                  begun: generation == 0 && widget.setupBegun,
                  changeServer: widget.changeServer,
                  later: postponeSetup,
                  done: reset,
                  openAdmin: () => showPage<void>(
                    context,
                    OwnerPage(access, reader: s.reader != null),
                    location: ReaderLocation.admin,
                  ),
                );
              }
              final inSettings =
                  s.reader != null &&
                  widget.browser &&
                  displayOf(context).roomy;
              if (ownerPath && !inSettings) {
                routes.root(ReaderLocation(route));
                return OwnerPage(
                  access,
                  reader: s.reader != null,
                  initial: route.elementAtOrNull(1),
                );
              }
            }
            if (s.reader case final reader?) {
              perch.leave();
              if (!reader.libraryAvailable && !widget.api.isDisplay) {
                entered = true;
                _watch(reader);
                return _finishing(
                  reader,
                  ApprovalWatch(
                    widget.api,
                    me: reader.name,
                    child: EmptyLibrary(access, reader),
                  ),
                );
              }
              final style = StyleScope.of(context);
              if (!widget.api.isDisplay &&
                  style != null &&
                  !style.settings.welcomed) {
                return Welcome(reader.name);
              }
              entered = true;
              _watch(reader);
              final workspace = Builder(
                builder: (context) => MediaQuery(
                  data: MediaQuery.of(
                    context,
                  ).copyWith(viewInsets: phoneInsets),
                  child: ApprovalWatch(
                    widget.api,
                    me: reader.name,
                    child: SoundRoom(
                      root: true,
                      Workspace(
                        access,
                        reader,
                        reset,
                        safeBottom: safeBottom,
                        initial: link,
                        takeHandoff: widget.browser ? widget.takeHandoff : null,
                        takePair: widget.browser ? widget.takePair : null,
                        takeAgent: widget.browser ? widget.takeAgent : null,
                      ),
                    ),
                  ),
                ),
              );
              return inside(
                widget.api.isDisplay
                    ? workspace
                    : _finishing(reader, workspace),
                kept: phone,
              );
            }
            if (widget.people case final people? when s.who) {
              return WhoReads(widget.api, people);
            }
            if (widget.api.isDisplay) {
              return PairScreen(
                widget.api,
                reset,
                widget.changeServer,
                lost: widget.signInLost?.call() ?? false,
                people: widget.people,
              );
            }
            routes.root(
              link.key == 'home' ? ReaderLocation.signIn : link.public,
            );
            return AccessPage(
              access,
              s.entrance!,
              reset,
              perch: perch,
              invitation: generation == 0 ? widget.invitation : null,
              navigate: widget.navigate,
              changeServer: widget.changeServer,
              resumeSetup: s.entrance!.resumeSetup
                  ? () {
                      setupLater = false;
                      reset();
                    }
                  : null,
            );
          }),
          waiting: perch.onStage && perchSignIn(context)
              ? PerchWaiting(perch)
              : _opening(),
          failure: (error) => Arrived(
            child: widget.api.isDisplay
                ? CouchFailure(
                    widget.api,
                    error,
                    reset,
                    other: widget.changeServer,
                  )
                : Notice(
                    humanError(error),
                    retry: reset,
                    alternative: widget.changeServer,
                  ),
          ),
        ),
      ),
    );
  }
}
