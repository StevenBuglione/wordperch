import 'dart:async';

import 'package:a2ui_flutter/a2ui_flutter.dart';
import 'package:flutter/gestures.dart';
import 'package:material_ui/material_ui.dart';

import '../../ui/cards/shell.dart';
import '../../ui/glass_surface.dart';
import '../../ui/motion.dart';
import '../../ui/press.dart';
import '../../ui/tones.dart';
import '../../ui/typography.dart';
import '../../ui/wp_glyph.dart';
import 'agent.dart';
import 'chat_page.dart';
import 'scenes.dart';

class StoryShowcase extends StatelessWidget {
  const StoryShowcase({super.key});
  @override
  Widget build(BuildContext context) => MaterialApp(
    debugShowCheckedModeBanner: false,
    title: 'WordPerch · A2UI',
    theme: ThemeData(
      brightness: Brightness.dark,
      scaffoldBackgroundColor: Colors.black,
      splashFactory: NoSplash.splashFactory,
      highlightColor: Colors.transparent,
    ),
    scrollBehavior: const _Drag(),
    home: const ToneScope(Tones.phoneDark, child: _Stage()),
  );
}

class _Drag extends MaterialScrollBehavior {
  const _Drag();
  @override
  Set<PointerDeviceKind> get dragDevices => PointerDeviceKind.values.toSet();
  @override
  Widget buildScrollbar(BuildContext c, Widget child, ScrollableDetails d) =>
      child;
  @override
  ScrollPhysics getScrollPhysics(BuildContext context) =>
      const BouncingScrollPhysics(parent: AlwaysScrollableScrollPhysics());
}

class _Stage extends StatefulWidget {
  const _Stage();
  @override
  State<_Stage> createState() => _StageState();
}

class _StageState extends State<_Stage> {
  String scene = Uri.base.queryParameters['scene'] ?? 'home';
  int run = 0;
  late MockAgent agent = start();

  MockAgent start() {
    if (!Scenes.titles.containsKey(scene)) scene = 'home';
    final next = MockAgent();
    next.onOpen = open;
    if (scene != 'chat') {
      unawaited(Future<void>.microtask(() => Scenes.play(next, scene)));
    }
    return next;
  }

  void open(String name) => setState(() {
    final old = agent;
    unawaited(Future<void>.delayed(const Duration(seconds: 1), old.dispose));
    scene = Scenes.titles.containsKey(name) ? name : 'home';
    agent = start();
    run++;
  });

  Widget page() => AnimatedSwitcher(
    duration: motion(context, 460),
    switchInCurve: const Cubic(.16, 1, .3, 1),
    switchOutCurve: Curves.easeIn,
    transitionBuilder: (child, shown) => FadeTransition(
      opacity: shown,
      child: ScaleTransition(
        scale: Tween(begin: .94, end: 1.0).animate(shown),
        child: child,
      ),
    ),
    child: ColoredBox(
      key: ValueKey(run),
      color: Colors.black,
      child: Stack(
        fit: StackFit.expand,
        children: [
          scene == 'chat' ? ChatPage(agent) : SurfaceView(agent, Scenes.page),
          if (scene != 'home') _Back(() => open('home'), scene == 'recap'),
        ],
      ),
    ),
  );

  @override
  Widget build(BuildContext context) => Scaffold(
    body: LayoutBuilder(
      builder: (context, box) {
        if (box.maxWidth < 620) {
          return TintScope(BookTint.crimson, child: page());
        }
        return ColoredBox(
          color: const Color(0xff08080a),
          child: Row(
            children: [
              if (box.maxWidth > 940) SizedBox(width: 270, child: menu()),
              Expanded(
                child: Center(child: PhoneFrame(child: page())),
              ),
              if (box.maxWidth > 1180)
                SizedBox(width: 320, child: WireLog(agent, key: ValueKey(run))),
            ],
          ),
        );
      },
    ),
  );

