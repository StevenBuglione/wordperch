import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../../domain/notebook_visuals/book_map.dart';
import '../../../domain/notebook_visuals/note_source.dart';
import '../../press.dart';
import 'copy.dart';
import 'look.dart';
import 'source_line.dart';

class ThingCard extends StatelessWidget {
  const ThingCard({
    required this.map,
    required this.thing,
    required this.chapter,
    required this.unlabelled,
    required this.look,
    required this.copy,
    required this.open,
    super.key,
  });
  final BookMap map;
  final MapThing thing;
  final int chapter;
  final Set<MapTie> unlabelled;
  final NotebookLook look;
  final NotebookCopy copy;
  final ValueChanged<List<NoteSource>>? open;

  static const _most = 4;

  TextStyle get _words => look.spoken(21);

  double _room(BuildContext context, double width) {
    final scaler = MediaQuery.textScalerOf(context);
    final painter = TextPainter(
      textDirection: Directionality.of(context),
      textScaler: scaler,
      maxLines: _most,
      ellipsis: '…',
    );
    var tallest = 0.0;
    for (final thing in map.things) {
      for (final moment in thing.moments) {
        if (moment.words.length * 6 < width && tallest > 0) continue;
        painter
          ..text = TextSpan(text: moment.words, style: _words)
          ..layout(maxWidth: width);
        tallest = math.max(tallest, painter.height);
      }
    }
    painter
      ..text = TextSpan(text: ' ', style: look.small)
      ..layout();
    tallest += painter.height + 7;
    painter.dispose();
    return tallest;
  }

  String? _from(ThingMoment? moment) => switch (moment?.sources) {
    [final one] => copy.source(one),
    [_, _, ...] => copy.sources(moment!.sources.length),
    _ => null,
  };

  @override
  Widget build(BuildContext context) {
    final moment = thing.at(chapter);
    final from = _from(moment);
    final still = MediaQuery.disableAnimationsOf(context);
    final more = [
      for (final tie in map.ties)
        if (unlabelled.contains(tie) && tie.touches(thing.id))
          if (map.tieAt(tie, chapter) case final held?)
            copy.relation(held.words, map.thing(tie.other(thing.id))!.name),
    ];
    final words = moment?.words ?? copy.notYet;
    final change = Duration(milliseconds: still ? 0 : 260);
    final body = Container(
      width: double.infinity,
      padding: const EdgeInsets.fromLTRB(18, 15, 18, 15),
      decoration: look.card(),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(
            thing.name,
            style: look.strong,
            maxLines: 3,
            overflow: TextOverflow.ellipsis,
          ),
          const SizedBox(height: 3),
          LayoutBuilder(
            builder: (context, box) => ConstrainedBox(
              constraints: BoxConstraints(
                minHeight: _Reserve.of(this, context, box.maxWidth),
              ),
              child: AnimatedSwitcher(
                duration: change,
                switchInCurve: const Interval(.25, 1, curve: Curves.easeOut),
                switchOutCurve: const Interval(.6, 1, curve: Curves.easeIn),
                layoutBuilder: (now, before) => Stack(
                  children: [
                    for (final old in before)
                      Positioned(left: 0, right: 0, top: 0, child: old),
                    ?now,
                  ],
                ),
                child: Column(
                  key: ValueKey((thing.id, words)),
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    Text(
                      words,
                      style: moment == null
                          ? _words.copyWith(color: look.quiet)
                          : _words,
                      maxLines: _most,
                      overflow: TextOverflow.ellipsis,
                    ),
                    if (from != null)
                      Padding(
                        padding: const EdgeInsets.only(top: 7),
                        child: open == null
                            ? Text(from, style: look.small)
                            : NoteSourceLine(from, look: look),
                      ),
                  ],
                ),
              ),
            ),
          ),
          AnimatedSize(
            duration: change,
            curve: NotebookLook.settle,
            alignment: Alignment.topCenter,
            child: more.isEmpty
                ? const SizedBox(width: double.infinity)
                : Padding(
                    padding: const EdgeInsets.only(top: 9),
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        for (final line in more)
                          Padding(
                            padding: const EdgeInsets.only(top: 4),
                            child: Text(line, style: look.detail),
                          ),
                      ],
                    ),
                  ),
          ),
        ],
      ),
    );
    final sources = moment?.sources ?? const <NoteSource>[];
    final told = [
      thing.name,
      words,
      ...more,
    ].map((part) => part.replaceFirst(RegExp(r'[.\s]+$'), '')).join('. ');
    if (open == null || sources.isEmpty) {
      return Semantics(
        container: true,
        liveRegion: true,
        label: '$told. ${from ?? ''}',
        excludeSemantics: true,
        child: body,
      );
    }
    return Press(
      '$told. ${copy.openSource(from!)}',
      () => open!(sources),
      body,
      radius: 22,
      grow: false,
    );
  }
}

class _Reserve {
  static final _kept = Expando<Map<(double, TextScaler, String?), double>>();

  static double of(ThingCard card, BuildContext context, double width) {
    final key = (
      width,
      MediaQuery.textScalerOf(context),
      card._words.fontFamily,
    );
    final known = _kept[card.map] ??= {};
    return known[key] ??= card._room(context, width);
  }
}
