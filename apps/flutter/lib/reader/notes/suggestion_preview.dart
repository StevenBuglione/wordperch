import 'package:material_ui/material_ui.dart';

import '../../data/api.dart';
import '../../domain/study_entry.dart';
import '../../kit.dart';
import '../../ui/wp_glyph.dart';
import '../book_parts.dart';
import '../components.dart';
import '../i18n/language.dart';

BoxDecoration _card(BuildContext context) {
  final tones = Tones.of(context);
  final fill = switch (tones) {
    Tones.dark ||
    Tones.phoneDark ||
    Tones.couch ||
    Tones.focused => const Color(0x0affffff),
    Tones.paper => const Color(0x081d1b18),
    Tones.contrast => tones.control,
  };
  return pane(radius: 14, fill: Color.alphaBlend(fill, tones.canvas));
}

class SuggestionAction extends StatelessWidget {
  const SuggestionAction(
    this.label,
    this.run, {
    this.secondary = false,
    super.key,
  });
  final String label;
  final VoidCallback? run;
  final bool secondary;

  @override
  Widget build(BuildContext context) {
    final tones = Tones.of(context), d = displayOf(context);
    return FilledButton(
      style: FilledButton.styleFrom(
        visualDensity: VisualDensity.standard,
        backgroundColor: secondary ? tones.control : tones.ink,
        foregroundColor: secondary ? tones.ink : tones.canvas,
        minimumSize: Size(
          44,
          d.mobile
              ? 50
              : d.name == 'web'
              ? 44
              : 46,
        ),
        padding: EdgeInsets.symmetric(horizontal: d.mobile ? 16 : 14),
        textStyle: type(15, bold: true),
      ),
      onPressed: run,
      child: Text(label),
    );
  }
}

class SuggestionSummary extends StatelessWidget {
  const SuggestionSummary(this.count, this.open, {super.key});
  final Future<int> count;
  final VoidCallback open;

  @override
  Widget build(BuildContext context) => FutureBuilder<int>(
    future: count,
    builder: (context, snapshot) {
      final n = snapshot.data ?? 0;
      if (n == 0) return const SizedBox.shrink();
      final w = context.words;
      final title = w.notesSuggestionsCount(n, n);
      final tones = Tones.of(context);
      return Press(
        title,
        open,
        Container(
          decoration: _card(context),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 14),
          child: Row(
            spacing: 12,
            children: [
              WpGlyph(Icons.edit_note, color: tones.secondary, size: 18),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  spacing: 2,
                  children: [
                    text(title, 16, bold: true, phone: PhoneText.body),
                    text(w.notesSuggestionsAbout, 13, color: muted, lines: 2),
                  ],
                ),
              ),
              WpGlyph(Icons.chevron_right, color: tones.secondary, size: 18),
            ],
          ),
        ),
        radius: 14,
      );
    },
  );
}

class SuggestionPreview extends StatelessWidget {
  const SuggestionPreview(
    this.item, {
    this.parts,
    required this.accept,
    required this.skip,
    super.key,
  });
  final Json item;
  final BookParts? parts;
  final VoidCallback? accept, skip;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final before = item['note'] as Json, after = item['after'] as Json;
    final kind = item['kind'];
    String? called(Object? chapter, [Json? note]) => switch (chapter) {
      final int number =>
        parts?.chapter(w, number, note) ?? w.notesChapter(number),
      _ => null,
    };
    String? named(Json note) => called(note['chapter'], note);
    final original = _Version(w.notesBefore, before, named(before));
    final extra = item['other'] as Json?;
    final other = extra == null
        ? null
        : _Version(w.notesAnd, extra, named(extra));
    final from = named(before) ?? w.notesNoChapter;
    final target = after['chapter'] ?? int.tryParse('${item['value']}');
    return Container(
      decoration: _card(context),
      padding: const EdgeInsets.all(20),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        spacing: 14,
        children: [
          text(
            switch (kind) {
              'merge' => w.notesSuggestionMerge,
              'tag' => w.notesSuggestionTag,
              _ => w.notesSuggestionFile,
            },
            15,
            bold: true,
          ),
          text(item['reason'] as String, 15, color: muted, height: 1.4),
          if (kind == 'merge') ...[
            if (displayOf(context).mobile || other == null) ...[
              original,
              ?other,
            ] else
              Row(
                spacing: 24,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Expanded(child: original),
                  Expanded(child: other),
                ],
              ),
            _Version(w.notesAfterOne, after, named(after), result: true),
          ] else if (kind == 'tag') ...[
            original,
            _Version(w.notesAfter, after, named(after), result: true),
            text(
              w.notesAddedTag(item['value']),
              16,
              bold: true,
              phone: PhoneText.body,
            ),
          ] else ...[
            _quote(context, before, false, 3),
            text(
              w.notesMoveToChapter(from, called(target) ?? w.notesNoChapter),
              15,
              bold: true,
            ),
          ],
          Wrap(
            spacing: 10,
            runSpacing: 8,
            children: [
              SuggestionAction(w.notesAccept, accept),
              SuggestionAction(w.notesSkip, skip, secondary: true),
            ],
          ),
        ],
      ),
    );
  }
}

Color _caption(BuildContext context) {
  final tones = Tones.of(context);
  return tones.isDark ? const Color(0xffa1a1a6) : tones.secondary;
}

Widget _quote(BuildContext context, Json note, bool faded, int lines) {
  final tones = Tones.of(context);
  return Text(
    note['quote'] as String,
    maxLines: lines,
    overflow: TextOverflow.ellipsis,
    style: type(
      onPhone(context, 17, 16),
      book: true,
      color: faded ? _caption(context) : tones.secondary,
      height: 1.4,
    ).copyWith(fontStyle: FontStyle.italic),
  );
}

class _Version extends StatelessWidget {
  const _Version(this.label, this.note, this.chapter, {this.result = false});
  final String label;
  final String? chapter;
  final Json note;
  final bool result;

  @override
  Widget build(BuildContext context) {
    final w = context.words;
    final body = notePiece(note['body'] as String? ?? '');
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      spacing: 6,
      children: [
        text(label, 13, color: _caption(context)),
        _quote(context, note, !result, 4),
        if (body.trim().isNotEmpty)
          text(
            body,
            16,
            color: result ? white : muted,
            lines: 6,
            height: 1.4,
            phone: PhoneText.body,
          ),
        text(
          chapter ?? w.notesNotFiled,
          12,
          color: _caption(context),
          phone: PhoneText.note,
        ),
      ],
    );
  }
}
