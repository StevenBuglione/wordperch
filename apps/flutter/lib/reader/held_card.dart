import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/menu_hold.dart';
import '../ui/menu_look.dart';
import '../ui/wp_glyph.dart';
import 'held_book.dart';
import 'held_catch_up.dart';
import 'held_parts.dart';
import 'held_title.dart';
import 'i18n/language.dart';

abstract final class HeldCardSize {
  static const corner = 31.0;
  static const head = 88.0;
  static const jacket = Rect.fromLTWH(16, 16, 37.8, 56);
  static const beside = 12.0;
  static const cover = 95.0;
  static const plainText = 1.35;
}

class HeldCard extends StatelessWidget {
  const HeldCard(
    this.facts, {
    required this.shown,
    required this.settle,
    required this.across,
    required this.open,
    required this.choose,
    required this.leave,
    this.head,
    super.key,
  });

  final Key? head;
  final HeldBook facts;
  final Animation<double> shown;
  final Offset Function(double shown) settle;
  final double across;
  final VoidCallback open;
  final ValueChanged<HeldMove> choose;
  final ValueChanged<VoidCallback> leave;

  @override
  Widget build(BuildContext context) {
    final large =
        MediaQuery.textScalerOf(context).scale(1) > HeldCardSize.plainText;
    final ways = [
      for (final move in const [HeldMove.focus, HeldMove.listen, HeldMove.page])
        if (facts.moves.contains(move)) move,
    ];
    final rows = [
      if (large) ...ways,
      for (final move
          in facts.lines == null
              ? const [
                  HeldMove.tv,
                  HeldMove.bookmark,
                  HeldMove.contents,
                  HeldMove.about,
                ]
              : const [HeldMove.about, HeldMove.contents])
        if (facts.moves.contains(move)) move,
    ];
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        HeldArriving(
          shown,
          const Interval(.12, .55),
          from: (at) => settle(at) - Offset(across * (1 - at), 0),
          picture: facts.lines != null,
          child: facts.lines == null
              ? _Head(facts, open, key: head)
              : HeldTitle(facts, open, key: head),
        ),
        HeldArriving(
          shown,
          const Interval(.2, .7),
          from: settle,
          child: MenuHold(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.stretch,
              children: [
                const HeldRule(),
                if (!large && ways.isNotEmpty) ...[
                  Padding(
                    padding: const EdgeInsets.fromLTRB(8, 6, 8, 6),
                    child: Row(
                      spacing: 4,
                      children: [
                        for (final move in ways)
                          Expanded(
                            child: _Way(
                              move,
                              chosen: move.way == facts.way,
                              run: () => choose(move),
                            ),
                          ),
                      ],
                    ),
                  ),
                  const HeldRule(),
                ],
                Padding(
                  padding: const EdgeInsets.fromLTRB(8, 6, 8, 8),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      if (facts.catchUp case final catchUp?)
                        CatchUpChoice(catchUp.about, () => leave(catchUp.open)),
                      for (final move in rows)
                        HeldLine(
                          _named(context.words, move),
                          _mark(move),
                          () => choose(move),
                          chosen: move.way == facts.way,
                        ),
                    ],
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }
}

String _named(ReaderStrings w, HeldMove move) => switch (move) {
  HeldMove.focus => w.settingsFocus,
  HeldMove.listen => w.settingsListen,
  HeldMove.page => w.settingsPage,
  HeldMove.bookmark => w.readerHoldBookmark,
  HeldMove.contents => w.readerContents,
  HeldMove.about => w.readerAboutBook,
  HeldMove.tv => w.withTvTitle,
};

IconData _mark(HeldMove move) => switch (move) {
  HeldMove.focus => Icons.center_focus_strong_outlined,
  HeldMove.listen => Icons.headphones,
  HeldMove.page => Icons.menu_book_outlined,
  HeldMove.bookmark => Icons.bookmark_border,
  HeldMove.contents => Icons.list,
  HeldMove.about => Icons.info_outline,
  HeldMove.tv => Icons.tv,
};

class _Head extends StatelessWidget {
  const _Head(this.facts, this.open, {super.key});
  final HeldBook facts;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return ListenableBuilder(
      listenable: facts.changes ?? kAlwaysDismissedAnimation,
      builder: (context, _) => HeldHead(
        facts.title,
        facts.detail?.call(w) ?? const [],
        spoken: '${w.readerHoldOpen(facts.title)}, ${facts.told(w).join(', ')}',
        start: facts.seat.card.right + HeldCardSize.beside,
        open: open,
      ),
    );
  }
}

class _Way extends StatelessWidget {
  const _Way(this.move, {required this.chosen, required this.run});
  final HeldMove move;
  final bool chosen;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final ink = chosen
        ? GlassSurface.selection(context)
        : Tones.of(context).ink;
    return Semantics(
      selected: chosen,
      child: MenuChoice(
        _named(context.words, move),
        run,
        child: Container(
          height: 64,
          decoration: heldChoice(context, chosen: chosen),
          child: Column(
            mainAxisAlignment: MainAxisAlignment.center,
            spacing: 5,
            children: [
              WpGlyph(_mark(move), size: MenuLook.tile, color: ink),
              text(
                _named(context.words, move),
                MenuLook.small,
                height: 1.2,
                lines: 1,
                weight: chosen ? FontWeight.w600 : FontWeight.w500,
                color: ink,
                phone: PhoneText.note,
              ),
            ],
          ),
        ),
      ),
    );
  }
}
