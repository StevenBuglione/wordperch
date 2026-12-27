import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../domain/catch_up.dart';
import '../../domain/catch_up_words.dart';
import '../motion.dart';
import '../press.dart';
import '../tokens.dart';
import '../typography.dart';
import 'look.dart';
import 'pieces.dart';
import 'rows.dart';
import 'runs_on.dart';

class CatchUpLeaf extends StatefulWidget {
  const CatchUpLeaf(
    this.catchUp, {
    required this.heading,
    required this.words,
    required this.go,
    this.talk,
    this.held,
    this.test,
    this.people = const [],
    this.ask,
    this.asking = false,
    this.failed = false,
    super.key,
  });
  final CatchUp catchUp;
  final String heading;
  final CatchUpWords words;
  final ValueChanged<BookLine> go;
  final List<CatchUpItem> people;
  final VoidCallback? ask;
  final bool asking, failed;
  final VoidCallback? talk;
  final ValueChanged<BuildContext>? held;
  final VoidCallback? test;

  @override
  State<CatchUpLeaf> createState() => _CatchUpLeafState();
}

class _CatchUpLeafState extends State<CatchUpLeaf> {
  Object? opened;
  bool path = false;
  final _text = GlobalKey(), _button = GlobalKey();
  final _scroll = ScrollController();
  double _least = 0, _freed = 0;

  static double _tall(GlobalKey part) => part.currentContext?.size?.height ?? 0;

  @override
  void didUpdateWidget(CatchUpLeaf old) {
    super.didUpdateWidget(old);
    if (_least > 0 && old.ask != null && widget.ask == null) {
      _least += _freed;
      _freed = 0;
    }
    if (old.catchUp.now == null && widget.catchUp.now != null) {
      WidgetsBinding.instance.addPostFrameCallback((_) => _toTop());
    }
  }

  void _toTop() {
    if (!mounted || !_scroll.hasClients || _scroll.offset == 0) return;
    unawaited(
      _scroll.animateTo(0, duration: motion(context, 260), curve: curve),
    );
  }

  @override
  void dispose() {
    _scroll.dispose();
    super.dispose();
  }

  void _toggle(Object thing) =>
      setState(() => opened = opened == thing ? null : thing);

  List<Widget> _items(List<CatchUpItem> items) => [
    for (final item in items)
      CatchUpRow(
        item,
        words: widget.words,
        open: opened == item,
        toggle: () => _toggle(item),
        go: widget.go,
      ),
  ];

