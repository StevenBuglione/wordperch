import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../story/bits.dart';
import '../story/look.dart';
import '../typography.dart';
import 'rows.dart';
import 'runs_on.dart';

class CatchUpLeaf extends StatefulWidget {
  const CatchUpLeaf(
    this.catchUp, {
    required this.go,
    this.talk,
    this.held,
    this.test,
    this.words = const CatchUpWords(),
    super.key,
  });
  final CatchUp catchUp;
  final ValueChanged<BookLine> go;
  final VoidCallback? talk, test;
  final ValueChanged<BuildContext>? held;
  final CatchUpWords words;

  @override
  State<CatchUpLeaf> createState() => _CatchUpLeafState();
}

class _CatchUpLeafState extends State<CatchUpLeaf> {
  Object? opened;
  bool path = false;

  void _toggle(Object thing) =>
      setState(() => opened = opened == thing ? null : thing);

  List<Widget> _items(List<CatchUpItem> items) => [
    for (final item in items)
      CatchUpRow(
        item,
        open: opened == item,
        toggle: () => _toggle(item),
        go: widget.go,
      ),
  ];

  List<Widget> get _written {
    final c = widget.catchUp, words = widget.words;
    return [
      if (c.open.isNotEmpty) ...[LeafLabel(words.open), ..._items(c.open)],
      if (c.present.isNotEmpty) ...[
        LeafLabel(c.ideas ? words.ideas : words.present),
        ..._items(c.present),
      ],
      if (c.path.isNotEmpty) ...[
        const SizedBox(height: 14),
        LeafFold(
          words.path,
          open: path,
          toggle: () => setState(() => path = !path),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: [
              ..._items(c.path),
              if (widget.test case final test?) LeafTest(words, test),
            ],
          ),
        ),
      ],
    ];
  }

  List<Widget> get _plain {
    final c = widget.catchUp, words = widget.words;
    return [
      LeafLabel(words.lastRead, first: true),
      LeafQuote(c.lastLines, go: widget.go, large: true),
      if (c.marked.isNotEmpty) LeafLabel(words.marked),
      for (final line in c.marked) LeafQuote(line, go: widget.go, marked: true),
      if (c.notes.isNotEmpty) LeafLabel(words.noted),
      for (final line in c.notes) LeafNote(line, go: widget.go),
      if (c.chapters.isNotEmpty) ...[
        LeafLabel(words.behind),
        LeafChapters(c.chapters),
      ],
    ];
  }

  @override
  Widget build(BuildContext context) {
    final look = StoryLook.of(context), c = widget.catchUp;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: widget.words.leaf,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Flexible(
            child: RunsOn(
              child: SingleChildScrollView(
                padding: const EdgeInsets.fromLTRB(22, 20, 22, 6),
                child: Arrive(
                  child: Column(
                    key: ValueKey(c.written),
                    crossAxisAlignment: CrossAxisAlignment.stretch,
                    children: [
                      Text(
                        widget.words.away(c.chapter, c.away),
                        style: type(
                          14,
                          weight: FontWeight.w500,
                          color: look.quiet,
                          tracking: -.1,
                        ),
                      ),
                      if (c.written) ...[
                        const SizedBox(height: 8),
                        Text(
                          c.now,
                          style: type(
                            22,
                            weight: FontWeight.w600,
                            color: look.ink,
                            tracking: -.5,
                            height: 1.24,
                            optical: true,
                          ),
                        ),
                        ..._written,
                      ] else
                        ..._plain,
                    ],
                  ),
                ),
              ),
            ),
          ),
          if (widget.talk case final talk?)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
              child: Builder(
                builder: (anchor) => StoryPill(
                  widget.words.talk,
                  talk,
                  quiet: true,
                  icon: Icons.graphic_eq,
                  held: switch (widget.held) {
                    final held? => () => held(anchor),
                    null => null,
                  },
                ),
              ),
            )
          else
            const SizedBox(height: 14),
        ],
      ),
    );
  }
}
