import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../presets.dart';
import '../../../ui/rail.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../books.dart';
import '../../catalog/jacket.dart';
import 'covers.dart';
import 'reading_list.dart';

class SeriesPage extends StatefulWidget {
  const SeriesPage(this.d, this.id, {super.key});
  final Display d;
  final int id;
  @override
  State<SeriesPage> createState() => _SeriesPageState();
}

class _SeriesPageState extends State<SeriesPage> {
  Completion? undo;
  @override
  Widget build(BuildContext context) {
    final r = context.watch<ReadingList>();
    final nav = context.read<AppNavigation>();
    final d = widget.d;
    final name = books[widget.id].series!;
    final ids = r.volumes(name);
    final expected = name == 'The Glass House' ? 7 : ids.length;
    final current = r.current(ids);
    final face = current ?? ids.first;
    final width = d.couch
        ? 233.0
        : d.wide
        ? 184.0
        : d.split
        ? 158.0
        : 116.0;
    final count = ids.where(r.finished).length;
    return Stack(
      fit: StackFit.expand,
      children: [
        AnimatedSwitcher(
          duration: motion(context, 265),
          child: Light(face, key: ValueKey(face), dim: .41),
        ),
        ListView(
          padding: EdgeInsets.fromLTRB(
            d.gutter,
            d.top + (d.couch ? 78 : 60),
            d.gutter,
            d.bottom + 60,
          ),
          children: [
            _SeriesHeader(
              d,
              face,
              current == null,
              count,
              expected,
              r.next(ids, face),
              () {
                final result = r.finish(face);
                setState(() => undo = result);
              },
            ),
            gap(d.couch ? 44 : 20),
            Rail(
              d,
              'In reading order',
              expected,
              (index, w) => index == ids.length
                  ? _Missing(d, w, expected)
                  : _Volume(d, w, ids[index], face, r.next(ids, face)),
              initial: ids.indexOf(face),
              size: width,
              height: width / .68 + d.meta * 3.1 + 18,
            ),
            gap(16),
            text('About the series', d.sectionSize, bold: true),
            gap(12),
            Align(
              alignment: Alignment.centerLeft,
              child: SizedBox(
                width: d.couch ? 1050 : 720,
                child: text(books[face].summary, d.meta * 1.12),
              ),
            ),
            gap(12),
            text(
              '${books[face].genre}   ·   ${books[ids.first].year}–${books[ids.last].year}   ·   ${ids.length} in your library',
              d.meta,
              color: muted,
            ),
            if (expected > ids.length)
              text('Book $expected is missing.', d.meta, color: muted),
          ],
        ),
        Positioned(
          top: d.top + 6,
          left: d.gutter,
          right: d.gutter,
          child: Row(
            children: [
              circle(
                'Back',
                Icons.chevron_left,
                nav.back,
                size: d.couch ? 66 : 44,
              ),
              const Spacer(),
              if (undo != null)
                action(
                  'Undo',
                  Icons.undo,
                  () {
                    r.undo(undo!);
                    setState(() => undo = null);
                  },
                  flat: true,
                  tv: d.couch,
                ),
              circle(
                'Series information',
                Icons.info_outline,
                () => sheet(
                  context,
                  name,
                  Column(
                    children: [
                      text(books[face].summary, d.meta),
                      option(
                        context,
                        'About ${books[face].author}',
                        Icons.person_outline,
                        () => nav.go(Destination.author, id: face),
                      ),
                    ],
                  ),
                ),
                size: d.couch ? 66 : 44,
              ),
            ],
          ),
        ),
      ],
    );
  }
}