  List<Widget> _written(CatchUpItem now) {
    final c = widget.catchUp, words = widget.words;
    return [
      const SizedBox(height: 8),
      _Headline(
        now,
        words: words,
        open: opened == now,
        toggle: () => _toggle(now),
        go: widget.go,
      ),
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
            children: _items(c.path),
          ),
        ),
      ],
      if (_least > 0) ..._own(first: false),
    ];
  }

  List<Widget> _own({required bool first}) {
    final c = widget.catchUp, words = widget.words, go = widget.go;
    return [
      if (c.lastLines case final lines?) ...[
        LeafLabel(words.lastRead, first: first),
        LeafQuote(
          lines,
          words: words,
          go: go,
          large: first,
          marks: [for (final line in c.lastMarks) line.words],
        ),
      ],
      if (first && widget.people.isNotEmpty) LeafLabel(words.people),
      if (first)
        for (final one in widget.people) LeafPerson(one, words: words, go: go),
      if (c.otherMarks.isNotEmpty) LeafLabel(words.marked),
      for (final line in c.otherMarks)
        LeafQuote(line, words: words, go: go, marks: [line.words]),
      if (c.notes.isNotEmpty) LeafLabel(words.noted),
      for (final note in c.notes) LeafNote(note, words: words, go: go),
    ];
  }

  List<Widget> get _plain => [
    ..._own(first: true),
    if (widget.catchUp.chapters.isNotEmpty) ...[
      LeafLabel(widget.words.behind),
      LeafChapters(widget.catchUp.chapters),
    ],
  ];

  Widget _asks(CatchUpWords words) {
    final ask = widget.ask;
    if (ask == null) return const SizedBox(width: double.infinity);
    final last = widget.talk == null && widget.test == null;
    return Padding(
      padding: EdgeInsets.only(bottom: last ? 0 : 8),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        spacing: 8,
        children: [
          if (widget.failed)
            Semantics(
              liveRegion: true,
              child: Text(
                words.failed,
                textAlign: TextAlign.center,
                style: type(
                  14,
                  weight: FontWeight.w500,
                  color: LeafLook.of(context).quiet,
                  tracking: -.1,
                ),
              ),
            ),
          LeafButton(
            key: _button,
            widget.asking ? words.asking : words.ask,
            null,
            () {
              _least = _tall(_text);
              _freed = _tall(_button) + (last ? 0 : 8);
              ask();
            },
            main: true,
            busy: widget.asking,
          ),
        ],
      ),
    );
  }

  @override
  Widget build(BuildContext context) {
    final now = widget.catchUp.now;
    return Semantics(
      container: true,
      explicitChildNodes: true,
      label: widget.words.leaf,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: [
          Flexible(
            child: AnimatedContainer(
              key: _text,
              duration: motion(context, 260),
              curve: curve,
              constraints: BoxConstraints(minHeight: _least),
              child: RunsOn(
                child: SingleChildScrollView(
                  controller: _scroll,
                  padding: const EdgeInsets.fromLTRB(22, 20, 22, 6),
                  child: Arrive(
                    child: Column(
                      key: ValueKey(now != null),
                      crossAxisAlignment: CrossAxisAlignment.stretch,
                      children: [
                        Text(
                          widget.heading,
                          style: type(
                            14,
                            weight: FontWeight.w500,
                            color: LeafLook.of(context).quiet,
                            tracking: -.1,
                          ),
                        ),
                        ...now == null ? _plain : _written(now),
                      ],
                    ),
                  ),
                ),
              ),
            ),
          ),
          if (widget.ask != null ||
              widget.talk != null ||
              widget.test != null ||
              _least > 0)
            Padding(
              padding: const EdgeInsets.fromLTRB(16, 8, 16, 16),
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: [
                  Grow(260, child: _asks(widget.words)),
                  if (widget.talk case final talk?)
                    Builder(
                      builder: (anchor) => LeafButton(
                        widget.words.talk,
                        Icons.graphic_eq,
                        talk,
                        held: switch (widget.held) {
                          final held? => () => held(anchor),
                          null => null,
                        },
                      ),
                    ),
                  Grow(
                    260,
                    child: switch (widget.test) {
                      final test? => Padding(
                        padding: EdgeInsets.only(
                          top: widget.talk == null ? 0 : 8,
                        ),
                        child: LeafButton(widget.words.test, null, test),
                      ),
                      null => const SizedBox(width: double.infinity),
                    },
                  ),
                ],
              ),
            )
          else
            const SizedBox(height: 14),
        ],
      ),
    );
  }
}

class _Headline extends StatelessWidget {
  const _Headline(
    this.now, {
    required this.words,
    required this.open,
    required this.toggle,
    required this.go,
  });
  final CatchUpItem now;
  final CatchUpWords words;
  final bool open;
  final VoidCallback toggle;
  final ValueChanged<BookLine> go;

  @override
  Widget build(BuildContext context) => Column(
    crossAxisAlignment: CrossAxisAlignment.stretch,
    children: [
      Semantics(
        expanded: open,
        child: Press(
          now.words,
          toggle,
          radius: UiCorner.cell,
          grow: false,
          Text(
            now.words,
            style: type(
              22,
              weight: FontWeight.w600,
              color: LeafLook.of(context).ink,
              tracking: -.5,
              height: 1.24,
              optical: true,
            ),
          ),
        ),
      ),
      Grow(
        260,
        child: open
            ? Padding(
                padding: const EdgeInsets.only(top: 10, bottom: 4),
                child: LeafQuote(now.from, words: words, go: go),
              )
            : const SizedBox(width: double.infinity),
      ),
    ],
  );
}
