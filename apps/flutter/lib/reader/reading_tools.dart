import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../data/discovery.dart';
import '../kit.dart';
import 'components.dart';
import 'library_session.dart';
import 'reading_session.dart';

Future<void> chapters(
  BuildContext context,
  ReadingSession r,
  void Function(int, int) load,
) async {
  r.pause();
  final section = await showPanel<int>(
    context,
    Builder(
      builder: (c) => Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          text('Chapters', 24, bold: true),
          gap(12),
          for (var i = 0; i < r.edition.chapters.length; i++)
            ListTile(
              title: Text('Chapter ${i + 1}'),
              selected: i == r.section,
              autofocus: displayOf(c).couch && i == r.section,
              trailing: i == r.section ? const Icon(Icons.check) : null,
              onTap: () => Navigator.pop(c, i),
            ),
        ],
      ),
    ),
  );
  if (section != null && context.mounted) load(section, 0);
}

class ReadingTools extends StatelessWidget {
  const ReadingTools(this.session, this.book, this.r, {super.key});
  final LibrarySession session;
  final CatalogBook book;
  final ReadingSession r;
  void mode(BuildContext context) => sheet(
    context,
    'Reading mode',
    Column(
      children: [
        for (final next in [false, true])
          ListTile(
            leading: Icon(
              next ? Icons.center_focus_strong : Icons.menu_book_outlined,
            ),
            title: Text(next ? 'Focus' : 'Page'),
            autofocus: displayOf(context).couch && r.focus == next,
            trailing: r.focus == next ? const Icon(Icons.check) : null,
            onTap: () {
              r.mode(next);
              Navigator.pop(context);
            },
          ),
      ],
    ),
  );
  void display(BuildContext context) => sheet(
    context,
    'Display',
    ListenableBuilder(
      listenable: r,
      builder: (c, _) => Column(
        children: [
          text('Text size', 18),
          Slider(
            min: -2,
            max: 5,
            divisions: 7,
            value: r.prefs.font.toDouble(),
            onChanged: (v) => r.font(v.round()),
          ),
          if (r.focus) ...[
            text('${r.wpm} words per minute', 18),
            Slider(
              min: 150,
              max: 900,
              divisions: 30,
              value: r.wpm.toDouble(),
              onChanged: (v) => r.pace(v.round()),
            ),
          ],
        ],
      ),
    ),
  );
  void xray(BuildContext context) => sheet(
    context,
    'X-Ray',
    Pending(session.catalog.details(book.id), (data) {
      final facts = Details.fromJson(data).enrichments;
      if (facts.isEmpty) {
        return const Notice('No saved insights for this book yet.');
      }
      return Column(
        children: [
          for (final fact in facts)
            ExpansionTile(
              title: Text(fact['title'] as String),
              children: [
                ListTile(
                  title: Text(fact['valueText'] as String),
                  subtitle: Text(fact['quote'] as String),
                ),
              ],
            ),
        ],
      );
    }),
  );
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final side = d.couch ? 60.0 : 46.0;
    final tools = DecoratedBox(
      decoration: pane(line: const Color(0x1Affffff)),
      child: Padding(
        padding: const EdgeInsets.all(5),
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: [
            circle(
              'Reading mode',
              r.focus ? Icons.center_focus_strong : Icons.menu_book_outlined,
              () => mode(context),
              size: side,
              flat: true,
            ),
            action(
              'X-Ray',
              null,
              () => xray(context),
              tv: d.couch,
              size: side,
              flat: true,
            ),
            circle(
              'Display',
              Icons.text_fields,
              () => display(context),
              size: side,
              flat: true,
            ),
          ],
        ),
      ),
    );
    final speed = Row(
      mainAxisSize: MainAxisSize.min,
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        circle('Slower', Icons.remove, () => r.pace(r.wpm - 25), flat: true),
        action('${r.wpm} wpm', null, () => display(context), flat: true),
        circle('Faster', Icons.add, () => r.pace(r.wpm + 25), flat: true),
      ],
    );
    final play = Row(
      mainAxisSize: MainAxisSize.min,
      children: [
        circle(
          'Previous sentence',
          Icons.skip_previous,
          () => r.sentence(-1),
          size: side,
          flat: true,
        ),
        gap(12),
        circle(
          'Play',
          Icons.play_arrow_rounded,
          r.toggle,
          size: side + 14,
          first: d.couch,
          primary: true,
        ),
        gap(12),
        circle(
          'Next sentence',
          Icons.skip_next,
          () => r.sentence(1),
          size: side,
          flat: true,
        ),
      ],
    );
    return Padding(
      padding: EdgeInsets.only(bottom: d.short ? 4 : 12),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        children: [
          if (r.focus) ...[
            if (!d.short || d.w < 620) ...[
              play,
              gap(8),
              speed,
              gap(10),
            ] else
              Row(
                children: [
                  Expanded(child: Center(child: speed)),
                  play,
                  Expanded(child: Center(child: tools)),
                ],
              ),
          ],
          if (!r.focus || !d.short || d.w < 620) tools,
        ],
      ),
    );
  }
}
