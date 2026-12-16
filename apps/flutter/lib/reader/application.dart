import 'owner_page.dart';
import 'setup_page.dart';
import 'session_host.dart';
import 'television.dart';
import 'pair_screen.dart';
import 'package:appflowy_editor/appflowy_editor.dart'
    show AppFlowyEditorLocalizations;
import 'package:flutter/foundation.dart';
import 'package:flutter/material.dart';
import 'package:flutter_localizations/flutter_localizations.dart';
import '../data/access.dart';
import '../data/api.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'access_page.dart';
import 'components.dart';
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
    this.invitation,
    this.takePair,
    this.startPath = const [],
    this.history,
    this.signInCode,
    this.changeServer,
    this.browser = kIsWeb,
  });
  final Api api;
  final String? invitation, signInCode;
  final String? Function()? takePair;
  final List<String> startPath;
  final BrowserHistory? history;
  final ValueChanged<Uri>? navigate;
  final bool browser;
  final VoidCallback? changeServer;
  @override
  State<ReaderApplication> createState() => _ReaderApplication();
}

typedef _Start = ({Entrance? entrance, ReaderIdentity? reader});

class _ReaderApplication extends State<ReaderApplication> {
  late final access = Access(
    widget.api,
    browser: widget.browser,
    navigate: widget.navigate,
    result: widget.signInCode,
  );
  late Future<_Start> start;
  var generation = 0;
  late ReaderNavigation routes = ReaderNavigation(widget.history);
  late var link = ReaderLocation(widget.startPath);
  bool entered = false;
  @override
  void initState() {
    super.initState();
    start = _restore();
  }

  Future<_Start> _restore() async {
    final identity = await access.restore();
    return (
      reader: identity,
      entrance: identity == null && !widget.api.isDisplay
          ? await access.entrance()
          : null,
    );
  }

  void reset([ReaderIdentity? identity]) {
    widget.api.onUnauthorized = null;
    if (!mounted) return;
    PaintingBinding.instance.imageCache.clear();
    PaintingBinding.instance.imageCache.clearLiveImages();
    setState(() {
      generation++;
      if (entered || const {'setup', 'admin', 'signin'}.contains(link.key)) {
        link = ReaderLocation.home;
      }
      routes.close();
      routes = ReaderNavigation(widget.history);
      start = identity == null
          ? _restore()
          : Future.value((reader: identity, entrance: null));
    });
  }

  @override
  void dispose() {
    widget.api.onUnauthorized = null;
    routes.close();
    widget.api.close();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    key: ValueKey(generation),
    debugShowCheckedModeBanner: false,
    navigatorObservers: [routes],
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
    builder: (c, child) => SessionHost(
      reset,
      child: widget.api.isDisplay ? Television(child: child!) : child!,
    ),
    title: 'WordPerch',
    localizationsDelegates: const [
      AppFlowyEditorLocalizations.delegate,
      ...GlobalMaterialLocalizations.delegates,
    ],
    theme: ThemeData(
      brightness: Brightness.dark,
      fontFamily: 'Inter',
      scaffoldBackgroundColor: base,
      colorScheme: const ColorScheme.dark(
        primary: gold,
        onPrimary: base,
        surface: base,
        secondary: white,
        onSecondary: base,
        secondaryContainer: white,
        onSecondaryContainer: base,
        outline: Color(0xff606063),
      ),
      chipTheme: ChipThemeData(
        shape: const StadiumBorder(),
        side: BorderSide.none,
        backgroundColor: glass,
        selectedColor: white,
        labelStyle: type(15),
        secondaryLabelStyle: type(15, color: base),
        checkmarkColor: base,
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: const Color(0x15ffffff),
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(16),
          borderSide: BorderSide.none,
        ),
      ),
    ),
  );

  Widget _entry(BuildContext context) => Scaffold(
    body: SafeArea(
      child: Pending(
        start,
        (s) => Builder(
          builder: (context) {
            if (widget.browser && !widget.api.isDisplay) {
              final route = generation == 0
                  ? widget.startPath
                  : const <String>[];
              final ownerPath = route.firstOrNull == 'admin';
              final setup =
                  route.firstOrNull == 'setup' ||
                  [
                    AccessForm.claim,
                    AccessForm.recover,
                    AccessForm.connect,
                  ].contains(s.entrance?.form);
              if (setup ||
                  (ownerPath &&
                      s.reader == null &&
                      s.entrance?.admin != true)) {
                routes.root(ReaderLocation.setup);
                return SetupPage(
                  access,
                  reading: s.reader != null,
                  done: reset,
                  openAdmin: () => showPage<void>(
                    context,
                    OwnerPage(access, reader: s.reader != null),
                    location: ReaderLocation.admin,
                  ),
                );
              }
              if (ownerPath) {
                routes.root(ReaderLocation(route, 'Administration'));
                return OwnerPage(
                  access,
                  reader: s.reader != null,
                  initial: route.elementAtOrNull(1),
                );
              }
            }
            if (s.reader case final reader?) {
              entered = true;
              widget.api.onUnauthorized = reset;
              return Workspace(
                access,
                reader,
                reset,
                initial: link,
                takePair: widget.browser ? widget.takePair : null,
              );
            }
            if (widget.api.isDisplay) {
              return PairScreen(widget.api, reset, widget.changeServer);
            }
            routes.root(
              link.key == 'home' ? ReaderLocation.signIn : link.public,
            );
            return AccessPage(
              access,
              s.entrance!,
              reset,
              invitation: generation == 0 ? widget.invitation : null,
              navigate: widget.navigate,
              changeServer: widget.changeServer,
            );
          },
        ),
        retry: reset,
        alternative: widget.changeServer,
      ),
    ),
  );
}
