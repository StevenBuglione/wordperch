import 'dart:async';

import 'package:material_ui/material_ui.dart';
import 'package:provider/provider.dart';

import '../../../kit.dart';
import '../../../ui/rail.dart';
import '../../app/destination.dart';
import '../../app/navigation.dart';
import '../../catalog/jacket.dart';
import '../../catalog/samples.dart';
import '../../presets.dart';
import '../../ui/person_badge.dart';
import 'chapter_rail.dart';
import 'covers.dart';
import 'detail_header.dart';
import 'edition.dart';
import 'home.dart';
import 'reading_list.dart';

class Details extends StatefulWidget {
  const Details(this.d, this.id, {super.key, this.audio = false});
  final Display d;
  final int id;
  final bool audio;
  @override
  State<Details> createState() => _DetailsState();
}

class _DetailsState extends State<Details> {
  int episode = 0;
  late final nav = context.read<AppNavigation>();
  void read([int? chapter]) {
    if (widget.audio) {
      if (chapter != null) setState(() => episode = chapter);
      nav.go(Destination.player, id: widget.id, key: '$episode');
    } else {
      nav.data.choose(widget.id, chapter);
      nav.open(Scene.reader);
    }
  }

  void discover() {
    nav.data.contextBook = widget.id;
    nav.go(Destination.sceneAsk, id: widget.id);
  }

  @override
  Widget build(BuildContext context) {
    final d = widget.d;
    final e = Edition(
      widget.id,
      context.watch<ReadingList>(),
      audio: widget.audio,
      episode: episode,
    );
    return Stack(
      children: [
        Positioned(
          top: 0,
          left: 0,
          right: 0,
          height: d.h * .88,
          child: Light(e.id, audio: e.audio),
        ),
        ListView(
          padding: EdgeInsets.fromLTRB(d.inset, 0, d.inset, d.bottom + 90),
          children: [
            DetailHeader(d, e, read, discover),
            gap(
              d.couch
                  ? 55
                  : d.wide
                  ? 20
                  : 32,
            ),
            if (e.parts.isNotEmpty) ChapterRail(d, e, read),
            if (!e.audio) ...[
              gap(d.wide && !d.couch ? 12 : 20),
              _Credits(d, e),
              gap(30),
              _Metadata(d, e),
            ],
          ],
        ),
        Positioned(
          top: d.top + 8,
          left: d.inset,
          right: d.inset,
          child: _TitleActions(d, e),
        ),
      ],
    );
  }
}

class _TitleActions extends StatelessWidget {
  const _TitleActions(this.d, this.e);
  final Display d;
  final Edition e;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final pref = context.watch<ShelfPreferences>();
    final key = e.audio ? -e.id - 1 : e.id;
    final saved = pref.saved.contains(key);
    final size = d.couch ? 68.0 : 44.0;
    return between([
      circle('Back', Icons.chevron_left, nav.back, size: size),
      Row(
        children: [
          circle(
            saved ? 'Remove from Saved' : 'Save',
            saved ? Icons.check : Icons.add,
            () => pref.toggle(key),
            size: size,
          ),
          if (!e.audio) ...[
            gap(12),
            circle(
              'More',
              Icons.more_horiz,
              () => more(context, nav),
              size: size,
            ),
          ],
        ],
      ),
    ]);
  }

  void more(BuildContext context, AppNavigation nav) {
    unawaited(
      sheet(
        context,
        e.name,
        Column(
          children: [
            option(
              context,
              'Book options',
              Icons.tune,
              () => nav.go(Destination.bookMenu, id: e.id),
            ),
            option(context, 'Add a note', Icons.edit_note, () {
              nav.data.contextBook = e.id;
              nav.data.create(e.name, e.book.line);
              nav.open(Scene.blank);
            }),
            if (e.book.series != null)
              option(
                context,
                'View series',
                Icons.library_books_outlined,
                () => nav.go(Destination.series, id: e.id),
              ),
            if (!e.reading.finished(e.id))
              option(context, 'Mark as read', Icons.check, () {
                final receipt = e.reading.finish(e.id);
                if (receipt != null) {
                  ScaffoldMessenger.of(context).showSnackBar(
                    SnackBar(
                      content: Text('Finished ${e.name}'),
                      action: SnackBarAction(
                        label: 'Undo',
                        onPressed: () => e.reading.undo(receipt),
                      ),
                    ),
                  );
                }
              }),
            option(
              context,
              'Search library',
              Icons.search,
              () => nav.go(Destination.find),
            ),
          ],
        ),
      ),
    );
  }
}

class _Credits extends StatelessWidget {
  const _Credits(this.d, this.e);
  final Display d;
  final Edition e;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    final width = d.couch
        ? 246.0
        : d.split
        ? 148.0
        : d.short
        ? 106.0
        : 100.0;
    final known = e.known;
    final spacing = d.couch ? 36.0 : 14.0;
    return Rail(
      d,
      known.isEmpty ? 'Author' : 'Characters & author',
      known.length + 1,
      (index, w) {
        final id = index < known.length ? known[index] : null;
        final person = id == null ? null : people[id];
        final mark = person == null
            ? StoryMark.quill
            : StoryMark.from(person.mark);
        final label = person?.name ?? e.credit;
        return Press(
          label,
          () => id == null
              ? nav.go(Destination.author, id: e.id)
              : nav.go(Destination.sceneBio, id: id),
          Column(
            children: [
              PersonBadge(mark, w * .9),
              gap(spacing * .65),
              text(
                label,
                d.couch
                    ? 30
                    : d.split
                    ? 18
                    : 15,
                weight: FontWeight.w500,
                align: TextAlign.center,
                lines: 2,
              ),
              gap(3),
              text(
                mark.role,
                d.couch
                    ? 25
                    : d.split
                    ? 16
                    : 13,
                color: muted,
                align: TextAlign.center,
                lines: 1,
              ),
            ],
          ),
          radius: 16,
        );
      },
      size: width,
      height:
          width * .9 +
          (d.couch
              ? 154
              : d.split
              ? 85
              : 74),
    );
  }
}

class _Metadata extends StatelessWidget {
  const _Metadata(this.d, this.e);
  final Display d;
  final Edition e;
  @override
  Widget build(BuildContext context) {
    final nav = context.read<AppNavigation>();
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        text('About this book', d.sectionSize, bold: true),
        gap(12),
        text(e.summary, d.meta * 1.13),
        gap(14),
        text(e.facts, d.meta, color: muted),
        if (e.book.series case final String name)
          action(
            '$name · Book ${e.book.volume}',
            Icons.library_books_outlined,
            () => nav.go(Destination.series, id: e.id),
            flat: true,
            tint: gold,
            tv: d.couch,
          ),
      ],
    );
  }
}
