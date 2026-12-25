import 'dart:math' as math;

import 'package:flutter/foundation.dart';
import 'package:material_ui/material_ui.dart';

import '../../../data/browse.dart';
import '../../../data/catalog.dart';
import '../../../kit.dart';
import '../../../ui/couch/standing.dart';
import '../../i18n/language.dart';
import '../authors_list.dart' show WriterRow;
import '../library_sections.dart' show seriesStanding;
import '../reading_length.dart';
import 'flat.dart';
import 'look.dart';

typedef ToldItem = ({Object id, String title, List<String> facts});

ToldItem toldBook(BuildContext context, CatalogBook book) => (
  id: book.id,
  title: book.title,
  facts: [
    ?book.author,
    if (book.firstPublished ?? book.year case final year? when year > 0)
      '$year',
    ?_length(context, book),
  ],
);

String? _length(BuildContext context, CatalogBook book) {
  final words = context.words;
  return switch (readingMinutes(context, book)) {
    null || <= 0 => null,
    final minutes when minutes < 90 => words.libraryBookAboutMinutes(
      minutes,
      minutes,
    ),
    final minutes => words.libraryBookAboutHours(
      (minutes + 30) ~/ 60,
      (minutes + 30) ~/ 60,
    ),
  };
}

ToldItem toldGroup(BuildContext context, CollectionRef one) => (
  id: (one.type, one.id),
  title: one.name,
  facts: one.type == GroupType.series
      ? [?one.author, seriesStanding(context, one)]
      : [WriterRow.standing(context, one)],
);

class Told extends ValueNotifier<ToldItem?> {
  Told() : super(null);
}

class Tells extends StatefulWidget {
  const Tells(this.told, this.item, this.child, {super.key});
  final Told told;
  final ToldItem item;
  final Widget child;

  @override
  State<Tells> createState() => _TellsState();
}

class _TellsState extends State<Tells> {
  bool _up = false;

  @override
  void didChangeDependencies() {
    super.didChangeDependencies();
    final up = Standing.of(context);
    if (up == _up) return;
    _up = up;
    _later(widget.told, up ? widget.item : null, widget.item.id);
  }

  @override
  void dispose() {
    if (_up) _later(widget.told, null, widget.item.id);
    super.dispose();
  }

  static void _later(Told told, ToldItem? next, Object from) =>
      WidgetsBinding.instance
        ..addPostFrameCallback((_) {
          if (next != null) {
            told.value = next;
          } else if (told.value?.id == from) {
            told.value = null;
          }
        })
        ..ensureVisualUpdate();

  @override
  Widget build(BuildContext context) => widget.child;
}

class ToldLine extends StatelessWidget {
  const ToldLine(
    this.told,
    this.scroll, {
    required this.top,
    required this.rest,
    super.key,
  });
  final Told told;
  final ScrollController scroll;
  final double top;
  final String? rest;

  static const _pinned = 58.0, _fade = 26.0, _title = 34.0;
  static const fact = 27.0;

  static double tall(BuildContext context) =>
      CouchSize.lines(context, _title, 1);

  static double room(BuildContext context) => _pinned + tall(context) + 42;

  @override
  Widget build(BuildContext context) => ListenableBuilder(
    listenable: scroll,
    builder: (context, line) {
      final gone = scroll.hasClients ? scroll.offset : 0.0;
      final y = math.max(_pinned, top - gone);
      final cover = ((gone - (top - _pinned) + 40) / 40).clamp(0.0, 1.0);
      final canvas = CouchFlat.color;
      return Stack(
        children: [
          Positioned(
            left: 0,
            right: 0,
            top: 0,
            height: y + tall(context) + _fade,
            child: IgnorePointer(
              child: DecoratedBox(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    begin: Alignment.topCenter,
                    end: Alignment.bottomCenter,
                    stops: [0, 1 - _fade / (y + tall(context) + _fade), 1],
                    colors: [
                      canvas.withValues(alpha: cover),
                      canvas.withValues(alpha: cover),
                      canvas.withValues(alpha: 0),
                    ],
                  ),
                ),
              ),
            ),
          ),
          Positioned(
            left: CouchSize.edge,
            right: CouchSize.edge,
            top: y,
            child: line!,
          ),
        ],
      );
    },
    child: ExcludeSemantics(
      child: ValueListenableBuilder(
        valueListenable: told,
        builder: (context, item, _) => _words(
          context,
          item ?? (id: '', title: rest ?? '', facts: const []),
        ),
      ),
    ),
  );

  Widget _words(BuildContext context, ToldItem item) => Row(
    crossAxisAlignment: CrossAxisAlignment.baseline,
    textBaseline: TextBaseline.alphabetic,
    children: [
      Flexible(
        flex: 3,
        child: text(
          item.title,
          _title,
          weight: FontWeight.w700,
          tracking: -.7,
          lines: 1,
        ),
      ),
      if (item.facts.isNotEmpty)
        Flexible(
          flex: 2,
          child: Padding(
            padding: const EdgeInsetsDirectional.only(start: 26),
            child: text(
              item.facts.join('  ·  '),
              fact,
              weight: FontWeight.w500,
              tracking: -.2,
              lines: 1,
              color: Tones.of(context).ink.withValues(alpha: .86),
            ),
          ),
        ),
    ],
  );
}
