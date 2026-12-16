import 'chat/reader_pane.dart';
import 'xray.dart';
import 'package:flutter/material.dart';
import '../data/catalog.dart';
import '../kit.dart';
import 'components.dart';
import 'library_session.dart';
import 'reading_session.dart';
import 'display_options.dart';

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
            autofocus:
                displayOf(context).couch && !r.listening && r.focus == next,
            trailing: !r.listening && r.focus == next
                ? const Icon(Icons.check)
                : null,
            onTap: () {
              r.mode(next);
              Navigator.pop(context);
            },
          ),
        ListTile(
          leading: const Icon(Icons.headphones),
          title: const Text('Listen'),
          autofocus: displayOf(context).couch && r.listening,
          trailing: r.listening ? const Icon(Icons.check) : null,
          onTap: () {
            r.listen();
            Navigator.pop(context);
          },
        ),
      ],
    ),
  );
  void display(BuildContext context) =>
      sheet(context, 'Display', DisplayOptions(r));
  void xray(BuildContext context) => openXray(context, session, book, r);
  @override
  Widget build(BuildContext context) {
    final d = displayOf(context);
    final side = d.couch ? 60.0 : 46.0;
    final tools = DecoratedBox(
      decoration: pane(
        line: const Color(0x1Affffff),
      ).copyWith(color: const Color(0xff232326)),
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
            if (d.couch &&
                session.reader.canAsk &&
                !session.offline &&
                !r.focus)
              action(
                'Ask about this page',
                Icons.chat_bubble_outline,
                () {
                  r.pause();
                  askFromReading(context, session, book);
                },
                tv: true,
                size: side,
                flat: true,
              ),
            if (session.reader.canAsk)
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
        circle(
          'Slower',
          Icons.remove,
          () => r.paceStep(r.look.speedIndex - 1),
          flat: true,
        ),
        action('${r.wpm} wpm', null, () => display(context), flat: true),
        circle(
          'Faster',
          Icons.add,
          () => r.paceStep(r.look.speedIndex + 1),
          flat: true,
        ),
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
          if (!r.focus && !d.short && r.remaining.chapter != null)
            Padding(
              padding: const EdgeInsets.only(bottom: 6),
              child: text(
                '${r.remaining.chapter} min left in chapter  ·  ${r.remaining.book} min in book',
                d.couch ? 20 : 13,
                color: pageInk(r),
                lines: 1,
              ),
            ),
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
