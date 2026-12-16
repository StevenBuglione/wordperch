import 'features/accounts/profile.dart';
import 'features/reader/narration.dart';

import 'package:flutter/material.dart';
import 'package:provider/provider.dart';
import 'app/destination.dart';
import 'app/navigation.dart';
import 'app/route_host.dart';
import 'books.dart';
import 'bridge.dart' if (dart.library.js_interop) 'bridge_web.dart';
import 'kit.dart';
import 'presets.dart';

void main() {
  final q = Uri.base.queryParameters;
  runApp(
    Playground(
      Display.values.where((d) => d.name == q['display']).firstOrNull,
      Scene.values.where((s) => s.name == q['scene']).firstOrNull ?? Scene.home,
      still: q['still'] == '1',
      tv: q['tv'] == '1',
      target: reviewLinks[q['route'] ?? q['scene']],
      item: int.tryParse(q['id'] ?? '') ?? 0,
    ),
  );
}

class Playground extends StatefulWidget {
  const Playground(
    this.display,
    this.start, {
    super.key,
    this.still = false,
    this.tv = false,
    this.target,
    this.item = 0,
  });
  final Display? display;
  final Scene start;
  final bool still, tv;
  final Destination? target;
  final int item;
  @override
  State<Playground> createState() => _PlaygroundState();
}

class _PlaygroundState extends State<Playground> {
  final home = Household();
  late Profile initial = home.active;
  bool switched = false;
  @override
  void dispose() {
    home.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) => ChangeNotifierProvider.value(
    value: home,
    child: Consumer<Household>(
      builder: (c, h, _) {
        if (h.active != initial) switched = true;
        return _ActiveReader(
          widget,
          h.active,
          switched,
          key: ObjectKey(h.active),
        );
      },
    ),
  );
}

class _ActiveReader extends StatefulWidget {
  const _ActiveReader(this.config, this.profile, this.switched, {super.key});
  final Playground config;
  final Profile profile;
  final bool switched;
  @override
  State<_ActiveReader> createState() => _ActiveReaderState();
}

class _ActiveReaderState extends State<_ActiveReader> {
  late final data = widget.profile.library;
  final audio = Narration();
  late final nav = AppNavigation(
    data,
    onLeave: audio.pause,
    report: (name) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        if (mounted) report(name);
      });
    },
  );
  late bool still = widget.config.still;
  @override
  void initState() {
    super.initState();
    if (widget.switched) {
      nav.select(Branch.home);
    } else {
      nav.reset(
        widget.config.start,
        target: widget.config.target,
        id: widget.config.item.clamp(0, books.length - 1),
      );
    }
    connect((name, reduce) {
      if (!mounted) return;
      final target = Scene.values.where((e) => e.name == name).firstOrNull;
      if (target == null) {
        final stop = reviewLinks[name];
        if (stop == null) return;
        setState(() => still = reduce);
        nav.reset(Scene.home, target: stop);
        return;
      }
      setState(() => still = reduce);
      if (nav.current.scene == Scene.home &&
          target == Scene.details &&
          data.reading.lastRead == 0) {
        data.choose(0);
        nav.open(target);
      } else {
        nav.reset(target);
      }
    });
  }

  @override
  void dispose() {
    audio.dispose();
    nav.dispose();

    super.dispose();
  }

  @override
  Widget build(BuildContext context) => MultiProvider(
    providers: [
      Provider.value(value: data),
      ChangeNotifierProvider.value(value: audio),
      ChangeNotifierProvider.value(value: widget.profile.shelves),
      ChangeNotifierProvider.value(value: widget.profile.reader),
      ChangeNotifierProvider.value(value: widget.profile.chats),
      ChangeNotifierProvider.value(value: widget.profile),
      ChangeNotifierProvider.value(value: data.reading),
      ChangeNotifierProvider.value(value: data.quiz),
      ChangeNotifierProvider.value(value: nav),
    ],
    child: MaterialApp(
      debugShowCheckedModeBanner: false,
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
        data: MediaQuery.of(c).copyWith(
          disableAnimations:
              still ||
              c.select<Profile, bool>((p) => p.on("Reduce motion")) ||
              MediaQuery.disableAnimationsOf(c),
        ),
        child: child!,
      ),
      home: RouteHost(widget.config.display, tv: widget.config.tv),
    ),
  );
}
