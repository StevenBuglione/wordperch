import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../motion.dart';
import '../press.dart';
import '../story/bits.dart';
import '../story/look.dart';
import '../tokens.dart';
import '../typography.dart';
import '../wp_glyph.dart';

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
          color: StoryLook.of(context).quiet,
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
        color: StoryLook.of(context).quiet,
      ),
    ),
  );
}

class CatchUpRow extends StatelessWidget {
  const CatchUpRow(
    this.item, {
    required this.open,
    required this.toggle,
    required this.go,
    super.key,
  });
  final CatchUpItem item;
  final bool open;
  final VoidCallback toggle;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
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
                  child: LeafQuote(item.from, go: go),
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
    required this.go,
    this.large = false,
    this.marked = false,
    super.key,
  });
  final BookLine line;
  final ValueChanged<BookLine> go;
  final bool large, marked;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    final style = type(
      large ? 20 : 17,
      book: true,
      optical: true,
      color: large || marked ? look.ink : look.quiet,
      height: 1.4,
    );
    final said = line.words.replaceFirst(RegExp(r'[,;]$'), '…');
    final at = line.lit.isEmpty ? -1 : line.words.indexOf(line.lit);
    final quote = Text.rich(
      TextSpan(
        style: style,
        children: at < 0
            ? [
                TextSpan(
                  text: said,
                  style: marked
                      ? TextStyle(backgroundColor: look.marker)
                      : null,
                ),
              ]
            : [
                TextSpan(text: line.words.substring(0, at)),
                TextSpan(
                  text: line.lit,
                  style: TextStyle(color: look.ink),
                ),
                TextSpan(text: said.substring(at + line.lit.length)),
              ],
      ),
    );
    final chapter = const CatchUpWords().chapter(line.chapter);
    return Press(
      '${line.words} $chapter',
      () => go(line),
      radius: UiCorner.cell,
      grow: false,
      Padding(
        padding: const EdgeInsets.symmetric(vertical: 3),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            quote,
            if (!large)
              Padding(
                padding: const EdgeInsets.only(top: 5),
                child: _From(chapter),
              ),
          ],
        ),
      ),
    );
  }
}

class _From extends StatelessWidget {
  const _From(this.chapter);
  final String chapter;

  @override
  Widget build(BuildContext context) => Text(
    chapter,
    style: type(
      14,
      color: StoryLook.of(context).quiet,
      weight: FontWeight.w500,
      tracking: -.1,
    ),
  );
}

class LeafNote extends StatelessWidget {
  const LeafNote(this.line, {required this.go, super.key});
  final BookLine line;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) => Press(
    line.words,
    () => go(line),
    radius: UiCorner.cell,
    grow: false,
    Padding(
      padding: const EdgeInsets.symmetric(vertical: 3),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 5,
        children: [
          Text(
            line.words,
            style: type(
              17,
              color: StoryLook.of(context).ink,
              tracking: -.3,
              height: 1.3,
            ),
          ),
          _From(const CatchUpWords().chapter(line.chapter)),
        ],
      ),
    ),
  );
}

class LeafChapters extends StatelessWidget {
  const LeafChapters(this.names, {super.key});
  final List<String> names;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        for (final (i, name) in names.indexed)
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 4),
            child: Text(
              '${i + 1}  $name',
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
    final look = StoryLook.of(context);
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

class LeafTest extends StatelessWidget {
  const LeafTest(this.words, this.run, {super.key});
  final CatchUpWords words;
  final VoidCallback run;

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context);
    return Press(
      '${words.testMe}. ${words.testAbout}',
      run,
      radius: UiCorner.cell,
      grow: false,
      Padding(
        padding: const EdgeInsets.only(top: 14, bottom: 12),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          spacing: 12,
          children: [
            WpGlyph(Icons.checklist, size: 22, color: look.ink),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                spacing: 2,
                children: [
                  Text(
                    words.testMe,
                    style: type(
                      17,
                      weight: FontWeight.w600,
                      color: look.ink,
                      tracking: -.3,
                    ),
                  ),
                  Text(
                    words.testAbout,
                    style: type(14, color: look.quiet, tracking: -.1),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
