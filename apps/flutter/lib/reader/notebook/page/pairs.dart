import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../data/notebook/page_writer.dart';
import '../../../domain/notebook/block.dart';
import '../../../domain/notebook/note_page.dart';
import '../../../kit.dart';
import '../../../ui/haptics.dart';
import '../../chapter_name.dart' show chapterSpoken;
import '../../components.dart';
import '../../i18n/language.dart';
import 'look.dart';

class PagePairs extends StatefulWidget {
  const PagePairs(
    this.writer, {
    required this.look,
    required this.open,
    super.key,
  });
  final PageWriter writer;
  final PageLook look;
  final void Function(String page, String line) open;

  @override
  State<PagePairs> createState() => _PagePairsState();
}

class _PagePairsState extends State<PagePairs> {
  final _leaving = <String>{};

  PageLook get look => widget.look;

  Future<void> _remove(NotePair pair) async {
    if (!_leaving.add(pair.id)) return;
    Haptics.press();
    setState(() {});
    try {
      await widget.writer.removePair(pair.id);
      if (mounted) toast(context, context.words.pagesPairRemoved);
    } on Object catch (error) {
      if (!mounted) return;
      setState(() => _leaving.remove(pair.id));
      toast(context, humanError(error));
    }
  }

  @override
  Widget build(BuildContext context) {
    final pairs = [
      for (final pair in widget.writer.page?.pairs ?? const <NotePair>[])
        if (!_leaving.contains(pair.id)) pair,
    ];
    if (pairs.isEmpty) return const SizedBox.shrink();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          header: true,
          child: Text(
            context.words.pagesPairs,
            style: look.style(LineKind.heading),
          ),
        ),
        for (final pair in pairs) ...[gap(12), _pair(context, pair)],
      ],
    );
  }

  Widget _pair(BuildContext context, NotePair pair) {
    final w = context.words;
    return DecoratedBox(
      decoration: ShapeDecoration(
        color: look.tone.ink.withValues(alpha: look.paper ? .05 : .08),
        shape: const RoundedSuperellipseBorder(
          borderRadius: BorderRadius.all(Radius.circular(UiCorner.group)),
        ),
      ),
      child: Padding(
        padding: const EdgeInsets.fromLTRB(18, 18, 18, 6),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.stretch,
          children: [
            Text(pair.why, style: look.style(null)),
            gap(16),
            _side(context, pair.here),
            gap(16),
            _side(context, pair.there),
            gap(6),
            Wrap(
              spacing: 22,
              children: [
                _act(
                  w.pagesPairThere,
                  look.accent,
                  () => widget.open(pair.there.page, pair.there.block),
                ),
                _act(
                  w.pagesPairRemove,
                  look.soft,
                  () => unawaited(_remove(pair)),
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  Widget _side(BuildContext context, PairSide side) => DecoratedBox(
    decoration: BoxDecoration(
      border: BorderDirectional(
        start: BorderSide(color: look.accent.withValues(alpha: .55), width: 2),
      ),
    ),
    child: Padding(
      padding: const EdgeInsetsDirectional.only(start: 14),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 4,
        children: [
          Text(
            side.quote,
            style: look.style(LineKind.passage).copyWith(fontSize: 18),
          ),
          Text(
            [
              side.bookTitle,
              ?chapterSpoken(context.words, side.chapter, null),
            ].join(', '),
            style: type(14, height: 1.4, color: look.soft),
          ),
        ],
      ),
    ),
  );

  Widget _act(String label, Color color, VoidCallback run) => Press(
    label,
    run,
    ConstrainedBox(
      constraints: const BoxConstraints(minHeight: 44),
      child: Align(
        widthFactor: 1,
        alignment: AlignmentDirectional.centerStart,
        child: text(label, 16, weight: FontWeight.w600, color: color),
      ),
    ),
    grow: false,
    radius: 8,
  );
}
