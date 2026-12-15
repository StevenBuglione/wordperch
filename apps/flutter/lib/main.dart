import 'package:flutter/material.dart';
import 'package:flutter/services.dart';
import 'books.dart';
import 'bridge.dart' if (dart.library.js_interop) 'bridge_web.dart';
import 'kit.dart';
import 'presets.dart';
import 'shelf.dart';
import 'reader.dart';
import 'ask.dart';
import 'notebook.dart';

void main() {
  final q = Uri.base.queryParameters;
  runApp(
    Playground(
      Display.values.byName(q['display'] ?? 'web'),
      Scene.values.byName(q['scene'] ?? 'home'),
      still: q['still'] == '1',
    ),
  );
}

class Playground extends StatefulWidget {
  const Playground(this.display, this.start, {super.key, this.still = false});
  final Display display;
  final Scene start;
  final bool still;
  @override
  State<Playground> createState() => _PlaygroundState();
}

class _PlaygroundState extends State<Playground> {
  final nav = GlobalKey<NavigatorState>();
  final data = Session();
  late bool still = widget.still;
  late Scene scene = widget.start;
  final stack = <Scene>[];
  @override
  void initState() {
    super.initState();
    connect((name, reduce) {
      if (!mounted || !Scene.values.any((s) => s.name == name)) return;
      setState(() => still = reduce);
      final target = Scene.values.byName(name);
      nav.currentState!.popUntil((r) => r.isCurrent && r is! PopupRoute);
      data.choose(0, 6);
      if (target == Scene.reader || target == Scene.playing) data.begin();
      data.contextBook = 0;
      data.prompt = question;
      data.answer = reply;
      if (target == Scene.reader || target == Scene.playing) {
        data.word = 0;
        data.wpm = 350;
      }
      if (target == Scene.notes) data.selected = data.original;
      if (target == Scene.blank) data.draft();
      if (scene == Scene.home && target == Scene.details) {
        open(target);
        return;
      }
      stack.clear();
      scene = target;
      nav.currentState!.pushAndRemoveUntil(route(target), (_) => false);
      report(scene.name);
    });
    if (scene == Scene.reader || scene == Scene.playing) data.begin();
    if (scene == Scene.blank) data.draft();
    WidgetsBinding.instance.addPostFrameCallback((_) {
      if (mounted) report(scene.name);
    });
  }

  @override
  void dispose() {
    data.dispose();
    super.dispose();
  }

  void open(Scene next) {
    if (next == Scene.reader || next == Scene.playing) data.begin();
    final root = next == Scene.home;
    if (root) {
      stack.clear();
      data.choose(data.reading.lastRead ?? 0);
    } else {
      stack.add(scene);
    }
    scene = next;
    if (root) {
      nav.currentState!.pushAndRemoveUntil(route(next), (_) => false);
    } else {
      nav.currentState!.push(route(next));
    }
    report(next.name);
  }

  void back() {
    if (stack.isEmpty) {
      final parent = switch (scene) {
        Scene.blank => Scene.notes,
        Scene.answer => Scene.ask,
        _ => Scene.home,
      };
      if (parent != Scene.home) {
        scene = parent;
        nav.currentState!.pushAndRemoveUntil(route(parent), (_) => false);
        report(parent.name);
        return;
      }
      open(Scene.home);
      return;
    }
    nav.currentState!.pop();
    scene = stack.removeLast();
    report(scene.name);
  }