class _SeriesHeader extends StatelessWidget {
  const _SeriesHeader(
    this.d,
    this.id,
    this.done,
    this.count,
    this.expected,
    this.next,
    this.finish,
  );
  final Display d;
  final int id, count, expected;
  final int? next;
  final bool done;
  final VoidCallback finish;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final read = nav.data.reading;
    final b = books[id];
    final started = read.started(id);
    final column = d.mobile && !d.short;
    final title = done
        ? count < expected
              ? 'Book $expected isn’t in your library'
              : 'Series complete'
        : 'Book ${b.volume}  ·  ${b.title}${started ? "  ·  ${read.progress(id)}%" : ""}';
    final cover = Press(
      b.title,
      () => nav.go(Destination.detail, id: id),
      Jacket(
        id,
        d.couch
            ? 202
            : d.short
            ? 105
            : d.split
            ? 172
            : 126,
      ),
      radius: 12,
    );
    final details = Column(
      crossAxisAlignment: column
          ? CrossAxisAlignment.center
          : CrossAxisAlignment.start,
      children: [
        text(b.series!, d.titleSize, book: true),
        gap(4),
        Press(
          'About ${b.author}',
          () => nav.go(Destination.author, id: id),
          Padding(
            padding: const EdgeInsets.symmetric(vertical: 10),
            child: text(
              '${b.author}  ›    ·    $count of $expected read',
              d.meta,
              color: muted,
            ),
          ),
        ),
        text(title, d.meta * 1.23),
        gap(12),
        FittedBox(
          fit: BoxFit.scaleDown,
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              action(
                done
                    ? 'Read again'
                    : started
                    ? 'Resume'
                    : count == 0
                    ? 'Start series'
                    : 'Read book ${b.volume}',
                Icons.menu_book_outlined,
                () => nav.go(Destination.focus, id: id),
                first: d.couch,
                tv: d.couch,
                primary: true,
              ),
              if (!done)
                action(
                  'Mark as read',
                  Icons.check,
                  finish,
                  tv: d.couch,
                  flat: true,
                ),
            ],
          ),
        ),
        if (!done && next != null)
          Press(
            'Up next · ${books[next!].title}',
            () => nav.go(Destination.detail, id: next),
            Padding(
              padding: const EdgeInsets.symmetric(vertical: 12),
              child: text(
                'Up next    ${books[next!].title}  ›',
                d.meta,
                lines: 1,
              ),
            ),
          ),
      ],
    );
    return Center(
      child: column
          ? Column(children: [cover, gap(18), details])
          : Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                cover,
                gap(d.couch ? 48 : 26),
                Flexible(
                  child: ConstrainedBox(
                    constraints: BoxConstraints(maxWidth: d.couch ? 840 : 520),
                    child: details,
                  ),
                ),
              ],
            ),
    );
  }
}

class _Volume extends StatelessWidget {
  const _Volume(this.d, this.w, this.id, this.face, this.next);
  final Display d;
  final double w;
  final int id, face;
  final int? next;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final r = nav.data.reading;
    final b = books[id];
    final state = r.finished(id)
        ? 'Read'
        : r.started(id)
        ? 'Reading · ${r.progress(id)}%'
        : id == next
        ? 'Up next'
        : '';
    return Press(
      b.title,
      () => nav.go(Destination.detail, id: id),
      Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          DecoratedBox(
            position: DecorationPosition.foreground,
            decoration: BoxDecoration(
              borderRadius: BorderRadius.circular(w / 22),
              border: id == face ? Border.all(color: gold, width: 2) : null,
            ),
            child: Jacket(id, w),
          ),
          gap(10),
          text('Book ${b.volume}', d.meta, bold: true),
          text(
            state,
            d.meta * .91,
            color: id == face || id == next ? gold : muted,
            lines: 1,
          ),
        ],
      ),
      radius: 10,
    );
  }
}

class _Missing extends StatelessWidget {
  const _Missing(this.d, this.w, this.n);
  final Display d;
  final double w;
  final int n;
  @override
  Widget build(BuildContext context) => Column(
    children: [
      Container(
        width: w,
        height: w / .68,
        alignment: Alignment.center,
        decoration: pane(radius: 12),
        child: text('$n', w * .34, book: true, color: muted),
      ),
      gap(10),
      text('Missing', d.meta, color: muted),
    ],
  );
}
