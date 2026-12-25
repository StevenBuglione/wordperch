import 'dart:async';

import 'package:flutter/services.dart';
import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/adaptive.dart';
import '../../ui/test_me/book_look.dart';
import 'book_show.dart';
import 'hand_show.dart';
import 'line_show.dart';
import 'questions.dart';

class TestMeRoute {
  const TestMeRoute(this.words);
  factory TestMeRoute.of(String name) =>
      TestMeRoute(name.split('/').where((part) => part.isNotEmpty).toSet());
  final Set<String> words;

  bool get paper => words.contains('light');
  bool get still => words.contains('still');
  TestRound get round => words.contains('science') ? scienceRound : novelRound;
  String get direction =>
      words.firstWhere((w) => 'abc'.contains(w), orElse: () => 'a');
  int get first => switch (words) {
    _ when words.contains('place') => 1,
    _ when words.contains('order') => 2,
    _ when words.contains('words') => 3,
    _ when words.contains('end') => 4,
    _ => 0,
  };
}

class TestMeApp extends StatelessWidget {
  const TestMeApp(this.route, {super.key});
  final TestMeRoute route;

  @override
  Widget build(BuildContext context) => WidgetsApp(
    color: const Color(0xff000000),
    debugShowCheckedModeBanner: false,
    builder: (context, _) => ToneScope(
      route.paper ? Tones.paper : Tones.phoneDark,
      child: DisplayScope(
        false,
        child: MediaQuery(
          data: MediaQuery.of(context).copyWith(
            disableAnimations:
                route.still || MediaQuery.disableAnimationsOf(context),
          ),
          child: AnnotatedRegion(
            value: route.paper
                ? SystemUiOverlayStyle.dark
                : SystemUiOverlayStyle.light,
            child: DefaultTextStyle(style: type(17), child: _Loaded(route)),
          ),
        ),
      ),
    ),
  );
}

class _Loaded extends StatefulWidget {
  const _Loaded(this.route);
  final TestMeRoute route;
  @override
  State<_Loaded> createState() => _LoadedState();
}

class _LoadedState extends State<_Loaded> {
  BookLook? look;

  @override
  void initState() {
    super.initState();
    unawaited(_load());
  }

  Future<void> _load() async {
    final round = widget.route.round;
    final made = await BookLook.of(
      title: round.title,
      author: round.author,
      sizes: round.sizes,
      place: round.place,
      asset: round.asset,
    );
    if (mounted) setState(() => look = made);
  }

  @override
  Widget build(BuildContext context) => switch (look) {
    null => ColoredBox(color: Tones.of(context).canvas),
    final look => switch (widget.route.direction) {
      'b' => LineShow(look, widget.route.round, first: widget.route.first),
      'c' => HandShow(look, widget.route.round, first: widget.route.first),
      _ => BookShow(look, widget.route.round, first: widget.route.first),
    },
  };
}

void showTestMe(String scene) {
  unawaited(SystemChrome.setEnabledSystemUIMode(SystemUiMode.edgeToEdge));
  runApp(TestMeApp(TestMeRoute.of(scene)));
}