  Widget menu() => ListView(
    padding: const EdgeInsets.fromLTRB(26, 40, 10, 20),
    children: [
      text('A2UI in WordPerch', 22, weight: FontWeight.w700, tracking: -.5),
      const SizedBox(height: 18),
      for (final MapEntry(key: id, value: (name, about))
          in Scenes.titles.entries)
        InkWell(
          onTap: () => open(id),
          borderRadius: BorderRadius.circular(14),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 9),
            decoration: BoxDecoration(
              color: id == scene ? const Color(0x1fffffff) : null,
              borderRadius: BorderRadius.circular(14),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                text(name, 16, weight: FontWeight.w600),
                text(about, 13, color: cardQuiet),
              ],
            ),
          ),
        ),
    ],
  );
}

class SurfaceView extends StatelessWidget {
  const SurfaceView(this.agent, this.id, {super.key});
  final MockAgent agent;
  final String id;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: agent,
    builder: (context, _) {
      final surface = agent.surfaces[id];
      return surface == null
          ? const SizedBox.shrink()
          : A2uiSurface(key: ObjectKey(surface), surface: surface);
    },
  );
}

class _Back extends StatelessWidget {
  const _Back(this.run, this.story);
  final VoidCallback run;
  final bool story;
  @override
  Widget build(BuildContext context) => Positioned(
    left: story ? null : 14,
    right: story ? 14 : null,
    top: MediaQuery.paddingOf(context).top + (story ? 20 : 4),
    child: Press(
      story ? 'Close' : 'Back',
      run,
      GlassSurface(
        overArtwork: true,
        child: SizedBox.square(
          dimension: 44,
          child: WpGlyph(
            story ? Icons.close : Icons.arrow_back_ios_new,
            size: 20,
            color: Colors.white,
          ),
        ),
      ),
    ),
  );
}

class PhoneFrame extends StatelessWidget {
  const PhoneFrame({required this.child, super.key});
  final Widget child;
  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.all(18),
    child: FittedBox(
      child: Container(
        width: 393 + 22,
        height: 852 + 22,
        padding: const EdgeInsets.all(11),
        decoration: BoxDecoration(
          color: Colors.black,
          borderRadius: BorderRadius.circular(66),
          border: Border.all(color: const Color(0xff3b3b40), width: 2.5),
          boxShadow: const [
            BoxShadow(color: Color(0xcc000000), blurRadius: 60),
          ],
        ),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(54),
          child: MediaQuery(
            data: const MediaQueryData(
              size: Size(393, 852),
              padding: EdgeInsets.only(top: 54, bottom: 26),
            ),
            child: Stack(
              children: [
                Positioned.fill(
                  child: Material(
                    color: Colors.black,
                    child: TintScope(BookTint.crimson, child: child),
                  ),
                ),
                Positioned(
                  top: 11,
                  left: 0,
                  right: 0,
                  child: Center(
                    child: Container(
                      width: 122,
                      height: 35,
                      decoration: BoxDecoration(
                        color: Colors.black,
                        borderRadius: BorderRadius.circular(20),
                      ),
                    ),
                  ),
                ),
                Positioned(
                  bottom: 8,
                  left: 0,
                  right: 0,
                  child: IgnorePointer(
                    child: Center(
                      child: Container(
                        width: 138,
                        height: 5,
                        decoration: BoxDecoration(
                          color: Colors.white.withValues(alpha: .8),
                          borderRadius: BorderRadius.circular(4),
                        ),
                      ),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ),
      ),
    ),
  );
}

class WireLog extends StatelessWidget {
  const WireLog(this.agent, {super.key});
  final MockAgent agent;
  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: agent,
    builder: (context, _) => ListView(
      reverse: true,
      padding: const EdgeInsets.fromLTRB(10, 40, 24, 40),
      children: [
        for (final note in agent.wire.reversed)
          Padding(
            padding: const EdgeInsets.only(bottom: 9),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  note.outgoing ? '→ ${note.kind}' : note.kind,
                  style: type(
                    13,
                    weight: FontWeight.w600,
                    color: note.outgoing
                        ? const Color(0xffff9a7a)
                        : const Color(0xff8fc6ff),
                  ),
                ),
                Text(
                  note.detail,
                  maxLines: 2,
                  overflow: TextOverflow.ellipsis,
                  style: type(12.5, color: cardQuiet),
                ),
              ],
            ),
          ),
      ],
    ),
  );
}
