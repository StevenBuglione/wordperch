import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../../ui/couch/bands.dart';
import '../../../ui/couch/press.dart';
import '../../i18n/language.dart';
import '../parts.dart';
import 'long_text.dart';
import 'look.dart';

class GroupHead extends StatelessWidget {
  const GroupHead(
    this.title, {
    this.picture,
    this.facts = '',
    this.about,
    this.aboutTitle,
    this.notes = const [],
    super.key,
  });
  final Widget? picture;
  final String title, facts;
  final String? about, aboutTitle;
  final List<String> notes;

  static const face = 256.0;
  static const _above = 118.0, _start = 386.0, _between = 48.0;
  static const _wide = 900.0, _down = 32.0, _below = 58.0;

  @override
  Widget build(BuildContext context) {
    final told = about?.replaceAll(RegExp(r'\s*\n\s*'), ' ').trim() ?? '';
    return CouchBand(
      child: Padding(
        padding: EdgeInsetsDirectional.fromSTEB(
          picture == null ? CouchSize.edge : _start,
          _above,
          CouchSize.edge,
          _below,
        ),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            if (picture case final shown?) ...[
              SizedBox.square(dimension: face, child: shown),
              gap(_between),
            ],
            Flexible(
              child: ConstrainedBox(
                constraints: const BoxConstraints(
                  maxWidth: _wide,
                  minWidth: _wide,
                  minHeight: face,
                ),
                child: Padding(
                  padding: const EdgeInsets.only(top: _down),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Semantics(
                        header: true,
                        child: text(
                          title,
                          60,
                          weight: FontWeight.w600,
                          tracking: -1,
                          height: 1.2,
                          lines: 2,
                        ),
                      ),
                      gap(4),
                      text(
                        facts,
                        25,
                        weight: FontWeight.w600,
                        color: quiet(context),
                        height: 1.25,
                        lines: 2,
                      ),
                      if (told.isNotEmpty) ...[
                        gap(12),
                        _Told(told, about!, aboutTitle ?? title, notes),
                      ] else if (notes.isNotEmpty) ...[
                        gap(12),
                        text(
                          notes.join('\n'),
                          CouchSize.note,
                          color: quiet(context),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ),
          ],
        ),
      ),
    );
  }
}

class _Told extends StatelessWidget {
  const _Told(this.line, this.whole, this.title, this.notes);
  final String line, whole, title;
  final List<String> notes;

  static const _lines = 3;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final more = context.words.couchMore;
      final scaler = MediaQuery.textScalerOf(context);
      final style = type(
        25,
        weight: FontWeight.w500,
        height: 1.36,
        color: Tones.of(context).ink,
      );
      InlineSpan said(int length, {Color? ink}) => TextSpan(
        style: style.copyWith(color: ink),
        children: length == line.length && notes.isEmpty
            ? [TextSpan(text: line)]
            : [
                TextSpan(
                  text: length == line.length
                      ? '$line '
                      : '${line.substring(0, length).trimRight()}\u2026 ',
                ),
                TextSpan(
                  text: more,
                  style: const TextStyle(fontWeight: FontWeight.w700),
                ),
              ],
      );
      final length = _fits(context, said, scaler, box.maxWidth);
      if (length == line.length && notes.isEmpty) {
        return Text.rich(said(length));
      }
      return CouchPress(
        '$line, ${context.words.tvReadMore}',
        () => unawaited(showLongText(context, title, whole, notes: notes)),
        Builder(
          builder: (context) => Text.rich(
            said(length, ink: Tones.of(context).ink),
            maxLines: _lines,
          ),
        ),
        radius: 22,
        grow: false,
        beyond: const EdgeInsets.symmetric(horizontal: 24, vertical: 16),
      );
    },
  );

  int _fits(
    BuildContext context,
    InlineSpan Function(int length) said,
    TextScaler scaler,
    double width,
  ) {
    final painter = TextPainter(
      textDirection: Directionality.of(context),
      textScaler: scaler,
      maxLines: _lines,
    );
    bool whole(int length) {
      painter
        ..text = said(length)
        ..layout(maxWidth: width);
      return !painter.didExceedMaxLines;
    }

    final stops = [
      for (final gap in RegExp(r'\s').allMatches(line)) gap.start,
      line.length,
    ];
    var least = 0, most = stops.length - 1;
    while (least < most) {
      final middle = (least + most + 1) ~/ 2;
      whole(stops[middle]) ? least = middle : most = middle - 1;
    }
    painter.dispose();
    return stops[least];
  }
}