  Route<void> route(Scene target) {
    final d = widget.display.forScene(target);
    final reduced =
        still ||
        WidgetsBinding
            .instance
            .platformDispatcher
            .accessibilityFeatures
            .disableAnimations;
    final duration = reduced
        ? Duration.zero
        : Duration(milliseconds: target == Scene.details ? 480 : 245);
    final id = data.book;
    return PageRouteBuilder<void>(
      settings: RouteSettings(name: target.name),
      transitionDuration: duration,
      reverseTransitionDuration: duration,
      transitionsBuilder: (_, a, _, child) => FadeTransition(
        opacity: a.drive(CurveTween(curve: curve)),
        child: child,
      ),
      pageBuilder: (context, _, _) {
        final tab = switch (target) {
          Scene.home => 0,
          Scene.ask || Scene.answer => 2,
          Scene.notes || Scene.blank => 3,
          _ => -1,
        };
        void startNote() {
          data.create();
          open(Scene.blank);
        }

        void newChat() {
          data.contextBook = null;
          open(Scene.ask);
        }

        void home() {
          open(Scene.home);
        }

        void library() => browse(context, data, open);
        final page = switch (target) {
          Scene.home => Home(d, data, open),
          Scene.details => Details(d, data, open, back),
          Scene.reader || Scene.playing => Reader(
            d,
            data,
            open,
            back,
            playing: target == Scene.playing,
          ),
          Scene.ask || Scene.answer => Ask(
            d,
            data,
            open,
            back,
            answered: target == Scene.answer,
          ),
          Scene.notes || Scene.blank => Notebook(
            d,
            data,
            open,
            back,
            blank: target == Scene.blank,
          ),
        };
        final compactEditor = target == Scene.blank && !d.split;
        final normal = tab != -1 && !compactEditor;
        final tabs = Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            for (final (i, label) in [
              'Home',
              'Library',
              'Ask',
              'Notebook',
            ].indexed)
              if (d.mobile)
                Padding(
                  padding: EdgeInsets.symmetric(
                    horizontal: d.short
                        ? 1
                        : d.w < 390
                        ? 4
                        : 7,
                  ),
                  child: Press(
                    label,
                    [
                      home,
                      library,
                      () => open(Scene.ask),
                      () => open(Scene.notes),
                    ][i],
                    Container(
                      width: d.short ? 56 : 68,
                      height: 44,
                      decoration: pane(
                        fill: tab == i ? glass : Colors.transparent,
                      ),
                      child: Icon(
                        [
                          Icons.home_outlined,
                          Icons.auto_stories_outlined,
                          Icons.chat_bubble_outline_rounded,
                          Icons.edit_note_rounded,
                        ][i],
                        size: 22,
                        color: tab == i ? white : muted,
                      ),
                    ),
                  ),
                )
              else
                Press(
                  label,
                  [
                    home,
                    library,
                    () => open(Scene.ask),
                    () => open(Scene.notes),
                  ][i],
                  Container(
                    height: d.couch ? 72 : 52,
                    padding: EdgeInsets.symmetric(
                      horizontal: d.couch
                          ? 30
                          : d == Display.compact
                          ? 10
                          : 22,
                    ),
                    child: Column(
                      mainAxisAlignment: MainAxisAlignment.center,
                      children: [
                        gap(9),
                        text(
                          label,
                          d.couch
                              ? 26
                              : d == Display.compact
                              ? 15
                              : 17,
                          bold: i == tab,
                          color: i == tab ? white : muted,
                        ),
                        gap(9),
                        Container(
                          width: d.couch ? 42 : 24,
                          height: 2,
                          color: i == tab ? gold : Colors.transparent,
                        ),
                      ],
                    ),
                  ),
                ),
          ],
        );
        void profile() => sheet(
          context,
          'Reading profile',
          Column(
            children: [
              option(
                context,
                'Avery  ·  Sample library',
                Icons.person_outline,
                home,
              ),
              option(
                context,
                'Open Notebook',
                Icons.edit_note,
                () => open(Scene.notes),
              ),
            ],
          ),
        );
        final avatar = Press(
          'Reading profile',
          profile,
          Container(
            width: d.couch ? 62 : 44,
            height: d.couch ? 62 : 44,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              border: Border.all(color: gold),
              gradient: const RadialGradient(
                colors: [Color(0xff526e9c), Color(0xff0c1d37)],
              ),
            ),
            alignment: Alignment.center,
            child: text('A', d.couch ? 28 : 17),
          ),
        );
        return CallbackShortcuts(
          bindings: {
            const SingleActivator(LogicalKeyboardKey.escape): back,
            const SingleActivator(LogicalKeyboardKey.goBack): back,
          },
          child: Scaffold(
            backgroundColor: base,
            body: Stack(
              fit: StackFit.expand,
              children: [
                if (tab == 2 || tab == 3)
                  Light(
                    tab == 2 ? id : 0,
                    dim: target == Scene.answer
                        ? 0.81
                        : tab == 3
                        ? 0.54
                        : 0,
                  ),
                if (tab == 0 && d.mobile)
                  Padding(
                    padding: EdgeInsets.only(bottom: d.footer - 8),
                    child: page,
                  )
                else
                  page,
                if (tab == 0 && d.mobile)
                  Positioned(
                    left: 0,
                    right: 0,
                    bottom: d.footer - 9,
                    height: 22,
                    child: const IgnorePointer(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            colors: [Color(0x000a0a0b), base],
                          ),
                        ),
                      ),
                    ),
                  ),
                if (tab == 0)
                  Positioned(
                    top: 0,
                    left: 0,
                    right: 0,
                    height: d.header,
                    child: const IgnorePointer(
                      child: DecoratedBox(
                        decoration: BoxDecoration(
                          gradient: LinearGradient(
                            begin: Alignment.topCenter,
                            end: Alignment.bottomCenter,
                            colors: [Color(0x880a0a0b), Color(0x000a0a0b)],
                          ),
                        ),
                      ),
                    ),
                  ),
                if (normal &&
                    (!d.mobile || tab == 0) &&
                    !(target == Scene.answer && d.couch))
                  Positioned(
                    top: d.top,
                    left: d.mobile
                        ? 16
                        : d.couch
                        ? 100
                        : d == Display.compact
                        ? 12
                        : 64,
                    right: d.mobile
                        ? 16 + d.side
                        : d.couch
                        ? 100
                        : d == Display.compact
                        ? 12
                        : 64,
                    height: d.header - d.top,
                    child: Stack(
                      alignment: Alignment.center,
                      children: [
                        if (!d.mobile) tabs,
                        if (tab == 2 && !d.couch && d != Display.compact)
                          Align(
                            alignment: Alignment.centerLeft,
                            child: Row(
                              mainAxisSize: MainAxisSize.min,
                              children: [
                                if (target == Scene.answer)
                                  circle(
                                    'Back',
                                    Icons.chevron_left,
                                    back,
                                    flat: true,
                                  ),
                                circle(
                                  'Recent chats',
                                  Icons.short_text_rounded,
                                  () => history(context, data, open),
                                  flat: true,
                                ),
                              ],
                            ),
                          ),
                        Align(
                          alignment: Alignment.centerRight,
                          child: Row(
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              if (!d.couch)
                                circle(
                                  tab == 0
                                      ? 'Search library'
                                      : tab == 2
                                      ? 'New chat'
                                      : 'New note',
                                  tab == 0 ? Icons.search : Icons.edit_outlined,
                                  tab == 0
                                      ? library
                                      : tab == 2
                                      ? newChat
                                      : startNote,
                                  flat: true,
                                ),
                              if (d != Display.compact) gap(13),
                              avatar,
                            ],
                          ),
                        ),
                      ],
                    ),
                  ),
                if (normal &&
                    d.mobile &&
                    MediaQuery.viewInsetsOf(context).bottom == 0)
                  Positioned(
                    bottom: d.bottom + 4,
                    left: d.short && tab == 2 ? null : 0,
                    right: d.short && tab == 2 ? d.side : 0,
                    child: Center(child: tabs),
                  ),
              ],
            ),
          ),
        );
      },
    );
  }

  @override
  Widget build(BuildContext context) => MaterialApp(
    debugShowCheckedModeBanner: false,
    navigatorKey: nav,
    theme: ThemeData(
      brightness: Brightness.dark,
      fontFamily: 'Inter',
      sliderTheme: const SliderThemeData(
        trackHeight: 3.5,
        thumbShape: RoundSliderThumbShape(enabledThumbRadius: 6),
      ),
      colorScheme: ColorScheme.fromSeed(
        seedColor: gold,
        brightness: Brightness.dark,
        primary: gold,
      ),
      scaffoldBackgroundColor: base,
    ),
    builder: (c, child) => MediaQuery(
      data: MediaQuery.of(
        c,
      ).copyWith(disableAnimations: still || MediaQuery.disableAnimationsOf(c)),
      child: child!,
    ),
    onGenerateInitialRoutes: (_) => [route(scene)],
    onGenerateRoute: (_) => route(Scene.home),
  );
}
