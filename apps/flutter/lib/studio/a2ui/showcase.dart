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
import 'directory.dart';
import 'registry.dart';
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
  String scene = Uri.base.queryParameters['scene'] ?? 'all';
  int run = 0;
  late MockAgent agent = start();

  MockAgent start() {
    if (!studioScenes.containsKey(scene)) scene = 'all';
    final next = MockAgent();
    next.onOpen = open;
    final play = scene == 'chat' ? null : studioScenes[scene]?.play;
    if (play != null) unawaited(Future<void>.microtask(() => play(next)));
    return next;
  }

  void open(String name) => setState(() {
    final old = agent;
    unawaited(Future<void>.delayed(const Duration(seconds: 1), old.dispose));
    scene = studioScenes.containsKey(name) ? name : 'all';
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
          switch (scene) {
            'all' => Directory(open),
            'chat' => ChatPage(agent),
            _ => TintScope(
              BookTint.named(studioScenes[scene]?.tint),
              child: SurfaceView(agent, Scenes.page),
            ),
          },
          if (scene != 'all') _Back(() => open('all'), scene == 'recap'),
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
    padding: const EdgeInsets.fromLTRB(22, 40, 10, 40),
    children: [
      Padding(
        padding: const EdgeInsets.only(left: 12),
        child: text(
          'A2UI in WordPerch',
          22,
          weight: FontWeight.w700,
          tracking: -.5,
        ),
      ),
      for (final group in sceneGroups) ...[
        Padding(
          padding: const EdgeInsets.fromLTRB(12, 24, 0, 6),
          child: text(
            group.name,
            14,
            weight: FontWeight.w600,
            color: cardQuiet,
          ),
        ),
        for (final item in group.scenes)
          InkWell(
            onTap: () => open(item.id),
            borderRadius: BorderRadius.circular(12),
            child: Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
              decoration: BoxDecoration(
                color: item.id == scene ? const Color(0x24ffffff) : null,
                borderRadius: BorderRadius.circular(12),
              ),
              child: text(item.title, 15.5, weight: FontWeight.w500),
            ),
          ),
      ],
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
