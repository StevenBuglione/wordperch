import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

import '../../kit.dart';
import '../../ui/haptics.dart';
import '../../ui/wp_glyph.dart';
import 'props.dart';
import 'questions.dart';
import 'stage.dart';

class BookPlain extends StatefulWidget {
  const BookPlain(
    this.stage,
    this.question,
    this.answer,
    this.done, {
    super.key,
  });
  final BookStage stage;
  final TestQuestion question;
  final List<String> answer;
  final SceneDone done;
  @override
  State<BookPlain> createState() => _BookPlainState();
}

class _BookPlainState extends State<BookPlain> {
  final scroll = ScrollController();
  late final order = [...widget.question.choices];
  late int chapter = math.max(1, furthest ~/ 2);
  bool? right;
  String also = '';

  BookStage get stage => widget.stage;
  TestQuestion get q => widget.question;
  int get furthest => stage.look.chapterAt(stage.look.place - .0001);

  @override
  void dispose() {
    scroll.dispose();
    super.dispose();
  }

  void _answer(bool good, String said) {
    if (right != null) return;
    Haptics.open();
    setState(() {
      right = good;
      also = good ? '' : said;
      order.sort(
        (a, b) =>
            widget.answer.indexOf(a.id).compareTo(widget.answer.indexOf(b.id)),
      );
    });
    scroll.jumpTo(0);
    widget.done(right: good);
  }

  void _ordered() => _answer(
    [
      for (final (i, c) in order.indexed) c.id == widget.answer[i],
    ].every((same) => same),
    '',
  );

  void _shift(int from, int by) {
    final to = from + by;
    if (to < 0 || to >= order.length) return;
    Haptics.selection();
    setState(() => order.insert(to, order.removeAt(from)));
  }

  void _step(int by) {
    Haptics.selection();
    setState(() => chapter = (chapter + by).clamp(1, furthest));
  }

  Widget _words(String words, {double size = 20}) => Text(
    words,
    style: type(
      size,
      weight: FontWeight.w600,
      color: paperInk,
      tracking: -.4,
      height: 1.18,
    ),
  );

  Widget _slip(int shade, Widget child) => Padding(
    padding: const EdgeInsets.only(bottom: 12),
    child: PaperTab(
      stage.look,
      shade: shade,
      hug: true,
      child: Padding(
        padding: const EdgeInsets.symmetric(horizontal: 18, vertical: 16),
        child: child,
      ),
    ),
  );

  Widget _arrow(String label, IconData icon, VoidCallback? run) => Opacity(
    opacity: run == null ? .25 : 1,
    child: Press(
      label,
      run ?? () {},
      feel: true,
      SizedBox.square(
        dimension: 48,
        child: Center(child: WpGlyph(icon, size: 26, color: paperInk)),
      ),
    ),
  );

  List<Widget> _choices() => switch (q.kind) {
    TestKind.order => [
      for (final (i, c) in order.indexed)
        _slip(
          i,
          Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _words(c.text),
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  _arrow(
                    'Move ${c.text} earlier',
                    Icons.keyboard_arrow_up,
                    i == 0 ? null : () => _shift(i, -1),
                  ),
                  _arrow(
                    'Move ${c.text} later',
                    Icons.keyboard_arrow_down,
                    i == order.length - 1 ? null : () => _shift(i, 1),
                  ),
                ],
              ),
            ],
          ),
        ),
      Center(child: StageButton('Done', _ordered, strong: true)),
    ],
    TestKind.place => [
      _slip(
        1,
        Column(
          children: [
            Row(
              children: [
                _arrow(
                  'Earlier chapter',
                  Icons.chevron_left,
                  chapter == 1 ? null : () => _step(-1),
                ),
                Expanded(
                  child: Semantics(
                    liveRegion: true,
                    label: 'Chapter $chapter',
                    excludeSemantics: true,
                    child: FittedBox(
                      fit: BoxFit.scaleDown,
                      child: _words('$chapter', size: 50),
                    ),
                  ),
                ),
                _arrow(
                  'Later chapter',
                  Icons.chevron_right,
                  chapter == furthest ? null : () => _step(1),
                ),
              ],
            ),
            if (stage.round.name(chapter) case final name when name.isNotEmpty)
              Text(
                name,
                textAlign: TextAlign.center,
                style: type(17, color: paperInk, tracking: -.3, height: 1.2),
              ),
          ],
        ),
      ),
      Center(
        child: StageButton(
          'Choose',
          () => _answer(chapter == q.chapter, 'You said Chapter $chapter.'),
          strong: true,
        ),
      ),
    ],
    _ => [
      for (final (i, c) in q.choices.indexed)
        Press(
          c.text,
          () => _answer(c.id == q.answer, 'You said ${c.text}.'),
          feel: true,
          _slip(i, _words(c.text)),
        ),
    ],
  };

  List<Widget> _shown() {
    final name = q.choices.where((c) => c.id == q.answer).firstOrNull?.text;
    final chapters = order.map((c) => c.chapter).toSet().length > 1;
    return [
      Verdict(right: right!, also: also),
      const SizedBox(height: 18),
      if (q.kind == TestKind.order)
        for (final (i, c) in order.indexed)
          _slip(
            i,
            _words(chapters ? '${c.text}, Chapter ${c.chapter}' : c.text),
          ),
      DecoratedBox(
        decoration: BoxDecoration(
          color: PaperColors.of(context).page,
          borderRadius: BorderRadius.circular(6),
        ),
        child: Padding(
          padding: const EdgeInsets.all(20),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              _words(name ?? 'Chapter ${q.chapter}'),
              const SizedBox(height: 10),
              LitPassage(q.passage, lit: q.lit, shown: 1),
              const SizedBox(height: 14),
              Press(
                'Read it there',
                () {},
                feel: true,
                Padding(
                  padding: const EdgeInsets.symmetric(vertical: 8),
                  child: Text(
                    'Read it there',
                    style: type(17, color: paperInk, tracking: -.3),
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    ];
  }

  @override
  Widget build(BuildContext context) => Positioned.fill(
    top: 112,
    child: SingleChildScrollView(
      controller: scroll,
      padding: const EdgeInsets.fromLTRB(24, 6, 24, 130),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: right == null
            ? [Asked(q, large: 30), const SizedBox(height: 24), ..._choices()]
            : _shown(),
      ),
    ),
  );
}
