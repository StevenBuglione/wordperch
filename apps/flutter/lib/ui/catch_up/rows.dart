import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import '../wp_glyph.dart';
import 'look.dart';
import 'pieces.dart';

class LeafLabel extends StatelessWidget {
  const LeafLabel(this.words, {this.first = false, super.key});
  final String words;
  final bool first;

  @override
  Widget build(BuildContext context) => Padding(
    padding: EdgeInsets.only(top: first ? 14 : 20, bottom: 4),
    child: Semantics(
      header: true,
      child: Text(
        words,
        style: type(
          14,
          weight: FontWeight.w500,
          color: LeafLook.of(context).quiet,
          tracking: -.1,
        ),
      ),
    ),
  );
}

class _Turning extends StatelessWidget {
  const _Turning({required this.open});
  final bool open;

  @override
  Widget build(BuildContext context) => Padding(
    padding: const EdgeInsets.only(top: 4),
    child: AnimatedRotation(
      turns: open ? .25 : 0,
      duration: motion(context, 260),
      curve: curve,
      child: WpGlyph(
        Icons.chevron_right,
        size: 15,
        color: LeafLook.of(context).quiet,
      ),
    ),
  );
}

class CatchUpRow extends StatelessWidget {
  const CatchUpRow(
    this.item, {
    required this.words,
    required this.open,
    required this.toggle,
    required this.go,
    super.key,
  });
  final CatchUpItem item;
  final CatchUpWords words;
  final bool open;
  final VoidCallback toggle;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context);
    final style = type(17, color: look.told, tracking: -.3, height: 1.3);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Semantics(
          expanded: open,
          child: Press(
            [if (item.name.isNotEmpty) item.name, item.words].join('. '),
            toggle,
            radius: UiCorner.cell,
            grow: false,
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 7),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 10,
                children: [
                  Expanded(
                    child: Text.rich(
                      TextSpan(
                        style: style,
                        children: [
                          if (item.name.isNotEmpty)
                            TextSpan(
                              text: '${item.name}  ',
                              style: TextStyle(
                                color: look.ink,
                                fontWeight: FontWeight.w600,
                              ),
                            ),
                          TextSpan(text: item.words),
                        ],
                      ),
                    ),
                  ),
                  _Turning(open: open),
                ],
              ),
            ),
          ),
        ),
        Grow(
          260,
          child: open
              ? Padding(
                  padding: const EdgeInsets.only(top: 2, bottom: 8),
                  child: LeafQuote(item.from, words: words, go: go),
                )
              : const SizedBox(width: double.infinity),
        ),
      ],
    );
  }
}

class LeafQuote extends StatelessWidget {
  const LeafQuote(
    this.line, {
    required this.words,
    required this.go,
    this.large = false,
    this.marks = const [],
    super.key,
  });
  final BookLine line;
  final CatchUpWords words;
  final ValueChanged<BookLine> go;
  final bool large;
  final List<String> marks;

  static String _tidy(String words) => words
      .trim()
      .replaceAll(RegExp(r'\s*\n\s*'), '\n')
      .replaceFirst(RegExp(r'[,;]$'), '…');

  List<bool> _marked(String said) {
    final lit = List.filled(said.length, false);
    for (final mark in marks) {
      final part = _tidy(mark), at = said.indexOf(part);
      at < 0
          ? lit.fillRange(0, said.length, true)
          : lit.fillRange(at, at + part.length, true);
    }
    return lit;
  }

  List<TextSpan> _spans(String said, Color marker) {
    final lit = _marked(said), spans = <TextSpan>[];
    for (var from = 0, to = 1; to <= said.length; to++) {
      if (to < said.length && lit[to] == lit[from]) continue;
      spans.add(
        TextSpan(
          text: said.substring(from, to),
          style: lit[from] ? TextStyle(backgroundColor: marker) : null,
        ),
      );
      from = to;
    }
    return spans;
  }

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context), said = _tidy(line.words);
    return _Opens(
      line,
      said: said,
      words: words,
      go: go,
      named: !large,
      child: Text.rich(
        TextSpan(
          children: _spans(said, look.marker),
          style: type(
            large ? 20 : 17,
            book: true,
            optical: true,
            color: large || marks.isNotEmpty ? look.ink : look.quiet,
            height: 1.4,
          ),
        ),
      ),
    );
  }
}

class LeafNote extends StatelessWidget {
  const LeafNote(this.note, {required this.words, required this.go, super.key});
  final CatchUpNote note;
  final CatchUpWords words;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) => _Opens(
    note.from,
    said: note.words,
    words: words,
    go: go,
    child: Text(
      note.words,
      style: type(
        17,
        color: LeafLook.of(context).ink,
        tracking: -.3,
        height: 1.3,
      ),
    ),
  );
}

class LeafPerson extends StatelessWidget {
  const LeafPerson(
    this.met, {
    required this.words,
    required this.go,
    super.key,
  });
  final CatchUpItem met;
  final CatchUpWords words;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context);
    return _Opens(
      met.from,
      said: '${met.name}. ${met.words}',
      words: words,
      go: go,
      named: false,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 1,
        children: [
          Text(
            met.name,
            style: type(
              17,
              weight: FontWeight.w600,
              color: look.ink,
              tracking: -.3,
              height: 1.3,
            ),
          ),
          Text(
            met.words,
            style: type(
              17,
              book: true,
              optical: true,
              color: look.quiet,
              height: 1.4,
            ),
          ),
        ],
      ),
    );
  }
}

class _Opens extends StatelessWidget {
  const _Opens(
    this.line, {
    required this.said,
    required this.words,
    required this.go,
    required this.child,
    this.named = true,
  });
  final BookLine line;
  final String said;
  final CatchUpWords words;
  final ValueChanged<BookLine> go;
  final bool named;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final chapter = switch (line.chapter) {
      final number? => words.chapter(number),
      null => null,
    };
    return Press(
      [said, ?chapter].join(' '),
      () => go(line),
      radius: UiCorner.cell,
      grow: false,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 3),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 5,
          children: [
            child,
            if (named && chapter != null)
              Text(
                chapter,
                style: type(
                  14,
                  color: LeafLook.of(context).quiet,
                  weight: FontWeight.w500,
                  tracking: -.1,
                ),
              ),
          ],
        ),
      ),
    );
  }
}

class LeafChapters extends StatelessWidget {
  const LeafChapters(this.chapters, {super.key});
  final List<NamedChapter> chapters;

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (:number, :title) in chapters)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Text(
              '$number  $title',
              style: type(17, color: look.told, tracking: -.3, height: 1.25),
            ),
          ),
      ],
    );
  }
}

class LeafFold extends StatelessWidget {
  const LeafFold(
    this.title, {
    required this.open,
    required this.toggle,
    required this.child,
    super.key,
  });
  final String title;
  final bool open;
  final VoidCallback toggle;
  final Widget child;

  @override
  Widget build(BuildContext context) {
    final look = LeafLook.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.stretch,
      children: [
        Container(height: .5, color: look.faint),
        Semantics(
          expanded: open,
          child: Press(
            title,
            toggle,
            radius: UiCorner.cell,
            grow: false,
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: Row(
                children: [
                  Expanded(
                    child: Text(
                      title,
                      style: type(
                        17,
                        color: look.ink,
                        tracking: -.3,
                        weight: FontWeight.w500,
                      ),
                    ),
                  ),
                  _Turning(open: open),
                ],
              ),
            ),
          ),
        ),
        Grow(300, child: open ? child : const SizedBox(width: double.infinity)),
      ],
    );
  }
}
