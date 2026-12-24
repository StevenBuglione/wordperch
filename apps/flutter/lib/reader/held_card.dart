import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import '../ui/hold_slide.dart';
import '../ui/wp_glyph.dart';
import 'held_book.dart';
import 'i18n/language.dart';

abstract final class HeldCardSize {
  static const corner = 31.0;
  static const row = 23.0;
  static const head = 88.0;
  static const jacket = Rect.fromLTWH(16, 16, 37.8, 56);
  static const words = 16 + 37.8 + 12;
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
      for (final move in const [
        HeldMove.bookmark,
        HeldMove.contents,
        HeldMove.about,
      ])
        if (facts.moves.contains(move)) move,
    ];
    return Column(
      mainAxisSize: MainAxisSize.min,
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        _Arriving(
          shown,
          const Interval(.12, .55),
          from: (at) => settle(at) - Offset(across * (1 - at), 0),
          child: _Head(facts, open, key: head),
        ),
        _Arriving(
          shown,
          const Interval(.2, .7),
          from: settle,
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              const _Rule(),
              if (!large) ...[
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
                const _Rule(),
              ],
              Padding(
                padding: const EdgeInsets.fromLTRB(8, 6, 8, 8),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: [
                    for (final move in rows)
                      _Row(
                        move,
                        chosen: move.way == facts.way,
                        run: () => choose(move),
                      ),
                  ],
                ),
              ),
            ],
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
};

IconData _mark(HeldMove move) => switch (move) {
  HeldMove.focus => Icons.center_focus_strong_outlined,
  HeldMove.listen => Icons.headphones,
  HeldMove.page => Icons.menu_book,
  HeldMove.bookmark => Icons.bookmark_border,
  HeldMove.contents => Icons.list,
  HeldMove.about => Icons.info_outline,
};

class _Arriving extends StatelessWidget {
  const _Arriving(
    this.shown,
    this.part, {
    required this.from,
    required this.child,
  });
  final Animation<double> shown;
  final Interval part;
  final Offset Function(double shown) from;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedBuilder(
    animation: shown,
    child: child,
    builder: (_, child) => Opacity(
      opacity: part.transform(shown.value.clamp(0, 1)),
      child: Transform.translate(offset: from(shown.value), child: child),
    ),
  );
}

class _Rule extends StatelessWidget {
  const _Rule();

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.symmetric(horizontal: 16),
    child: SizedBox(
      height: .66,
      child: ColoredBox(color: Tones.of(context).ink.withValues(alpha: .16)),
    ),
  );
}

class _Head extends StatelessWidget {
  const _Head(this.facts, this.open, {super.key});
  final HeldBook facts;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    return ListenableBuilder(
      listenable: facts.changes ?? kAlwaysDismissedAnimation,
      builder: (context, _) {
        final detail = facts.detail(w);
        return Press(
          '${w.readerHoldOpen(facts.book.title)}, $detail',
          open,
          Container(
            constraints: const BoxConstraints(minHeight: HeldCardSize.head),
            padding: const EdgeInsetsDirectional.fromSTEB(
              HeldCardSize.words,
              14,
              14,
              14,
            ),
            child: Row(
              spacing: 12,
              children: [
                Expanded(
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    spacing: 2,
                    children: [
                      text(
                        facts.book.title,
                        17,
                        weight: FontWeight.w600,
                        height: 1.2,
                        tracking: -.32,
                        lines: 2,
                      ),
                      text(
                        detail,
                        15,
                        height: 1.25,
                        tracking: -.2,
                        lines: 2,
                        color: GlassSurface.quiet(
                          context,
                          Tones.of(context).coverCaption,
                        ),
                      ),
                    ],
                  ),
                ),
                WpGlyph(
                  Icons.keyboard_arrow_up,
                  size: 24,
                  color: GlassSurface.quiet(
                    context,
                    Tones.of(context).coverCaption,
                  ),
                ),
              ],
            ),
          ),
          grow: false,
          radius: HeldCardSize.corner,
        );
      },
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
      child: SlideRow(
        run: run,
        builder: (context, {required under}) => _Fill(
          under: under,
          child: Press(
            _named(context.words, move),
            run,
            SizedBox(
              height: 64,
              child: Column(
                mainAxisAlignment: MainAxisAlignment.center,
                spacing: 5,
                children: [
                  WpGlyph(_mark(move), size: 24, color: ink),
                  text(
                    _named(context.words, move),
                    13,
                    height: 1.2,
                    lines: 1,
                    weight: chosen ? FontWeight.w600 : FontWeight.w500,
                    color: ink,
                    phone: PhoneText.note,
                  ),
                ],
              ),
            ),
            grow: false,
            radius: HeldCardSize.row,
          ),
        ),
      ),
    );
  }
}

class _Fill extends StatelessWidget {
  const _Fill({required this.under, required this.child});
  final bool under;
  final Widget child;

  @override
  Widget build(BuildContext context) => AnimatedContainer(
    duration: under ? Duration.zero : motion(context, 160),
    decoration: ShapeDecoration(
      color: Tones.of(context).ink.withValues(alpha: under ? .12 : 0),
      shape: RoundedSuperellipseBorder(
        borderRadius: BorderRadius.circular(HeldCardSize.row),
      ),
    ),
    child: child,
  );
}

class _Row extends StatelessWidget {
  const _Row(this.move, {required this.chosen, required this.run});
  final HeldMove move;
  final bool chosen;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) => Semantics(
    selected: chosen,
    child: SlideRow(
      run: run,
      builder: (context, {required under}) => _Fill(
        under: under,
        child: Press(
          _named(context.words, move),
          run,
          Container(
            constraints: const BoxConstraints(minHeight: 46),
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
            child: Row(
              spacing: 14,
              children: [
                WpGlyph(
                  _mark(move),
                  size: 21,
                  color: chosen ? GlassSurface.selection(context) : null,
                ),
                Expanded(
                  child: text(
                    _named(context.words, move),
                    17,
                    tracking: -.25,
                    color: chosen ? GlassSurface.selection(context) : white,
                  ),
                ),
              ],
            ),
          ),
          grow: false,
          radius: HeldCardSize.row,
        ),
      ),
    ),
  );
}
