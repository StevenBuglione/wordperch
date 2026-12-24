import 'dart:typed_data';

import 'package:material_ui/material_ui.dart';

import '../kit.dart';
import 'chapter_style.dart';
import 'i18n/language.dart';
import 'page_layout.dart';
import 'page_taps.dart';
import 'reading_session.dart';

class ChapterSurface extends StatelessWidget {
  const ChapterSurface({
    super.key,
    required this.reader,
    required this.layout,
    required this.start,
    required this.end,
    required this.buildText,
  });
  final ReadingSession reader;
  final PageLayout layout;
  final int start, end;
  final Widget Function(int, int) buildText;

  Widget part(int a, int b) {
    final notes =
        layout.markup?.notes
            .where((n) => n.start >= a && n.start < b)
            .toList() ??
        [];
    final child = buildText(a, b);
    return notes.isEmpty ? child : _Footnotes(layout, a, b, notes, child);
  }

  @override
  Widget build(BuildContext context) {
    final pictures = layout.pictures(start, end);
    if (pictures.isEmpty) return part(start, end);
    final cuts = <int>{start, ...pictures.map((f) => f.at), end}.toList()
      ..sort();
    final result = <Widget>[];
    double room = layout.size.height;
    final heights = <double>[];
    for (int i = 0; i + 1 < cuts.length; i++) {
      final painter = layout.measure(cuts[i], cuts[i + 1]);
      heights.add(painter.height);
      room -= painter.height;
      painter.dispose();
    }
    final height = (room / pictures.length).clamp(0.0, layout.figureHeight);
    for (int i = 0; i < cuts.length; i++) {
      final at = cuts[i];
      for (final f in pictures.where((f) => f.at == at)) {
        result.add(
          SizedBox(
            height: height,
            child: _Picture(reader, f, key: ValueKey((f.path, f.at))),
          ),
        );
      }
      if (i + 1 < cuts.length) {
        result.add(SizedBox(height: heights[i], child: part(at, cuts[i + 1])));
      }
    }
    return ClipRect(
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: result,
      ),
    );
  }
}

class _Picture extends StatefulWidget {
  const _Picture(this.reader, this.figure, {super.key});
  final ReadingSession reader;
  final Figure figure;
  @override
  State<_Picture> createState() => _PictureState();
}

class _PictureState extends State<_Picture> {
  late final image = widget.reader.editions.illustration(
    widget.reader.edition.id,
    widget.figure.path,
  );
  @override
  Widget build(BuildContext context) => FutureBuilder<Uint8List>(
    future: image,
    builder: (c, s) {
      final label = widget.figure.alt;
      if (s.hasError) return Center(child: Text(label));
      if (s.data == null) {
        return const Center(child: CircularProgressIndicator.adaptive());
      }
      return Padding(
        padding: const EdgeInsets.symmetric(vertical: 6),
        child: Image.memory(
          s.data!,
          fit: BoxFit.contain,
          semanticLabel: label,
          errorBuilder: (_, _, _) => Center(child: Text(label)),
        ),
      );
    },
  );
}

class _Footnotes extends StatelessWidget {
  const _Footnotes(this.layout, this.start, this.end, this.notes, this.child);
  final PageLayout layout;
  final int start, end;
  final List<InlineNote> notes;
  final Widget child;
  @override
  Widget build(BuildContext context) {
    final visual = layout.run(start, end);
    final painter = TextPainter(
      text: visual.span,
      textDirection: layout.direction,
      textScaler: layout.scaler,
      textAlign: layout.alignment,
    )..layout(maxWidth: layout.size.width);
    try {
      final targets = <Widget>[];
      for (final note in notes) {
        final boxes = painter.getBoxesForSelection(
          TextSelection(
            baseOffset: visual.visualIndex(note.start - start),
            extentOffset: visual.visualIndex(
              (note.end - start).clamp(0, end - start),
            ),
          ),
        );
        if (boxes.isEmpty) continue;
        final area = boxes.first.toRect();
        final marker = layout.source.substring(note.start, note.end);
        targets.add(
          Positioned(
            left: (area.center.dx - 14).clamp(0.0, layout.size.width),
            top: area.center.dy - 14,
            width: 28,
            height: 28,
            child: OwnTap(
              Semantics(
                container: true,
                button: true,
                label: 'Footnote $marker',
                child: InkWell(
                  onTap: () => sheet(
                    context,
                    context.words.clientFootnote,
                    text(
                      note.body,
                      18,
                      book: true,
                      height: 1.5,
                      phone: PhoneText.body,
                    ),
                  ),
                ),
              ),
            ),
          ),
        );
      }
      return Stack(fit: StackFit.passthrough, children: [child, ...targets]);
    } finally {
      painter.dispose();
    }
  }
}
