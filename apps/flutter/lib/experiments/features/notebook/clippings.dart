import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../app/controls.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import '../../presets.dart';
import 'review.dart';

class Clippings extends StatelessWidget {
  const Clippings(this.d, {super.key, required this.exporting});
  final Display d;
  final bool exporting;
  @override
  Widget build(BuildContext context) {
    final c = Controls(context, d);
    final p = c.profile;
    final s = c.nav.data;
    final q = p.value('Search passages').trim().toLowerCase();
    final format = OutputFormat.values[p.pick('output')];
    final include = p.on('Include my notes');
    final clips = s.notes
        .where(
          (n) =>
              n.source.isNotEmpty &&
              (!p.on('Only favorites') || n.favorite) &&
              [
                n.source,
                n.body.text,
                n.title.text,
                books[n.book].title,
              ].any((v) => v.toLowerCase().contains(q)),
        )
        .toList();
    void preview() => sheet(
      context,
      'Preview ${format.label}',
      SelectableText(
        clips
            .map(
              (n) =>
                  n.export(books[n.book].title, format, includeNotes: include),
            )
            .join('\n\n'),
        style: type(17),
      ),
    );
    final multi = d.split || d.short;
    return NoteStage(
      d,
      exporting ? 'Export' : 'Highlights',
      [
        if (!exporting)
          c.field('Search passages')
        else ...[
          Wrap(
            spacing: 8,
            runSpacing: 6,
            children: [
              for (final option in OutputFormat.values)
                action(
                  option.label,
                  null,
                  () => p.choose('output', option.index),
                  primary: option == format,
                ),
            ],
          ),
          c.toggle('Include my notes', 'Only visible passages are included'),
        ],
        Row(
          children: [
            Expanded(
              child: text(
                '${exporting ? "Preview   ·   " : ""}${clips.length} ${clips.length == 1 ? "passage" : "passages"}',
                17,
                color: gold,
              ),
            ),
            if (q.isNotEmpty || p.on('Only favorites'))
              action('Clear', Icons.undo, () {
                if (p.on('Only favorites')) p.toggle('Only favorites');
                p.enter('Search passages', '');
              }, flat: true),
          ],
        ),
        for (int i = 0; i < clips.length; i += multi ? 2 : 1)
          if (multi)
            Row(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Expanded(child: _Clip(clips[i], !exporting || include)),
                gap(22),
                Expanded(
                  child: i + 1 < clips.length
                      ? _Clip(clips[i + 1], !exporting || include)
                      : const SizedBox.shrink(),
                ),
              ],
            )
          else
            _Clip(clips[i], !exporting || include),
      ],
      actions: [
        circle(
          'Filter highlights',
          p.on('Only favorites') ? Icons.star : Icons.tune,
          () => p.toggle('Only favorites'),
          flat: true,
        ),
        if (!exporting)
          circle(
            'Export',
            Icons.ios_share,
            () => c.nav.go(Destination.exportPage),
            flat: true,
          ),
      ],
      footer: exporting && clips.isNotEmpty
          ? Center(
              child: action(
                'Preview ${format.label}',
                null,
                preview,
                primary: true,
              ),
            )
          : null,
    );
  }
}

class _Clip extends StatelessWidget {
  const _Clip(this.note, this.include);
  final Note note;
  final bool include;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    return Press(
      note.title.text,
      () {
        nav.data.selected = note;
        nav.open(Scene.blank);
      },
      Container(
        decoration: pane(radius: 18, fill: const Color(0x0effffff)),
        padding: const EdgeInsets.all(18),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Row(
              children: [
                Jacket(note.book, 41),
                gap(14),
                Expanded(
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      text(books[note.book].title, 17, bold: true),
                      text('Chapter ${note.chapter}', 15, color: muted),
                    ],
                  ),
                ),
              ],
            ),
            gap(14),
            text(note.source, 22, book: true),
            if (include) ...[gap(14), text(note.body.text, 16, color: muted)],
          ],
        ),
      ),
      radius: 18,
    );
  }
}
