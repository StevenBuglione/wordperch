import 'dart:async';

import 'package:material_ui/material_ui.dart';

import '../../../kit.dart';
import '../../books.dart';
import 'references.dart';

class PinnedPassages extends StatelessWidget {
  const PinnedPassages(this.note, {super.key, required this.short});

  final Note note;
  final bool short;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: note.pins,
    builder: (_, pins, _) {
      if (pins.isEmpty) return const SizedBox.shrink();
      return _Tray(note, pins, short, key: ValueKey(pins));
    },
  );
}

class _Tray extends StatefulWidget {
  const _Tray(this.note, this.pins, this.short, {super.key});
  final Note note;
  final List<DraftPassage> pins;
  final bool short;
  @override
  State<_Tray> createState() => _TrayState();
}

class _TrayState extends State<_Tray> {
  late int index = widget.pins.length - 1;

  @override
  Widget build(BuildContext context) => LayoutBuilder(
    builder: (context, box) {
      final split = box.maxWidth >= 530;
      final pins = widget.pins;
      final visible = split ? pins : [pins[index]];
      return ConstrainedBox(
        constraints: BoxConstraints(maxHeight: widget.short ? 110 : 172),
        child: Row(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            for (final pin in visible) ...[
              if (pin != visible.first) gap(12),
              Expanded(
                child: Row(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Expanded(
                      child: SingleChildScrollView(
                        primary: false,
                        key: ValueKey(pin),
                        padding: const EdgeInsets.symmetric(vertical: 6),
                        child: Column(
                          crossAxisAlignment: CrossAxisAlignment.start,
                          children: [
                            text(
                              'Chapter ${pin.chapter}   ·   ${books[pin.book].title}',
                              14,
                              color: gold,
                            ),
                            text(pin.words, 17, book: true),
                            Row(
                              children: [
                                Flexible(
                                  child: action(
                                    'Insert passage',
                                    Icons.add,
                                    () {
                                      unawaited(
                                        widget.note.manuscript.insert([
                                          excerpt(
                                            pin.book,
                                            pin.chapter,
                                            pin.words,
                                          ),
                                        ]),
                                      );
                                    },
                                    flat: true,
                                  ),
                                ),
                                if (!split && pins.length > 1) ...[
                                  text(
                                    '${index + 1} / ${pins.length}',
                                    14,
                                    color: muted,
                                  ),
                                  circle(
                                    'Switch pinned passage',
                                    index == 0
                                        ? Icons.chevron_right
                                        : Icons.chevron_left,
                                    () => setState(
                                      () => index = (index + 1) % pins.length,
                                    ),
                                    flat: true,
                                  ),
                                ],
                              ],
                            ),
                          ],
                        ),
                      ),
                    ),
                    circle(
                      'Unpin passage',
                      Icons.close,
                      () => widget.note.unpin(pin),
                      flat: true,
                    ),
                  ],
                ),
              ),
            ],
          ],
        ),
      );
    },
  );
}

class PinAction extends StatelessWidget {
  const PinAction(this.note, this.passage, {super.key});
  final Note note;
  final DraftPassage passage;

  @override
  Widget build(BuildContext context) => ValueListenableBuilder(
    valueListenable: note.pins,
    builder: (_, pins, _) =>
        pins.length >= 2 ||
            pins.contains(passage) ||
            passage.words.trim().isEmpty
        ? const SizedBox.shrink()
        : action(
            'Pin above my writing',
            Icons.bookmark_border,
            () => note.pin(passage),
            flat: true,
          ),
  );
}
